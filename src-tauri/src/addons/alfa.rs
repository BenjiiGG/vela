//! Correcciones de Alfa.
//!
//! Entre una versión y la siguiente, Alfa publica un zip con los archivos que
//! han cambiado y su propio servicio lo aplica. Aquí ese servicio no funciona,
//! porque nada se actualiza solo: VELA trata la corrección como parte de la
//! versión (`3.12.4.fix19`, que es como la nombra Alfa).

use std::path::Path;

use serde_json::{Map, Value};

use super::installed::Manifest;
use super::web::Web;
use crate::errors::Result;

pub const ID: &str = "plugin.video.alfa";

/// Alfa consulta estos dos extractores de datos aunque no los declare.
pub const EXTRAS: [&str; 2] = [
    "metadata.themoviedb.org.python",
    "metadata.tvshows.themoviedb.org.python",
];

/// Donde Alfa apunta la última corrección que ha aplicado.
const RECORD: &str = "last_fix.json";
/// Módulos que vienen compilados para cada Python.
const COMPILED: [&str; 3] = [
    "core/proxytools_py3",
    "lib/alfaresolver_py3",
    "lib/planb_py3",
];
/// El Python que lleva VELA.
const PYTHON: &str = "3_08";
const MAX_RECORD: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Patch {
    pub url: String,
    pub version: String,
    record: Map<String, Value>,
}

fn label(base: &str, record: &Map<String, Value>) -> Option<String> {
    let number = record.get("fix_version")?.as_u64().filter(|fix| *fix > 0)?;
    let matches = record.get("addon_version")?.as_str()? == base;
    matches.then(|| format!("{base}.fix{number}"))
}

/// Versión con la corrección que lleva puesta esa carpeta.
pub fn patched_version(manifest: &Manifest, folder: &Path) -> Option<String> {
    if manifest.id != ID {
        return None;
    }
    let content = std::fs::read(folder.join(RECORD)).ok()?;
    label(&manifest.version, &serde_json::from_slice(&content).ok()?)
}

/// La corrección publicada para esa versión, si hay alguna.
pub async fn patch_for(web: &Web, version: &str) -> Result<Option<Patch>> {
    let base = &web.addresses.alfa_fixes;
    let address = format!("{base}/json/{version}.json");
    let Some(content) = web.find(&address, MAX_RECORD).await? else {
        return Ok(None);
    };
    let Ok(mut record) = serde_json::from_slice::<Map<String, Value>>(&content) else {
        return Ok(None);
    };
    let Some(label) = label(version, &record) else {
        return Ok(None);
    };
    // Alfa guarda cuántos archivos eran, no la lista.
    let last = match record.remove("files") {
        Some(Value::Array(files)) => files.len() as u64,
        Some(Value::Object(files)) => files
            .keys()
            .filter_map(|key| key.parse().ok())
            .max()
            .unwrap_or(0),
        _ => 0,
    };
    record.insert("last_id".into(), last.into());
    Ok(Some(Patch {
        url: format!("{base}/zip/{version}.zip"),
        version: label,
        record,
    }))
}

/// Anota en `folder` que la corrección está puesta.
pub fn record(folder: &Path, patch: &Patch) -> Result<()> {
    let content = serde_json::to_vec_pretty(&patch.record)?;
    Ok(std::fs::write(folder.join(RECORD), content)?)
}

/// Pone los módulos compilados para el Python de VELA. En Kodi lo hace el
/// servicio de Alfa al arrancar.
pub fn choose_modules(folder: &Path) -> Result<()> {
    for module in COMPILED {
        let compiled = folder.join(format!("{module}_{PYTHON}.py"));
        if compiled.is_file() {
            std::fs::copy(compiled, folder.join(format!("{module}.py")))?;
        }
    }
    Ok(())
}
