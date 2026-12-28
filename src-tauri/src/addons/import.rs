//! Copia a VELA los addons de una instalación de Kodi, con sus ajustes.
//!
//! De Kodi solo se lee. Las rutas que guardan los ajustes se reescriben para
//! que la copia no toque nunca los archivos originales.

use std::path::{Path, PathBuf};

use roxmltree::Document;
use serde::Serialize;

use super::installed::{self, Installed};
use super::repository::Repository;
use super::web::Web;
use super::{alfa, install, version};
use crate::errors::{Result, VelaError};

/// Datos que no se copian: lo descargado y su lista van juntos, y lo descargado
/// puede ocupar decenas de GB. En `.pid` Torrest apunta su servidor, para
/// cerrarlo al arrancar de nuevo: con la copia, VELA cerraría el de Kodi.
const LEFT_BEHIND: [(&str, &[&str]); 1] =
    [("plugin.video.torrest", &["downloads", "torrents", ".pid"])];
/// Los ajustes son archivos pequeños; lo demás no se examina.
const MAX_REWRITE: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub path: PathBuf,
    pub addons: Vec<Candidate>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub id: String,
    pub name: String,
    pub version: String,
}

/// Instalaciones de Kodi con addons de vídeo en este equipo.
pub fn sources() -> Vec<Source> {
    kodi_folders()
        .into_iter()
        .filter_map(|path| {
            let addons: Vec<Candidate> = installed::video_addons(&path)
                .into_iter()
                .map(|addon| Candidate {
                    id: addon.manifest.id,
                    name: addon.manifest.name,
                    version: addon.manifest.version,
                })
                .collect();
            (!addons.is_empty()).then_some(Source { path, addons })
        })
        .collect()
}

#[cfg(windows)]
fn kodi_folders() -> Vec<PathBuf> {
    let variable = |name: &str| std::env::var_os(name).map(PathBuf::from);
    [
        variable("APPDATA").map(|base| base.join("Kodi")),
        variable("LOCALAPPDATA").map(|base| {
            base.join(r"Packages\XBMCFoundation.Kodi_4n2hpmxwrvr6p\LocalCache\Roaming\Kodi")
        }),
        variable("ProgramFiles").map(|base| base.join(r"Kodi\portable_data")),
    ]
    .into_iter()
    .flatten()
    .filter(|path| path.is_dir())
    .collect()
}

#[cfg(not(windows))]
fn kodi_folders() -> Vec<PathBuf> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return Vec::new();
    };
    [".kodi", "Library/Application Support/Kodi"]
        .iter()
        .map(|relative| home.join(relative))
        .filter(|path| path.is_dir())
        .collect()
}

/// Copia los addons de vídeo y lo que necesitan. Devuelve los identificadores.
///
/// Los ajustes solo se copian la primera vez: después mandan los de VELA.
pub fn run(from: &Path, home: &Path, web: &Web) -> Result<Vec<String>> {
    if from == home || home.starts_with(from) || from.starts_with(home) {
        return Err(VelaError::InvalidInput(
            "Esa carpeta es la que usa VELA.".into(),
        ));
    }
    let videos = installed::video_addons(from);
    if videos.is_empty() {
        return Err(VelaError::InvalidInput(
            "No hay addons de vídeo en esa carpeta de Kodi.".into(),
        ));
    }
    for folder in ["addons", "userdata/addon_data", "temp"] {
        std::fs::create_dir_all(home.join(folder))?;
    }
    let rewrite = Rewrite::new(from, home);
    let mut done = Vec::new();
    for addon in videos {
        for dependency in installed::dependencies(from, &addon) {
            copy_code(&dependency, home)?;
        }
        copy_code(&addon, home)?;
        copy_data(&addon.id, from, home, &rewrite)?;
        done.push(addon.manifest.id);
    }
    for id in alfa::EXTRAS {
        if let Some(addon) = installed::read(&from.join("addons").join(id)) {
            copy_code(&addon, home)?;
        }
    }
    // De los repositorios, los que VELA sabe leer: de ahí saldrán las próximas
    // versiones.
    for addon in installed::all(from) {
        if addon.is_repository && Repository::read(&addon, web).is_ok() {
            copy_code(&addon, home)?;
        }
    }
    Ok(done)
}

fn copy_code(addon: &Installed, home: &Path) -> Result<()> {
    // En VELA puede haber ya una versión más nueva que en Kodi.
    if installed::read(&home.join("addons").join(&addon.id))
        .is_some_and(|present| !version::is_newer(&addon.version, &present.version))
    {
        return Ok(());
    }
    let staging = install::staging(home, &addon.id);
    install::remove_folder(&staging)?;
    copy_tree(&addon.folder, &staging, &|_| true, None)?;
    if addon.id == alfa::ID {
        alfa::choose_modules(&staging)?;
    }
    install::swap(home, &addon.id, false)
}

fn copy_data(id: &str, from: &Path, home: &Path, rewrite: &Rewrite) -> Result<()> {
    let relative = Path::new("userdata").join("addon_data").join(id);
    let (source, target) = (from.join(&relative), home.join(&relative));
    if !source.is_dir() || target.exists() {
        return Ok(());
    }
    let skipped = LEFT_BEHIND
        .iter()
        .find(|(addon, _)| *addon == id)
        .map_or(&[][..], |(_, folders)| *folders);
    let staging = home.join(&relative).with_file_name(format!(".{id}.nuevo"));
    install::remove_folder(&staging)?;
    copy_tree(
        &source,
        &staging,
        &|name| !skipped.contains(&name),
        Some(rewrite),
    )?;
    if id == "plugin.video.torrest" {
        move_torrest_port(&staging)?;
    }
    std::fs::rename(&staging, &target)?;
    Ok(())
}

