//! Addons que se publican en GitHub, sin repositorio de Kodi.

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use reqwest::Url;
use roxmltree::Document;
use serde::Deserialize;

use super::installed::Manifest;
use super::repository::{File, Hash, Package, is_version};
use super::web::Web;
use crate::errors::{Result, VelaError};

const PREFIX: &str = "github:";
const MAX_ANSWER: usize = 4 * 1024 * 1024;
const TAG: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'.')
    .remove(b'-')
    .remove(b'_')
    .remove(b'~');

#[derive(Debug, Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Debug, Clone, Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
    /// `sha256:…`, en las publicaciones recientes.
    digest: Option<String>,
}

/// `dueño/proyecto`, si la dirección es de un proyecto de GitHub.
pub fn project_of(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    if !matches!(url.host_str(), Some("github.com" | "www.github.com")) {
        return None;
    }
    let mut parts = url.path_segments()?.filter(|part| !part.is_empty());
    let (owner, name) = (parts.next()?, parts.next()?);
    let project = format!("{owner}/{}", name.trim_end_matches(".git"));
    is_project(&project).then_some(project)
}

fn is_project(project: &str) -> bool {
    let is_name = |name: &str| {
        !name.is_empty()
            && !name.starts_with('.')
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    };
    project
        .split_once('/')
        .is_some_and(|(owner, name)| is_name(owner) && is_name(name))
}

pub fn origin(project: &str) -> String {
    format!("{PREFIX}{project}")
}

/// Proyecto de un origen guardado.
pub fn from_origin(origin: &str) -> Option<&str> {
    origin
        .strip_prefix(PREFIX)
        .filter(|project| is_project(project))
}

/// El zip para este equipo o, si no los hay por sistema, el único que haya.
fn choose<'a>(assets: &'a [Asset], id: &str) -> Option<&'a Asset> {
    const FOREIGN: [&str; 14] = [
        "windows", "win32", "win64", "linux", "android", "darwin", "macos", "osx", "ios", "tvos",
        "arm", "x86", "x64", "freebsd",
    ];
    let systems: &[&str] = match std::env::consts::OS {
        "windows" => &["windows", "win64"],
        "macos" => &["darwin", "macos", "osx"],
        _ => &[std::env::consts::OS],
    };
    let machines: &[&str] = match std::env::consts::ARCH {
        "x86_64" => &["x64", "x86_64", "amd64", "win64"],
        "aarch64" => &["arm64", "aarch64"],
        _ => &[],
    };
    let has = |asset: &Asset, words: &[&str]| {
        let name = asset.name.to_ascii_lowercase();
        let name = name.strip_prefix(&id.to_ascii_lowercase()).unwrap_or(&name);
        words.iter().any(|word| name.contains(word))
    };
    let zips = || {
        assets.iter().filter(|asset| {
            asset.name.starts_with(id) && asset.name.to_ascii_lowercase().ends_with(".zip")
        })
    };
    zips()
        .find(|asset| has(asset, systems) && has(asset, machines))
        .or_else(|| zips().find(|asset| !has(asset, &FOREIGN)))
}

/// Última versión publicada.
pub async fn latest(web: &Web, project: &str) -> Result<Package> {
    if !is_project(project) {
        return Err(VelaError::InvalidInput(
            "Ese proyecto de GitHub no es válido.".into(),
        ));
    }
    let api = &web.addresses.github_api;
    let release = web
        .find(
            &format!("{api}/repos/{project}/releases/latest"),
            MAX_ANSWER,
        )
        .await?
        .ok_or_else(|| {
            VelaError::Unsupported("Ese proyecto de GitHub no ha publicado versiones.".into())
        })?;
    let release: Release = serde_json::from_slice(&release)?;
    let tag = utf8_percent_encode(&release.tag_name, TAG);
    let files = &web.addresses.github_files;
    let content = web
        .find(&format!("{files}/{project}/{tag}/addon.xml"), MAX_ANSWER)
        .await?
        .ok_or_else(|| VelaError::Unsupported("Ese proyecto no es un addon de Kodi.".into()))?;
    let content = String::from_utf8_lossy(&content);
    let manifest = Document::parse(content.trim_start_matches('\u{feff}'))
        .ok()
        .and_then(|document| Manifest::parse(document.root_element()))
        .filter(|manifest| is_version(&manifest.version))
        .ok_or_else(|| VelaError::Decode("la ficha del addon está mal escrita".into()))?;
    let (url, size, hash) = match choose(&release.assets, &manifest.id) {
        Some(asset) => (
            asset.browser_download_url.clone(),
            Some(asset.size),
            asset
                .digest
                .as_deref()
                .and_then(|digest| digest.strip_prefix("sha256:"))
                .map_or(Hash::None, |hash| Hash::Known(hash.to_ascii_lowercase())),
        ),
        None if release.assets.is_empty() => (
            format!("https://github.com/{project}/archive/refs/tags/{tag}.zip"),
            None,
            Hash::None,
        ),
        None => {
            return Err(VelaError::Unsupported(format!(
                "{} no tiene un paquete para este equipo.",
                manifest.name
            )));
        }
    };
    Ok(Package {
        icon: Some(format!("{files}/{project}/{tag}/{}", manifest.icon)),
        origin: Some(origin(project)),
        file: File::Remote { url, hash },
        size,
        patch: None,
        manifest,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_projects() {
        for (address, project) in [
            ("https://github.com/a/b", Some("a/b")),
            ("https://github.com/a/b.git", Some("a/b")),
            ("https://github.com/a/b/releases/tag/v1", Some("a/b")),
            ("https://github.com/a", None),
            ("https://example.org/a/b", None),
        ] {
            assert_eq!(project_of(address).as_deref(), project, "{address}");
        }
        assert_eq!(from_origin("github:a/b"), Some("a/b"));
        assert_eq!(from_origin("github:a/../b"), None);
        assert_eq!(from_origin("repository.x"), None);
    }

    #[cfg(all(windows, target_arch = "x86_64"))]
    #[test]
    fn chooses_the_package_for_this_machine() {
        let assets = |names: &[&str]| -> Vec<Asset> {
            names
                .iter()
                .map(|name| Asset {
                    name: (*name).into(),
                    browser_download_url: String::new(),
                    size: 1,
                    digest: None,
                })
                .collect()
        };
        for (names, chosen) in [
            (
                &[
                    "x-1.android_arm64.zip",
                    "x-1.darwin_x64.zip",
                    "x-1.windows_x86.zip",
                    "x-1.windows_x64.zip",
                ][..],
                Some("x-1.windows_x64.zip"),
            ),
            (&["x-1.linux_x64.zip", "x-1.zip"], Some("x-1.zip")),
            (&["x-1.linux_x64.zip"], None),
            (&["otro-1.zip", "x-1.tar.gz"], None),
        ] {
            let assets = assets(names);
            let found = choose(&assets, "x").map(|asset| asset.name.as_str());
            assert_eq!(found, chosen, "{names:?}");
        }
    }
}
