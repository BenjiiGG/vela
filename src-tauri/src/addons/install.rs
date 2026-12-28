//! Pone, cambia y quita carpetas de addons.
//!
//! Todo se prepara aparte y entra en su sitio de un solo paso: si algo falla a
//! medias, sigue lo que había.

use std::io::{ErrorKind, Read};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use roxmltree::Document;
use zip::ZipArchive;

use super::installed::{self, Installed, Manifest};
use crate::errors::{Result, VelaError};

const MAX_FILES: usize = 60_000;
const MAX_UNPACKED: u64 = 2 * 1024 * 1024 * 1024;
const MAX_MANIFEST: u64 = 1024 * 1024;

pub fn staging(home: &Path, id: &str) -> PathBuf {
    home.join("addons").join(format!(".{id}.nuevo"))
}

fn retired(home: &Path, id: &str) -> PathBuf {
    home.join("addons").join(format!(".{id}.viejo"))
}

fn current(home: &Path, id: &str) -> PathBuf {
    home.join("addons").join(id)
}

/// Versiones anteriores, por si la nueva sale peor.
fn previous(home: &Path) -> PathBuf {
    home.join("previous")
}

/// Windows lo cuenta como acceso denegado, uso compartido o bloqueo.
fn is_busy(error: &std::io::Error) -> bool {
    error.kind() == ErrorKind::PermissionDenied || matches!(error.raw_os_error(), Some(32 | 33))
}

/// Un antivirus o un addon que se está cerrando pueden retener los archivos un
/// momento.
fn insist(action: impl Fn() -> std::io::Result<()>) -> Result<()> {
    let mut tries = 0;
    loop {
        match action() {
            Err(error) if is_busy(&error) && tries < 20 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(150));
            }
            Err(error) if is_busy(&error) => {
                return Err(VelaError::Io(
                    "sus archivos están en uso. No se ha cambiado nada; prueba dentro de un momento"
                        .into(),
                ));
            }
            other => return Ok(other?),
        }
    }
}

pub fn remove_folder(folder: &Path) -> Result<()> {
    insist(|| match std::fs::remove_dir_all(folder) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        other => other,
    })
}

fn rename(from: &Path, to: &Path) -> Result<()> {
    insist(|| std::fs::rename(from, to))
}

/// Lo que Python guardó compilado de ese addon (`sys.pycache_prefix`, en
/// `addon-host/host.py`). Lo da por bueno si coinciden tamaño y segundo de
/// escritura, y eso no basta para distinguir dos versiones recién puestas.
fn forget_compiled(home: &Path, id: &str) {
    let mut folder = home.join("temp").join("pycache");
    folder.extend(
        current(home, id)
            .components()
            .filter(|part| matches!(part, Component::Normal(_))),
    );
    remove_folder(&folder).ok();
}

/// Mete en su sitio lo preparado en `staging`. Con `keep`, lo que había queda
/// guardado para poder volver a ello.
pub fn swap(home: &Path, id: &str, keep: bool) -> Result<()> {
    let (target, staged) = (current(home, id), staging(home, id));
    let aside = if keep {
        previous(home).join(id)
    } else {
        retired(home, id)
    };
    if !target.exists() {
        return rename(&staged, &target);
    }
    remove_folder(&aside)?;
    if let Some(parent) = aside.parent() {
        std::fs::create_dir_all(parent)?;
    }
    forget_compiled(home, id);
    rename(&target, &aside)?;
    if let Err(error) = rename(&staged, &target) {
        rename(&aside, &target)?;
        return Err(error);
    }
    if !keep {
        // Ya no es de nadie; si algo lo retiene, `recover` lo borra después.
        remove_folder(&aside).ok();
    }
    Ok(())
}

/// Cambia la versión actual por la anterior, y al revés.
pub fn restore(home: &Path, id: &str) -> Result<()> {
    let (target, kept, aside) = (
        current(home, id),
        previous(home).join(id),
        retired(home, id),
    );
    if installed::read(&kept).is_none() {
        return Err(VelaError::InvalidInput(
            "No hay una versión anterior guardada.".into(),
        ));
    }
    remove_folder(&aside)?;
    forget_compiled(home, id);
    rename(&target, &aside)?;
    if let Err(error) = rename(&kept, &target) {
        rename(&aside, &target)?;
        return Err(error);
    }
    rename(&aside, &kept)
}

