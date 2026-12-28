//! SQLite: caché de carpetas, mi lista, historial, secciones fijadas y ajustes.
//!
//! `rusqlite` es síncrono. Cada operación corre en `spawn_blocking` para no
//! ocupar los hilos que atienden a la interfaz.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::errors::{Result, VelaError};
use crate::models::{HistoryEntry, MediaItem, Pin};

/// Cada entrada lleva la base de datos a la versión siguiente. No se editan:
/// se añaden nuevas al final.
const MIGRATIONS: [&str; 2] = [
    "
    CREATE TABLE settings (id INTEGER PRIMARY KEY CHECK (id = 1), json TEXT NOT NULL);
    CREATE TABLE directory_cache (
        path TEXT PRIMARY KEY,
        json TEXT NOT NULL,
        fetched_at INTEGER NOT NULL,
        used_at INTEGER NOT NULL
    );
    CREATE INDEX directory_cache_used ON directory_cache (used_at);
    CREATE TABLE my_list (id TEXT PRIMARY KEY, json TEXT NOT NULL, added_at INTEGER NOT NULL);
    CREATE TABLE history (
        id TEXT PRIMARY KEY,
        json TEXT NOT NULL,
        context_json TEXT,
        position REAL NOT NULL,
        total REAL NOT NULL,
        watched INTEGER NOT NULL,
        updated_at INTEGER NOT NULL
    );
    CREATE INDEX history_updated ON history (updated_at);
    CREATE TABLE pins (
        id TEXT PRIMARY KEY,
        title TEXT NOT NULL,
        provider_id TEXT NOT NULL,
        path TEXT NOT NULL,
        position INTEGER NOT NULL,
        hidden INTEGER NOT NULL DEFAULT 0
    );
    CREATE TABLE searches (query TEXT PRIMARY KEY COLLATE NOCASE, used_at INTEGER NOT NULL);
",
    "CREATE TABLE origins (addon TEXT PRIMARY KEY, origin TEXT NOT NULL)",
];

/// Carpetas guardadas como máximo; al superarlo se van las menos usadas.
const MAX_DIRECTORIES: i64 = 2_000;
const MAX_HISTORY: i64 = 500;
const MAX_SEARCHES: i64 = 20;

pub fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| i64::try_from(elapsed.as_millis()).ok())
        .unwrap_or_default()
}

pub struct CachedDirectory {
    pub items: Vec<MediaItem>,
    pub fetched_at: i64,
}

#[derive(Clone)]
pub struct Database {
    connection: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self> {
        Self::prepare(Connection::open(path)?)
    }

