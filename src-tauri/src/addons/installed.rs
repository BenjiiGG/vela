//! Addons que hay en una carpeta con la estructura de Kodi, y lo que declaran.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use roxmltree::{Document, Node};

use super::alfa;
use crate::providers::normalize::{clean_text, non_empty};

/// Lo que un addon dice de sí mismo en `addon.xml`, esté instalado o en un
/// repositorio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: Option<String>,
    pub summary: Option<String>,
    pub description: Option<String>,
    /// Rutas dentro del addon.
    pub icon: String,
    pub fanart: String,
    /// Página del proyecto.
    pub source: Option<String>,
    /// Aporta contenido de vídeo que se puede abrir.
    pub is_video: bool,
    /// Además ofrece música o imágenes: hay que decirle qué se quiere.
    pub is_mixed: bool,
    pub is_repository: bool,
    pub has_service: bool,
    /// Su autor lo da por roto.
    pub is_broken: bool,
    pub platforms: Vec<String>,
    pub requires: Vec<Requirement>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Requirement {
    pub id: String,
    pub version: Option<String>,
    pub optional: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub manifest: Manifest,
    pub icon: Option<PathBuf>,
    pub fanart: Option<PathBuf>,
    pub has_settings: bool,
    pub folder: PathBuf,
}

impl std::ops::Deref for Installed {
    type Target = Manifest;

    fn deref(&self) -> &Manifest {
        &self.manifest
    }
}