/// Quita un addon. Con `data`, también sus ajustes y cuentas.
pub fn remove(home: &Path, id: &str, data: bool) -> Result<()> {
    // Se aparta de una vez: a medio borrar no debe parecer un addon. Y con un
    // nombre que `recover` borra, para que no vuelva solo.
    let aside = staging(home, id);
    remove_folder(&aside)?;
    remove_folder(&previous(home).join(id))?;
    forget_compiled(home, id);
    rename(&current(home, id), &aside)?;
    remove_folder(&aside).ok();
    if data {
        remove_folder(&home.join("userdata").join("addon_data").join(id))?;
    }
    Ok(())
}

pub fn previous_versions(home: &Path) -> Vec<Installed> {
    let Ok(entries) = std::fs::read_dir(previous(home)) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| installed::read(&entry.path()))
        .collect()
}

/// Arregla lo que dejó a medias un cierre inesperado.
pub fn recover(home: &Path) {
    let Ok(entries) = std::fs::read_dir(home.join("addons")) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str().and_then(|name| name.strip_prefix('.')) else {
            continue;
        };
        if let Some(id) = name.strip_suffix(".viejo") {
            if current(home, id).exists() {
                remove_folder(&entry.path()).ok();
            } else {
                std::fs::rename(entry.path(), current(home, id)).ok();
            }
        } else if name.ends_with(".nuevo") {
            remove_folder(&entry.path()).ok();
        }
    }
    for addon in previous_versions(home) {
        let target = current(home, &addon.id);
        if !target.exists() {
            std::fs::rename(&addon.folder, target).ok();
        }
    }
}

// --- Paquetes ---

fn broken(error: &zip::result::ZipError) -> VelaError {
    VelaError::Decode(format!("el paquete está dañado ({error})"))
}

fn open(file: &Path) -> Result<ZipArchive<std::fs::File>> {
    let archive = ZipArchive::new(std::fs::File::open(file)?).map_err(|error| broken(&error))?;
    if archive.len() > MAX_FILES {
        return Err(VelaError::Decode(
            "el paquete tiene demasiados archivos".into(),
        ));
    }
    Ok(archive)
}

/// La carpeta que contiene el addon y lo que declara.
fn manifest(archive: &mut ZipArchive<std::fs::File>) -> Result<(String, Manifest)> {
    let not_addon = || VelaError::InvalidInput("Ese archivo no es un addon de Kodi.".into());
    let top = archive
        .file_names()
        .flatten()
        .filter_map(|name| name.strip_suffix("/addon.xml").map(str::to_owned))
        .find(|folder| !folder.is_empty() && !folder.contains(['/', '\\']))
        .ok_or_else(not_addon)?;
    let mut content = String::new();
    archive
        .by_name(&format!("{top}/addon.xml"))
        .map_err(|error| broken(&error))?
        .take(MAX_MANIFEST)
        .read_to_string(&mut content)?;
    let manifest = Document::parse(content.trim_start_matches('\u{feff}'))
        .ok()
        .and_then(|document| Manifest::parse(document.root_element()))
        .ok_or_else(not_addon)?;
    Ok((top, manifest))
}

/// Lo que declara el addon de un zip, sin descomprimirlo.
pub fn inspect(file: &Path) -> Result<Manifest> {
    manifest(&mut open(file)?).map(|(_, manifest)| manifest)
}

/// Nombre corriente: Windows da otro sentido a algunos.
fn is_plain(path: &Path) -> bool {
    const RESERVED: [&str; 4] = ["con", "prn", "aux", "nul"];
    path.components().all(|component| {
        let Component::Normal(name) = component else {
            return false;
        };
        let Some(name) = name.to_str() else {
            return false;
        };
        let stem = name.split('.').next().unwrap_or(name).to_ascii_lowercase();
        let is_port = (stem.starts_with("com") || stem.starts_with("lpt"))
            && stem.len() == 4
            && stem.ends_with(|c: char| c.is_ascii_digit());
        !name.contains(['<', '>', ':', '"', '|', '?', '*'])
            && !name.chars().any(char::is_control)
            && !name.ends_with(['.', ' '])
            && !RESERVED.contains(&stem.as_str())
            && !is_port
    })
}

/// Descomprime el addon del zip en `to`.
pub fn unpack(file: &Path, to: &Path) -> Result<()> {
    let mut archive = open(file)?;
    let (top, _) = manifest(&mut archive)?;
    remove_folder(to)?;
    extract(&mut archive, Some(&top), to)
}

/// Descomprime encima de `to` un zip con archivos sueltos.
pub fn unpack_over(file: &Path, to: &Path) -> Result<()> {
    extract(&mut open(file)?, None, to)
}

