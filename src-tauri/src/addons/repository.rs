//! Repositorios de Kodi: una lista de addons (`addons.xml`) y un zip por cada
//! versión.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use roxmltree::{Document, Node};
use sha2::{Digest, Sha256};

use super::alfa::Patch;
use super::installed::{Installed, Manifest};
use super::version;
use super::web::{Web, hex};
use crate::errors::{Result, VelaError};

pub const OFFICIAL: &str = "repository.xbmc.org";
/// La versión de Kodi que VELA dice ser, en la forma en que la comparan los
/// repositorios. Va con `VERSION`, en `addon-host/kodi_api/xbmc.py`.
const KODI: &str = "21.3.0";
/// Versiones de `xbmc.python` que entiende VELA.
const PYTHON_API: (&str, &str) = ("3.0.0", "3.0.1");

const MAX_INDEX: usize = 32 * 1024 * 1024;
const MAX_INDEX_UNPACKED: u64 = 128 * 1024 * 1024;

/// Un addon que se puede instalar.
#[derive(Debug, Clone)]
pub struct Package {
    pub manifest: Manifest,
    /// Repositorio (`repository.x`), proyecto (`github:dueño/proyecto`) o nada
    /// si es un archivo suelto.
    pub origin: Option<String>,
    pub file: File,
    pub size: Option<u64>,
    /// Dirección del icono.
    pub icon: Option<String>,
    pub patch: Option<Patch>,
}

#[derive(Debug, Clone)]
pub enum File {
    Remote { url: String, hash: Hash },
    Local(PathBuf),
}

/// Huella SHA-256 con la que se comprueba el zip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hash {
    None,
    Known(String),
    /// Hay que pedirla a esta dirección.
    At(String),
}

#[derive(Debug, Clone)]
pub struct Repository {
    pub id: String,
    pub name: String,
    pub version: String,
    pub icon: Option<PathBuf>,
    folders: Vec<Folder>,
}

#[derive(Debug, Clone)]
struct Folder {
    info: String,
    checksum: Option<String>,
    /// La huella de la lista es obligatoria, no solo un aviso de cambios.
    verified: bool,
    data: String,
    /// Lo que se añade a la dirección de un zip para pedir su huella.
    hash_suffix: Option<&'static str>,
}