/// Los identificadores acaban formando rutas: nada de separadores ni `..`.
pub fn is_addon_id(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('.')
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn text_in_spanish(metadata: Node<'_, '_>, tag: &str) -> Option<String> {
    let texts = || metadata.children().filter(|node| node.has_tag_name(tag));
    let language = |node: &Node<'_, '_>| node.attribute("lang").unwrap_or("en").to_owned();
    texts()
        .find(|node| language(node).starts_with("es"))
        .or_else(|| texts().find(|node| language(node).starts_with("en")))
        .or_else(|| texts().next())
        .and_then(|node| node.text())
        .map(clean_text)
        .and_then(non_empty)
}

impl Manifest {
    /// `root` es el elemento `<addon>`.
    pub fn parse(root: Node<'_, '_>) -> Option<Self> {
        let id = root.attribute("id").filter(|id| is_addon_id(id))?;
        let extension = |point: &str| {
            root.children()
                .find(|node| node.attribute("point") == Some(point))
        };
        let provides: Vec<&str> = extension("xbmc.python.pluginsource")
            .and_then(|node| node.children().find(|child| child.has_tag_name("provides")))
            .and_then(|node| node.text())
            .map(|text| text.split_whitespace().collect())
            .unwrap_or_default();
        let metadata =
            extension("xbmc.addon.metadata").or_else(|| extension("kodi.addon.metadata"));
        let declared = |tag: &str| {
            metadata
                .and_then(|node| node.descendants().find(|child| child.has_tag_name(tag)))
                .and_then(|node| node.text())
                .map(|text| text.trim().to_owned())
                .and_then(non_empty)
        };
        let is_broken = declared("broken").is_some()
            || metadata
                .and_then(|node| {
                    node.children()
                        .find(|child| child.has_tag_name("lifecyclestate"))
                })
                .is_some_and(|node| node.attribute("type") == Some("broken"));
        Some(Self {
            name: clean_text(root.attribute("name").unwrap_or(id)),
            version: root.attribute("version").unwrap_or_default().to_owned(),
            author: root
                .attribute("provider-name")
                .map(clean_text)
                .and_then(non_empty),
            summary: metadata.and_then(|node| text_in_spanish(node, "summary")),
            description: metadata.and_then(|node| text_in_spanish(node, "description")),
            icon: declared("icon").unwrap_or_else(|| "icon.png".into()),
            fanart: declared("fanart").unwrap_or_else(|| "fanart.jpg".into()),
            source: declared("source"),
            is_video: provides.contains(&"video"),
            is_mixed: provides.len() > 1,
            is_repository: extension("xbmc.addon.repository").is_some(),
            has_service: extension("xbmc.service").is_some(),
            is_broken,
            platforms: declared("platform")
                .map(|text| text.split_whitespace().map(str::to_owned).collect())
                .unwrap_or_default(),
            requires: root
                .descendants()
                .filter(|node| node.has_tag_name("import"))
                .filter_map(|node| {
                    Some(Requirement {
                        id: node
                            .attribute("addon")
                            .filter(|id| is_addon_id(id))?
                            .to_owned(),
                        version: node.attribute("version").map(str::to_owned),
                        optional: node.attribute("optional") == Some("true"),
                    })
                })
                .collect(),
            id: id.to_owned(),
        })
    }
}

pub fn read(folder: &Path) -> Option<Installed> {
    let content = std::fs::read_to_string(folder.join("addon.xml")).ok()?;
    let document = Document::parse(content.trim_start_matches('\u{feff}')).ok()?;
    let mut manifest = Manifest::parse(document.root_element())?;
    if let Some(version) = alfa::patched_version(&manifest, folder) {
        manifest.version = version;
    }
    let picture = |relative: &str| {
        let path = folder.join(relative);
        path.is_file().then_some(path)
    };
    Some(Installed {
        icon: picture(&manifest.icon),
        fanart: picture(&manifest.fanart),
        has_settings: folder.join("resources").join("settings.xml").is_file(),
        folder: folder.to_owned(),
        manifest,
    })
}

/// Todo lo que hay en `home`, por nombre.
pub fn all(home: &Path) -> Vec<Installed> {
    let Ok(entries) = std::fs::read_dir(home.join("addons")) else {
        return Vec::new();
    };
    let mut found: Vec<Installed> = entries
        .flatten()
        // Las carpetas a medio copiar empiezan por punto.
        .filter(|entry| entry.file_name().to_str().is_some_and(is_addon_id))
        .filter_map(|entry| read(&entry.path()))
        .collect();
    found.sort_by_key(|addon| addon.name.to_lowercase());
    found
}

/// Addons de vídeo de `home`, por nombre.
pub fn video_addons(home: &Path) -> Vec<Installed> {
    let mut found = all(home);
    found.retain(|addon| addon.is_video);
    found
}

/// Lo que `addon` necesita y está disponible, directa o indirectamente.
pub fn dependencies(home: &Path, addon: &Installed) -> Vec<Installed> {
    let mut seen = BTreeSet::new();
    let needed = |addon: &Installed| -> Vec<String> {
        addon.requires.iter().map(|need| need.id.clone()).collect()
    };
    let mut pending = needed(addon);
    let mut found = Vec::new();
    while let Some(id) = pending.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        // Las que no están las trae Kodi de serie (`xbmc.python`) o son opcionales.
        if let Some(dependency) = read(&home.join("addons").join(&id)) {
            pending.extend(needed(&dependency));
            found.push(dependency);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(home: &Path, id: &str, xml: &str) -> std::io::Result<()> {
        let folder = home.join("addons").join(id);
        std::fs::create_dir_all(&folder)?;
        std::fs::write(folder.join("addon.xml"), xml)
    }

    #[test]
    fn reads_video_addons_and_their_dependencies() -> std::io::Result<()> {
        let home = tempfile::tempdir()?;
        write(
            home.path(),
            "plugin.video.x",
            r#"<addon id="plugin.video.x" name="[B]Equis[/B]" version="1.2">
                <requires><import addon="xbmc.python"/><import addon="script.module.a"/></requires>
                <extension point="xbmc.python.pluginsource" library="x.py"><provides>video audio</provides></extension>
                <extension point="xbmc.addon.metadata"><summary lang="en">Hi</summary><summary lang="es_ES">Hola</summary></extension>
            </addon>"#,
        )?;
        write(
            home.path(),
            "script.module.a",
            r#"<addon id="script.module.a" version="1"><requires><import addon="script.module.b"/></requires></addon>"#,
        )?;
        write(
            home.path(),
            "script.module.b",
            r#"<addon id="script.module.b" version="1"><requires><import addon="script.module.a"/></requires></addon>"#,
        )?;
        write(home.path(), "raro", r#"<addon id="../fuera" version="1"/>"#)?;
        write(home.path(), "roto", "<addon")?;

        let found = video_addons(home.path());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "Equis");
        assert!(found[0].is_mixed);
        assert_eq!(found[0].summary.as_deref(), Some("Hola"));
        let needed: Vec<String> = dependencies(home.path(), &found[0])
            .into_iter()
            .map(|addon| addon.manifest.id)
            .collect();
        assert_eq!(needed, ["script.module.a", "script.module.b"]);
        Ok(())
    }

    #[test]
    fn ids_cannot_leave_the_folder() {
        assert!(is_addon_id("plugin.video.x-1_b"));
        for id in ["", "..", "../x", "a/b", "a\\b", "a:b"] {
            assert!(!is_addon_id(id), "{id}");
        }
    }
}
