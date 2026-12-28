//! Superficie que ve la interfaz. Comandos concretos y tipados: no hay ninguno
//! que acepte comandos del sistema o rutas arbitrarias.

use std::path::PathBuf;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::Value;
use tauri::State;

use crate::addons::{Dialog, import};
use crate::config::Settings;
use crate::database::now_millis;
use crate::errors::{Result, VelaError};
use crate::models::{DirectoryPage, HistoryEntry, MediaItem, Pin, PlaybackState, ProviderInfo};
use crate::playback::Command;
use crate::providers::normalize::stable_id;
use crate::services::core::{Core, Diagnostics};
use crate::services::store::{AddonsState, Catalog, Offer};

type App<'a> = State<'a, Arc<Core>>;

#[tauri::command]
pub async fn settings_get(core: App<'_>) -> Result<Settings> {
    Ok(core.settings())
}

#[tauri::command]
pub async fn settings_set(core: App<'_>, settings: Settings) -> Result<Settings> {
    core.inner().update_settings(settings).await
}

#[tauri::command]
pub async fn providers_list(core: App<'_>) -> Result<Vec<ProviderInfo>> {
    Ok(core.providers())
}

/// Abre la pantalla de ajustes del addon, que llega como un diálogo.
#[tauri::command]
pub async fn addon_settings(core: App<'_>, id: String) -> Result<()> {
    core.open_addon_settings(&id)
}

#[tauri::command]
pub async fn import_sources(core: App<'_>) -> Result<Vec<import::Source>> {
    core.import_sources().await
}

#[tauri::command]
pub async fn import_addons(core: App<'_>, path: PathBuf) -> Result<Vec<String>> {
    core.inner().import_addons(&path).await
}

#[tauri::command]
pub async fn addons_state(core: App<'_>) -> Result<AddonsState> {
    core.addons().await
}

#[tauri::command]
pub async fn addons_check(core: App<'_>) -> Result<()> {
    core.check_updates().await;
    Ok(())
}

#[tauri::command]
pub async fn addons_catalog(core: App<'_>) -> Result<Catalog> {
    Ok(core.catalog().await)
}

/// Busca un addon en una dirección que ha escrito el usuario.
#[tauri::command]
pub async fn addon_locate(core: App<'_>, address: String) -> Result<Offer> {
    core.locate_addon(&address).await
}

/// El archivo lo elige el usuario en el selector de Windows: la interfaz no
/// puede proponer una ruta. `None` si lo cierra.
#[tauri::command]
pub async fn addon_open_file(core: App<'_>, window: tauri::WebviewWindow) -> Result<Option<Offer>> {
    let chosen = rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .add_filter("Addon de Kodi", &["zip"])
        .pick_file()
        .await;
    match chosen {
        Some(file) => core.open_addon_file(file.path().to_owned()).await.map(Some),
        None => Ok(None),
    }
}

/// `found` instala lo que acaba de encontrar `addon_locate` o
/// `addon_open_file`; si no, lo busca en el catálogo.
#[tauri::command]
pub async fn addon_install(core: App<'_>, id: String, found: bool) -> Result<()> {
    if found {
        core.inner().install_found(&id).await
    } else {
        core.inner().install_addon(&id).await
    }
}

#[tauri::command]
pub async fn addon_update(core: App<'_>, id: String) -> Result<()> {
    core.inner().update_addon(&id).await
}

#[tauri::command]
pub async fn addon_restore(core: App<'_>, id: String) -> Result<()> {
    core.inner().restore_addon(&id).await
}

/// Con `data` borra también sus ajustes y cuentas.
#[tauri::command]
pub async fn addon_remove(core: App<'_>, id: String, data: bool) -> Result<()> {
    core.inner().remove_addon(&id, data).await
}

/// Preguntas de addons aún sin responder.
#[tauri::command]
pub async fn dialogs_list(core: App<'_>) -> Result<Vec<Dialog>> {
    Ok(core.host.dialogs())
}

/// `null` cierra la pregunta sin responder.
#[tauri::command]
pub async fn dialog_answer(core: App<'_>, id: u64, value: Value) -> Result<()> {
    core.host.answer(id, &value);
    Ok(())
}

#[tauri::command]
pub async fn progress_cancel(core: App<'_>, id: u64) -> Result<()> {
    core.host.cancel_progress(id);
    Ok(())
}

/// Selector de Windows. El addon solo recibe lo que elija el usuario.
#[tauri::command]
pub async fn pick_path(window: tauri::WebviewWindow, folder: bool) -> Result<Option<PathBuf>> {
    let dialog = rfd::AsyncFileDialog::new().set_parent(&window);
    let chosen = if folder {
        dialog.pick_folder().await
    } else {
        dialog.pick_file().await
    };
    Ok(chosen.map(|file| file.path().to_owned()))
}