fn child_text<'a>(node: Node<'a, '_>, tag: &str) -> Option<&'a str> {
    node.children()
        .find(|child| child.has_tag_name(tag))
        .and_then(|child| child.text())
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

fn child_attribute<'a>(node: Node<'a, '_>, tag: &str, name: &str) -> Option<&'a str> {
    node.children()
        .find(|child| child.has_tag_name(tag))
        .and_then(|child| child.attribute(name))
}

impl Repository {
    pub fn official(web: &Web) -> Self {
        let base = &web.addresses.kodi;
        Self {
            id: OFFICIAL.into(),
            name: "Repositorio oficial de Kodi".into(),
            version: String::new(),
            icon: None,
            folders: vec![Folder {
                info: format!("{base}/addons.xml.gz"),
                checksum: Some(format!("{base}/addons.xml.gz?sha256")),
                verified: true,
                data: base.clone(),
                hash_suffix: Some("?sha256"),
            }],
        }
    }

    /// Falla, diciendo por qué, si VELA no puede usarlo.
    pub fn read(addon: &Installed, web: &Web) -> Result<Self> {
        let content = std::fs::read_to_string(addon.folder.join("addon.xml"))?;
        let folders = Self::parse(&content, web)?;
        Ok(Self {
            id: addon.id.clone(),
            name: addon.name.clone(),
            version: addon.version.clone(),
            icon: addon.icon.clone(),
            folders,
        })
    }

    fn parse(content: &str, web: &Web) -> Result<Vec<Folder>> {
        let document = Document::parse(content.trim_start_matches('\u{feff}'))
            .map_err(|error| VelaError::Decode(error.to_string()))?;
        let extension = document
            .root_element()
            .children()
            .find(|node| node.attribute("point") == Some("xbmc.addon.repository"))
            .ok_or_else(|| VelaError::Unsupported("No es un repositorio.".into()))?;
        let mut nodes: Vec<Node<'_, '_>> = extension
            .children()
            .filter(|node| node.has_tag_name("dir"))
            .collect();
        if nodes.is_empty() {
            // Forma antigua: los datos cuelgan directamente de la extensión.
            nodes.push(extension);
        }
        let mut folders = Vec::new();
        let mut problem = None;
        for node in nodes {
            let suits = node
                .attribute("minversion")
                .is_none_or(|least| !version::is_newer(least, KODI))
                && node
                    .attribute("maxversion")
                    .is_none_or(|most| !version::is_newer(KODI, most));
            let (Some(info), Some(data)) = (child_text(node, "info"), child_text(node, "datadir"))
            else {
                continue;
            };
            if !suits {
                continue;
            }
            let checksum = child_text(node, "checksum");
            let checked = [Some(info), Some(data), checksum]
                .into_iter()
                .flatten()
                .try_for_each(|address| web.check(address).map(drop));
            if let Err(error) = checked {
                problem = Some(error);
                continue;
            }
            folders.push(Folder {
                info: info.to_owned(),
                checksum: checksum.map(str::to_owned),
                verified: child_attribute(node, "checksum", "verify") == Some("sha256"),
                data: data.trim_end_matches('/').to_owned(),
                hash_suffix: (child_text(node, "hashes") == Some("sha256")).then_some(".sha256"),
            });
        }
        if folders.is_empty() {
            return Err(problem.unwrap_or_else(|| {
                VelaError::Unsupported("No tiene nada para esta versión de Kodi.".into())
            }));
        }
        Ok(folders)
    }

    /// La versión más alta que sirve para VELA de cada addon. La lista se
    /// guarda en `cache` y solo se vuelve a bajar si ha cambiado.
    pub async fn packages(&self, web: &Web, cache: &Path) -> Result<Vec<Package>> {
        let mut best: BTreeMap<String, Package> = BTreeMap::new();
        for (number, folder) in self.folders.iter().enumerate() {
            let file = cache.join(format!("{}-{number}", self.id));
            let content = folder.download(web, &file).await?;
            let (folder, origin) = (folder.clone(), self.id.clone());
            let found = tokio::task::spawn_blocking(move || folder.list(&content, &origin))
                .await
                .map_err(|error| VelaError::Io(error.to_string()))??;
            for package in found {
                let better = best.get(&package.manifest.id).is_none_or(|known| {
                    version::is_newer(&package.manifest.version, &known.manifest.version)
                });
                if better {
                    best.insert(package.manifest.id.clone(), package);
                }
            }
        }
        Ok(best.into_values().collect())
    }
}

impl Folder {
    async fn download(&self, web: &Web, file: &Path) -> Result<Vec<u8>> {
        let marker = match &self.checksum {
            Some(address) => {
                let content = web.get(address, 4096).await?;
                String::from_utf8_lossy(&content)
                    .split_whitespace()
                    .next()
                    .map(str::to_ascii_lowercase)
            }
            None => None,
        };
        let known = file.with_extension("sum");
        if let Some(marker) = &marker
            && tokio::fs::read_to_string(&known)
                .await
                .is_ok_and(|text| text == *marker)
            && let Ok(content) = tokio::fs::read(file).await
        {
            return Ok(content);
        }
        let content = web.get(&self.info, MAX_INDEX).await?;
        if self.verified && marker.as_deref() != Some(hex(&Sha256::digest(&content)).as_str()) {
            return Err(VelaError::Decode(
                "la lista de addons no coincide con su huella".into(),
            ));
        }
        if let Some(marker) = marker {
            // Primero la lista: una huella sin su lista haría usar una vieja.
            tokio::fs::remove_file(&known).await.ok();
            tokio::fs::write(file, &content).await?;
            tokio::fs::write(&known, marker).await?;
        }
        Ok(content)
    }

    fn list(&self, content: &[u8], origin: &str) -> Result<Vec<Package>> {
        let mut text = String::new();
        if content.starts_with(&[0x1F, 0x8B]) {
            flate2::read::GzDecoder::new(content)
                .take(MAX_INDEX_UNPACKED)
                .read_to_string(&mut text)?;
        } else {
            text = String::from_utf8_lossy(content).into_owned();
        }
        let document = Document::parse(text.trim_start_matches('\u{feff}'))
            .map_err(|error| VelaError::Decode(error.to_string()))?;
        Ok(document
            .root_element()
            .children()
            .filter(|node| node.has_tag_name("addon"))
            .filter_map(|node| self.package(node, origin))
            .collect())
    }

    fn package(&self, node: Node<'_, '_>, origin: &str) -> Option<Package> {
        let manifest = Manifest::parse(node)?;
        if !is_compatible(&manifest) || !is_version(&manifest.version) {
            return None;
        }
        let declared = |tag: &str| {
            node.descendants()
                .find(|child| child.has_tag_name(tag))
                .and_then(|child| child.text())
                .map(str::trim)
        };
        let (id, version) = (&manifest.id, &manifest.version);
        let path = declared("path")
            .filter(|path| is_inside(path))
            .map_or_else(|| format!("{id}/{id}-{version}.zip"), str::to_owned);
        let url = format!("{}/{path}", self.data);
        let hash = self
            .hash_suffix
            .map_or(Hash::None, |suffix| Hash::At(format!("{url}{suffix}")));
        Some(Package {
            icon: is_inside(&manifest.icon)
                .then(|| format!("{}/{id}/{}", self.data, manifest.icon)),
            size: declared("size").and_then(|size| size.parse().ok()),
            file: File::Remote { url, hash },
            origin: Some(origin.to_owned()),
            patch: None,
            manifest,
        })
    }
}

/// El repositorio que un proyecto de GitHub guarda junto a sus paquetes.
pub async fn inside_project(web: &Web, project: &str) -> Result<Option<Package>> {
    let data = format!("{}/{project}/HEAD", web.addresses.github_files);
    let folder = Folder {
        info: format!("{data}/addons.xml"),
        checksum: None,
        verified: false,
        data,
        hash_suffix: None,
    };
    let Some(content) = web.find(&folder.info, MAX_INDEX).await? else {
        return Ok(None);
    };
    let text = String::from_utf8_lossy(&content);
    let document = Document::parse(text.trim_start_matches('\u{feff}'))
        .map_err(|error| VelaError::Decode(error.to_string()))?;
    Ok(document
        .descendants()
        .filter(|node| node.has_tag_name("addon"))
        .filter(|node| Repository::parse(&document.input_text()[node.range()], web).is_ok())
        .find_map(|node| folder.package(node, ""))
        .map(|package| Package {
            origin: None,
            ..package
        }))
}

/// Las versiones acaban en nombres de archivo y en direcciones.
pub fn is_version(version: &str) -> bool {
    !version.is_empty()
        && version.len() <= 80
        && version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-' | '~' | '_' | ':'))
}

/// Ruta relativa que no sale de su carpeta.
fn is_inside(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains([':', '\\', '?', '#', '|'])
        && path.split('/').all(|part| part != "..")
}

/// Funciona en este sistema y con el Python de VELA.
pub fn is_compatible(manifest: &Manifest) -> bool {
    let system = match std::env::consts::OS {
        "macos" => "osx",
        other => other,
    };
    let exact = format!("{system}-{}", std::env::consts::ARCH);
    let platform = manifest.platforms.is_empty()
        || manifest
            .platforms
            .iter()
            .any(|name| name == "all" || name == system || *name == exact);
    let python = manifest
        .requires
        .iter()
        .filter(|need| need.id == "xbmc.python")
        .filter_map(|need| need.version.as_deref())
        .all(|wanted| {
            !version::is_newer(PYTHON_API.0, wanted) && !version::is_newer(wanted, PYTHON_API.1)
        });
    platform && python
}

/// Lo que en Kodi viene de serie, o aquí hace el reproductor.
pub fn is_built_in(id: &str) -> bool {
    ["xbmc.", "kodi.", "inputstream."]
        .iter()
        .any(|prefix| id.starts_with(prefix))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::addons::web::Addresses;

    fn web() -> Result<Web> {
        Web::new(Addresses::default())
    }

    fn repository(inside: &str) -> String {
        format!(
            r#"<addon id="repository.x" version="1"><extension point="xbmc.addon.repository">{inside}</extension></addon>"#
        )
    }

    fn folder(data: &str) -> Folder {
        Folder {
            info: format!("{data}/addons.xml"),
            checksum: None,
            verified: false,
            data: data.into(),
            hash_suffix: Some(".sha256"),
        }
    }

    #[test]
    fn reads_the_folders_that_suit_this_version() -> Result<()> {
        let dir = |limits: &str, name: &str| {
            format!(
                "<dir {limits}><info>https://e.org/{name}/addons.xml</info><checksum verify=\"sha256\">https://e.org/{name}/sum</checksum><datadir>https://e.org/{name}/</datadir><hashes>sha256</hashes></dir>"
            )
        };
        let content = repository(&format!(
            "{}{}{}",
            dir(r#"maxversion="18.9""#, "leia"),
            dir(r#"minversion="19.0.0" maxversion="21.9""#, "omega"),
            dir(r#"minversion="21.9.0""#, "piers"),
        ));
        let folders = Repository::parse(&content, &web()?)?;
        assert_eq!(folders.len(), 1);
        assert_eq!(folders[0].data, "https://e.org/omega");
        assert!(folders[0].verified && folders[0].hash_suffix == Some(".sha256"));

        let old = repository(
            r#"<info compressed="false">https://e.org/addons.xml</info><datadir zip="true">https://e.org</datadir>"#,
        );
        assert_eq!(Repository::parse(&old, &web()?)?.len(), 1);
        Ok(())
    }

    #[test]
    fn refuses_unsafe_or_local_repositories() -> Result<()> {
        for address in ["http://e.org", "http://127.0.0.1:61234", "https://10.0.0.1"] {
            let content = repository(&format!(
                "<dir><info>{address}/addons.xml</info><datadir>{address}</datadir></dir>"
            ));
            assert!(Repository::parse(&content, &web()?).is_err(), "{address}");
        }
        Ok(())
    }

    #[test]
    fn lists_what_vela_can_run() -> Result<()> {
        let addon = |id: &str, version: &str, python: &str, extra: &str| {
            format!(
                r#"<addon id="{id}" name="X" version="{version}"><requires><import addon="xbmc.python" version="{python}"/></requires><extension point="xbmc.addon.metadata">{extra}</extension></addon>"#
            )
        };
        let xml = format!(
            "<addons>{}{}{}{}{}{}</addons>",
            addon(
                "plugin.a",
                "1.0",
                "3.0.0",
                "<path>plugin.a/a-1.0.zip</path>"
            ),
            addon("plugin.b", "1.0", "2.25.0", ""),
            addon(
                "plugin.c",
                "1.0",
                "3.0.1",
                "<platform>android linux</platform>"
            ),
            addon(
                "plugin.d",
                "1.0+x.1",
                "3.0.0",
                "<path>../../fuera.zip</path>"
            ),
            addon("../e", "1.0", "3.0.0", ""),
            addon("plugin.f", "1/../..", "3.0.0", ""),
        );
        let found = folder("https://e.org").list(xml.as_bytes(), "repository.x")?;
        let files: Vec<String> = found
            .iter()
            .map(|package| match &package.file {
                File::Remote { url, hash } => {
                    assert_eq!(*hash, Hash::At(format!("{url}.sha256")));
                    url.clone()
                }
                File::Local(_) => String::new(),
            })
            .collect();
        assert_eq!(
            files,
            [
                "https://e.org/plugin.a/a-1.0.zip",
                "https://e.org/plugin.d/plugin.d-1.0+x.1.zip"
            ]
        );
        Ok(())
    }
}