/// `keep` decide sobre las entradas del primer nivel.
fn copy_tree(
    from: &Path,
    to: &Path,
    keep: &dyn Fn(&str) -> bool,
    rewrite: Option<&Rewrite>,
) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if !name.to_str().is_none_or(keep) {
            continue;
        }
        let (source, target) = (entry.path(), to.join(&name));
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_tree(&source, &target, &|_| true, rewrite)?;
        } else if kind.is_file() {
            std::fs::copy(&source, &target)?;
            if let Some(rewrite) = rewrite {
                rewrite.apply(&target)?;
            }
        }
        // Los enlaces no se siguen: podrían salir de la carpeta de Kodi.
    }
    Ok(())
}

/// Cambia la carpeta de Kodi por la de VELA, en las formas en que se escribe.
struct Rewrite(Vec<(String, String)>);

impl Rewrite {
    fn new(from: &Path, to: &Path) -> Self {
        let (from, to) = (from.to_string_lossy(), to.to_string_lossy());
        let mut pairs = vec![
            (from.replace('\\', r"\\"), to.replace('\\', r"\\")),
            (from.replace('\\', "/"), to.replace('\\', "/")),
            (from.into_owned(), to.into_owned()),
        ];
        pairs.dedup();
        Self(pairs)
    }

    fn apply(&self, file: &Path) -> Result<()> {
        let is_settings = file
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| matches!(extension, "xml" | "json"));
        if !is_settings || file.metadata()?.len() > MAX_REWRITE {
            return Ok(());
        }
        let Ok(content) = std::fs::read_to_string(file) else {
            return Ok(());
        };
        let changed = self
            .0
            .iter()
            .fold(content.clone(), |text, (from, to)| text.replace(from, to));
        if changed != content {
            std::fs::write(file, changed)?;
        }
        Ok(())
    }
}

/// El Torrest de Kodi y el de VELA pueden estar en marcha a la vez.
fn move_torrest_port(folder: &Path) -> Result<()> {
    const PORT: &str = "61335";
    let file = folder.join("settings.xml");
    let Ok(content) = std::fs::read_to_string(&file) else {
        return Ok(());
    };
    let Ok(document) = Document::parse(&content) else {
        return Ok(());
    };
    let port = document
        .descendants()
        .find(|node| node.attribute("id") == Some("port"))
        .map(|node| node.range());
    let Some(range) = port else { return Ok(()) };
    let mut changed = content.clone();
    changed.replace_range(range, &format!(r#"<setting id="port">{PORT}</setting>"#));
    std::fs::write(file, changed)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::addons::web::Addresses;

    fn web() -> Result<Web> {
        Web::new(Addresses::default())
    }

    fn put(path: PathBuf, content: &str) -> std::io::Result<()> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(path, content)
    }

    #[test]
    fn copies_without_touching_the_original() -> Result<()> {
        let base = tempfile::tempdir()?;
        let (kodi, home) = (base.path().join("Kodi"), base.path().join("vela"));
        let id = "plugin.video.torrest";
        let data = kodi.join("userdata/addon_data").join(id);
        let written = data.join("downloads").to_string_lossy().into_owned();
        put(
            kodi.join("addons").join(id).join("addon.xml"),
            r#"<addon id="plugin.video.torrest" name="Torrest" version="1">
                <extension point="xbmc.python.pluginsource"><provides>video</provides></extension></addon>"#,
        )?;
        put(
            data.join("settings.xml"),
            r#"<settings><setting id="port">61235</setting><setting id="otro" default="true">61235</setting></settings>"#,
        )?;
        let settings = serde_json::json!({ "download_path": written }).to_string();
        put(data.join("settings.json"), &settings)?;
        put(data.join("downloads/peli.mkv"), "enorme")?;
        put(data.join("torrents/a.torrent"), "x")?;
        put(data.join(".pid"), "1234")?;

        assert_eq!(run(&kodi, &home, &web()?)?, [id]);

        let copied = home.join("userdata/addon_data").join(id);
        for left in ["downloads", "torrents", ".pid"] {
            assert!(!copied.join(left).exists(), "{left}");
        }
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(copied.join("settings.json"))?)?;
        assert_eq!(
            json["download_path"].as_str().map(PathBuf::from),
            Some(copied.join("downloads"))
        );
        let xml = std::fs::read_to_string(copied.join("settings.xml"))?;
        assert!(xml.contains(r#"<setting id="port">61335</setting>"#) && xml.contains(">61235<"));
        assert_eq!(
            std::fs::read_to_string(data.join("settings.json"))?,
            settings
        );
        assert!(data.join("downloads/peli.mkv").exists());

        // Los ajustes hechos en VELA sobreviven a otra importación.
        std::fs::write(copied.join("settings.xml"), "<settings/>")?;
        run(&kodi, &home, &web()?)?;
        assert_eq!(
            std::fs::read_to_string(copied.join("settings.xml"))?,
            "<settings/>"
        );
        Ok(())
    }

    #[test]
    fn refuses_to_import_from_itself() -> Result<()> {
        let web = web()?;
        let folder = Path::new("C:/vela");
        assert!(run(folder, folder, &web).is_err());
        assert!(run(folder, &folder.join("home"), &web).is_err());
        Ok(())
    }
}