#[tauri::command]
pub async fn browse(
    core: App<'_>,
    provider_id: String,
    path: String,
    refresh: bool,
    request: Option<String>,
) -> Result<DirectoryPage> {
    core.browse(&provider_id, &path, refresh, request).await
}

#[tauri::command]
pub async fn cancel_request(core: App<'_>, request: String) -> Result<()> {
    core.cancel_request(&request);
    Ok(())
}

#[tauri::command]
pub async fn search(
    core: App<'_>,
    provider_id: Option<String>,
    query: String,
) -> Result<Vec<MediaItem>> {
    core.search(provider_id.as_deref(), &query).await
}

#[tauri::command]
pub async fn searches_list(core: App<'_>) -> Result<Vec<String>> {
    core.database.searches().await
}

#[tauri::command]
pub async fn searches_remember(core: App<'_>, query: String) -> Result<()> {
    let query: String = query.trim().chars().take(120).collect();
    if query.is_empty() {
        return Ok(());
    }
    core.database.remember_search(query).await
}

#[tauri::command]
pub async fn searches_clear(core: App<'_>) -> Result<()> {
    core.database.clear_searches().await
}

#[tauri::command]
pub async fn play(
    core: App<'_>,
    item: MediaItem,
    context: Option<MediaItem>,
    start_at: Option<f64>,
) -> Result<()> {
    core.playback.play(item, context, start_at).await
}

#[tauri::command]
pub async fn playback_state(core: App<'_>) -> Result<PlaybackState> {
    Ok(core.playback.state())
}

#[tauri::command]
pub async fn playback_cancel(core: App<'_>) -> Result<()> {
    core.playback.cancel().await
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum PlayerCommand {
    TogglePause,
    Stop,
    SeekTo(f64),
    SeekBy(i32),
    SetVolume(u8),
    ToggleMute,
    SetAudio(i64),
    SetSubtitle(Option<i64>),
}

#[tauri::command]
pub async fn playback_command(core: App<'_>, command: PlayerCommand) -> Result<()> {
    let command = match command {
        PlayerCommand::TogglePause => Command::TogglePause,
        PlayerCommand::Stop => Command::Stop,
        PlayerCommand::SeekTo(seconds) if seconds.is_finite() => Command::SeekTo(seconds),
        PlayerCommand::SeekTo(_) => {
            return Err(VelaError::InvalidInput("Posición no válida.".into()));
        }
        PlayerCommand::SeekBy(seconds) => Command::SeekBy(seconds),
        PlayerCommand::SetVolume(percent) => Command::SetVolume(percent),
        PlayerCommand::ToggleMute => Command::ToggleMute,
        PlayerCommand::SetAudio(index) => Command::SetAudio(index),
        PlayerCommand::SetSubtitle(index) => Command::SetSubtitle(index),
    };
    core.playback.command(command).await
}

#[tauri::command]
pub async fn my_list(core: App<'_>) -> Result<Vec<MediaItem>> {
    core.database.my_list().await
}

#[tauri::command]
pub async fn my_list_set(core: App<'_>, item: MediaItem, present: bool) -> Result<()> {
    core.database.set_in_my_list(item, present).await
}

#[tauri::command]
pub async fn history_list(core: App<'_>) -> Result<Vec<HistoryEntry>> {
    core.database.history().await
}

/// Sin `id` borra todo el historial.
#[tauri::command]
pub async fn history_remove(core: App<'_>, id: Option<String>) -> Result<()> {
    core.database.remove_history(id).await
}

#[tauri::command]
pub async fn history_mark_watched(core: App<'_>, mut entry: HistoryEntry) -> Result<()> {
    entry.watched = true;
    entry.updated_at = now_millis();
    core.database.save_progress(entry).await
}

#[tauri::command]
pub async fn pins_list(core: App<'_>) -> Result<Vec<Pin>> {
    core.database.pins().await
}

#[tauri::command]
pub async fn pins_add(
    core: App<'_>,
    title: String,
    provider_id: String,
    path: String,
) -> Result<()> {
    let pin = Pin {
        id: stable_id(&provider_id, &path),
        title: title.trim().chars().take(80).collect(),
        provider_id,
        path,
        position: 0,
        hidden: false,
    };
    core.database.add_pin(pin).await
}

#[tauri::command]
pub async fn pins_replace(core: App<'_>, pins: Vec<Pin>) -> Result<()> {
    core.database.replace_pins(pins).await
}

#[tauri::command]
pub async fn cache_clear(core: App<'_>) -> Result<()> {
    core.clear_cache().await
}

#[tauri::command]
pub async fn diagnostics(core: App<'_>) -> Result<Diagnostics> {
    core.diagnostics().await
}