    pub fn in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(mut connection: Connection) -> Result<Self> {
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        let current: u32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        for (version, migration) in (1u32..).zip(MIGRATIONS) {
            if version > current {
                let transaction = connection.transaction()?;
                transaction.execute_batch(migration)?;
                transaction.pragma_update(None, "user_version", version)?;
                transaction.commit()?;
            }
        }
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Connection) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let connection = self.connection.clone();
        tokio::task::spawn_blocking(move || {
            work(&mut connection.lock().unwrap_or_else(PoisonError::into_inner))
        })
        .await
        .map_err(|error| VelaError::Database(error.to_string()))?
    }

    // --- Ajustes ---

    /// Síncrono: solo se usa al arrancar, antes de que haya interfaz.
    pub fn load_settings<T: DeserializeOwned + Default>(&self) -> Result<T> {
        let json: Option<String> = self
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .query_row("SELECT json FROM settings", [], |row| row.get(0))
            .optional()?;
        Ok(json
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default())
    }

    pub async fn save_settings<T: Serialize>(&self, settings: &T) -> Result<()> {
        let json = serde_json::to_string(settings)?;
        self.run(move |db| {
            db.execute(
                "INSERT OR REPLACE INTO settings (id, json) VALUES (1, ?1)",
                [json],
            )?;
            Ok(())
        })
        .await
    }

    // --- De dónde salió cada addon ---

    pub async fn origins(&self) -> Result<HashMap<String, String>> {
        self.run(|db| {
            let mut statement = db.prepare_cached("SELECT addon, origin FROM origins")?;
            let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }

    /// `None` lo olvida.
    pub async fn set_origin(&self, addon: &str, origin: Option<&str>) -> Result<()> {
        let (addon, origin) = (addon.to_owned(), origin.map(str::to_owned));
        self.run(move |db| {
            match origin {
                Some(origin) => db.execute(
                    "INSERT OR REPLACE INTO origins (addon, origin) VALUES (?1, ?2)",
                    [addon, origin],
                )?,
                None => db.execute("DELETE FROM origins WHERE addon = ?1", [addon])?,
            };
            Ok(())
        })
        .await
    }

    // --- Caché de carpetas ---

    pub async fn cached_directory(&self, path: &str) -> Result<Option<CachedDirectory>> {
        let path = path.to_owned();
        self.run(move |db| {
            let row: Option<(String, i64)> = db
                .prepare_cached("SELECT json, fetched_at FROM directory_cache WHERE path = ?1")?
                .query_row([&path], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?;
            let Some((json, fetched_at)) = row else {
                return Ok(None);
            };
            // Una entrada de un formato antiguo equivale a no tener caché.
            let Ok(items) = serde_json::from_str(&json) else {
                return Ok(None);
            };
            db.prepare_cached("UPDATE directory_cache SET used_at = ?2 WHERE path = ?1")?
                .execute(params![path, now_millis()])?;
            Ok(Some(CachedDirectory { items, fetched_at }))
        })
        .await
    }

    pub async fn store_directory(&self, path: &str, items: &[MediaItem]) -> Result<i64> {
        let (path, json, now) = (path.to_owned(), serde_json::to_string(items)?, now_millis());
        self.run(move |db| {
            db.prepare_cached(
                "INSERT OR REPLACE INTO directory_cache (path, json, fetched_at, used_at)
                 VALUES (?1, ?2, ?3, ?3)",
            )?
            .execute(params![path, json, now])?;
            db.prepare_cached(
                "DELETE FROM directory_cache WHERE path IN (
                    SELECT path FROM directory_cache ORDER BY used_at DESC LIMIT -1 OFFSET ?1)",
            )?
            .execute([MAX_DIRECTORIES])?;
            Ok(now)
        })
        .await
    }

    pub async fn clear_directories(&self) -> Result<()> {
        self.run(|db| {
            db.execute("DELETE FROM directory_cache", [])?;
            db.execute_batch("VACUUM")?;
            Ok(())
        })
        .await
    }

    /// Busca en lo que ya se ha visto, sin preguntar a ningún addon.
    pub async fn search_cached(&self, query: &str, limit: usize) -> Result<Vec<MediaItem>> {
        let needle = fold(query);
        self.run(move |db| {
            let mut statement = db.prepare_cached(
                "SELECT json FROM directory_cache ORDER BY used_at DESC LIMIT 400",
            )?;
            let mut rows = statement.query([])?;
            let mut found: Vec<MediaItem> = Vec::new();
            while let Some(row) = rows.next()? {
                let json: String = row.get(0)?;
                let items: Vec<MediaItem> = serde_json::from_str(&json).unwrap_or_default();
                for item in items {
                    if fold(&item.title).contains(&needle)
                        && !found.iter().any(|known| known.id == item.id)
                    {
                        found.push(item);
                        if found.len() == limit {
                            return Ok(found);
                        }
                    }
                }
            }
            Ok(found)
        })
        .await
    }

    // --- Mi lista ---

    pub async fn my_list(&self) -> Result<Vec<MediaItem>> {
        self.run(|db| {
            let mut statement =
                db.prepare_cached("SELECT json FROM my_list ORDER BY added_at DESC")?;
            let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
            let mut items = Vec::new();
            for json in rows {
                items.extend(serde_json::from_str::<MediaItem>(&json?).ok());
            }
            Ok(items)
        })
        .await
    }

    pub async fn set_in_my_list(&self, item: MediaItem, present: bool) -> Result<()> {
        self.run(move |db| {
            if present {
                db.execute(
                    "INSERT OR REPLACE INTO my_list (id, json, added_at) VALUES (?1, ?2, ?3)",
                    params![item.id, serde_json::to_string(&item)?, now_millis()],
                )?;
            } else {
                db.execute("DELETE FROM my_list WHERE id = ?1", [item.id])?;
            }
            Ok(())
        })
        .await
    }

    // --- Historial ---

    pub async fn history(&self) -> Result<Vec<HistoryEntry>> {
        self.run(|db| {
            let mut statement = db.prepare_cached(
                "SELECT json, context_json, position, total, watched, updated_at
                 FROM history ORDER BY updated_at DESC",
            )?;
            let mut rows = statement.query([])?;
            let mut entries = Vec::new();
            while let Some(row) = rows.next()? {
                let Ok(item) = serde_json::from_str(&row.get::<_, String>(0)?) else {
                    continue;
                };
                entries.push(HistoryEntry {
                    item,
                    context: row
                        .get::<_, Option<String>>(1)?
                        .and_then(|json| serde_json::from_str(&json).ok()),
                    position: row.get(2)?,
                    total: row.get(3)?,
                    watched: row.get(4)?,
                    updated_at: row.get(5)?,
                });
            }
            Ok(entries)
        })
        .await
    }

    pub async fn save_progress(&self, entry: HistoryEntry) -> Result<()> {
        self.run(move |db| {
            // Una misma ficha solo ocupa un hueco, aunque se cambie de fuente.
            let key = entry.context.as_ref().unwrap_or(&entry.item).id.clone();
            let context = entry
                .context
                .as_ref()
                .map(serde_json::to_string)
                .transpose()?;
            db.prepare_cached(
                "INSERT OR REPLACE INTO history
                 (id, json, context_json, position, total, watched, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?
            .execute(params![
                key,
                serde_json::to_string(&entry.item)?,
                context,
                entry.position,
                entry.total,
                entry.watched,
                entry.updated_at,
            ])?;
            db.prepare_cached(
                "DELETE FROM history WHERE id IN (
                    SELECT id FROM history ORDER BY updated_at DESC LIMIT -1 OFFSET ?1)",
            )?
            .execute([MAX_HISTORY])?;
            Ok(())
        })
        .await
    }

    pub async fn remove_history(&self, id: Option<String>) -> Result<()> {
        self.run(move |db| {
            match id {
                Some(id) => db.execute("DELETE FROM history WHERE id = ?1", [id])?,
                None => db.execute("DELETE FROM history", [])?,
            };
            Ok(())
        })
        .await
    }

    // --- Secciones fijadas ---

    pub async fn pins(&self) -> Result<Vec<Pin>> {
        self.run(|db| {
            let mut statement = db.prepare_cached(
                "SELECT id, title, provider_id, path, position, hidden FROM pins ORDER BY position",
            )?;
            let rows = statement.query_map([], |row| {
                Ok(Pin {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    provider_id: row.get(2)?,
                    path: row.get(3)?,
                    position: row.get(4)?,
                    hidden: row.get(5)?,
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }

    pub async fn add_pin(&self, pin: Pin) -> Result<()> {
        self.run(move |db| {
            db.execute(
                "INSERT OR REPLACE INTO pins (id, title, provider_id, path, position, hidden)
                 VALUES (?1, ?2, ?3, ?4, (SELECT COALESCE(MAX(position), 0) + 1 FROM pins), 0)",
                params![pin.id, pin.title, pin.provider_id, pin.path],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn remove_pins_of(&self, provider: &str) -> Result<()> {
        let provider = provider.to_owned();
        self.run(move |db| {
            db.execute("DELETE FROM pins WHERE provider_id = ?1", [provider])?;
            Ok(())
        })
        .await
    }

    /// Guarda orden, título y visibilidad, y borra las que falten.
    pub async fn replace_pins(&self, pins: Vec<Pin>) -> Result<()> {
        self.run(move |db| {
            let transaction = db.transaction()?;
            transaction.execute("DELETE FROM pins", [])?;
            for (position, pin) in (1i64..).zip(pins) {
                transaction.execute(
                    "INSERT INTO pins (id, title, provider_id, path, position, hidden)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        pin.id,
                        pin.title,
                        pin.provider_id,
                        pin.path,
                        position,
                        pin.hidden
                    ],
                )?;
            }
            transaction.commit()?;
            Ok(())
        })
        .await
    }

    // --- Búsquedas recientes ---

    pub async fn searches(&self) -> Result<Vec<String>> {
        self.run(|db| {
            let mut statement =
                db.prepare_cached("SELECT query FROM searches ORDER BY used_at DESC")?;
            let rows = statement.query_map([], |row| row.get(0))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }

    pub async fn remember_search(&self, query: String) -> Result<()> {
        self.run(move |db| {
            db.execute(
                "INSERT OR REPLACE INTO searches (query, used_at) VALUES (?1, ?2)",
                params![query, now_millis()],
            )?;
            db.execute(
                "DELETE FROM searches WHERE query IN (
                    SELECT query FROM searches ORDER BY used_at DESC LIMIT -1 OFFSET ?1)",
                [MAX_SEARCHES],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn clear_searches(&self) -> Result<()> {
        self.run(|db| {
            db.execute("DELETE FROM searches", [])?;
            Ok(())
        })
        .await
    }
}

/// Minúsculas y sin tildes, para que "camion" encuentre "Camión".
pub fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            other => other,
        })
        .collect()
}