fn extract(archive: &mut ZipArchive<std::fs::File>, top: Option<&str>, to: &Path) -> Result<()> {
    let odd =
        || VelaError::Decode("el paquete tiene nombres de archivo que no son normales".into());
    std::fs::create_dir_all(to)?;
    let mut left = MAX_UNPACKED;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|error| broken(&error))?;
        // Un enlace podría hacer que lo siguiente se escribiera fuera.
        if entry.is_symlink() {
            return Err(odd());
        }
        let path = entry.enclosed_name().ok_or_else(odd)?;
        let inside = match top {
            Some(top) => match path.strip_prefix(top) {
                Ok(inside) => inside.to_owned(),
                // Lo que acompañe al addon no se instala.
                Err(_) => continue,
            },
            None => path,
        };
        if inside.as_os_str().is_empty() {
            continue;
        }
        if !is_plain(&inside) {
            return Err(odd());
        }
        let target = to.join(inside);
        if entry.is_dir() {
            std::fs::create_dir_all(target)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        // El tamaño declarado puede mentir: se cuenta lo que sale de verdad.
        let mut output = std::fs::File::create(target)?;
        let written = std::io::copy(&mut (&mut entry).take(left + 1), &mut output)?;
        left = left.checked_sub(written).ok_or_else(|| {
            VelaError::Decode("el paquete ocupa demasiado al descomprimirse".into())
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use zip::write::SimpleFileOptions;

    use super::*;

    const ID: &str = "plugin.x";

    fn package(file: &Path, version: &str, more: &[(&str, &str)]) -> Result<()> {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(file)?);
        let xml = format!(r#"<addon id="{ID}" version="{version}"/>"#);
        for (name, content) in [("plugin.x/addon.xml", xml.as_str())].iter().chain(more) {
            zip.start_file(*name, SimpleFileOptions::default())
                .map_err(|error| broken(&error))?;
            zip.write_all(content.as_bytes())?;
        }
        zip.finish().map_err(|error| broken(&error))?;
        Ok(())
    }

    fn install(home: &Path, version: &str, keep: bool) -> Result<()> {
        let file = home.join("p.zip");
        package(&file, version, &[("plugin.x/lib/a.py", version)])?;
        unpack(&file, &staging(home, ID))?;
        swap(home, ID, keep)
    }

    fn version(home: &Path) -> Option<String> {
        installed::read(&current(home, ID)).map(|addon| addon.manifest.version)
    }

    #[test]
    fn installs_updates_and_goes_back() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let home = folder.path();
        std::fs::create_dir_all(home.join("addons"))?;
        install(home, "1", true)?;
        assert!(previous_versions(home).is_empty());
        install(home, "2", true)?;
        assert_eq!(version(home).as_deref(), Some("2"));
        assert_eq!(previous_versions(home)[0].version, "1");

        restore(home, ID)?;
        assert_eq!(version(home).as_deref(), Some("1"));
        assert_eq!(previous_versions(home)[0].version, "2");

        // Una dependencia no guarda la anterior ni deja restos.
        install(home, "3", false)?;
        assert_eq!(std::fs::read_dir(home.join("addons"))?.count(), 1);

        let data = home.join("userdata/addon_data").join(ID);
        std::fs::create_dir_all(&data)?;
        remove(home, ID, false)?;
        assert!(version(home).is_none() && previous_versions(home).is_empty());
        assert!(data.exists() && restore(home, ID).is_err());
        Ok(())
    }

    #[test]
    fn recovers_from_an_interrupted_change() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let home = folder.path();
        std::fs::create_dir_all(home.join("addons"))?;
        install(home, "1", true)?;
        install(home, "2", true)?;
        // Se cerró con la nueva a medio poner.
        std::fs::rename(current(home, ID), staging(home, ID))?;
        recover(home);
        assert_eq!(version(home).as_deref(), Some("1"));
        assert!(!staging(home, ID).exists());

        std::fs::rename(current(home, ID), retired(home, ID))?;
        recover(home);
        assert_eq!(version(home).as_deref(), Some("1"));
        Ok(())
    }

    #[test]
    fn refuses_packages_that_escape() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let file = folder.path().join("p.zip");
        for name in [
            "plugin.x/../../fuera.txt",
            "../fuera.txt",
            "plugin.x/a:b.txt",
            "plugin.x/nul.txt",
        ] {
            package(&file, "1", &[(name, "x")])?;
            let result = unpack(&file, &folder.path().join("a/b/destino"));
            assert!(result.is_err(), "{name}");
            assert!(!folder.path().join("fuera.txt").exists(), "{name}");
        }
        std::fs::write(&file, "esto no es un zip")?;
        assert!(inspect(&file).is_err());
        Ok(())
    }
}
