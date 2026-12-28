//! Qué addons se pueden instalar o actualizar, y su preparación.
//!
//! Aquí no se cambia nada de lo instalado: se deja listo en una carpeta aparte
//! y `Core` lo pone en su sitio cuando nadie lo está usando.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::addons::installed::{self, Installed, Manifest};
use crate::addons::repository::{
    self, File, Hash, OFFICIAL, Package, Repository, is_built_in, is_compatible, is_version,
};
use crate::addons::web::{Addresses, Web};
use crate::addons::{alfa, github, install, version};
use crate::database::{Database, now_millis};
use crate::errors::{Result, VelaError};

const MAX_PACKAGE: u64 = 600 * 1024 * 1024;
const MAX_PAGE: usize = 2 * 1024 * 1024;
/// Las listas se dan por buenas durante un rato mientras se mira el catálogo.
const BROWSING: Duration = Duration::from_secs(30 * 60);
/// Al buscar actualizaciones, solo durante la propia búsqueda.
const CHECKING: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AddonKind {
    Video,
    Repository,
    Other,
}

impl AddonKind {
    fn of(manifest: &Manifest) -> Self {
        if manifest.is_video {
            Self::Video
        } else if manifest.is_repository {
            Self::Repository
        } else {
            Self::Other
        }
    }
}

/// Un addon que se puede instalar, como lo ve la interfaz.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: Option<String>,
    pub summary: Option<String>,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub size: Option<u64>,
    pub kind: AddonKind,
    /// De dónde sale, con palabras.
    pub origin: Option<String>,
    pub installed: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub offers: Vec<Offer>,
    /// Repositorios que no han respondido.
    pub failed: Vec<String>,
}

/// Un addon de vídeo o un repositorio que ya está en VELA.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddonState {
    pub id: String,
    pub name: String,
    pub version: String,
    pub kind: AddonKind,
    pub icon: Option<PathBuf>,
    pub origin: Option<String>,
    pub update: Option<String>,
    pub previous: Option<String>,
    /// Por qué VELA no puede usar un repositorio.
    pub problem: Option<String>,
    /// Viene con VELA y no se puede quitar.
    pub built_in: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddonsState {
    pub addons: Vec<AddonState>,
    pub checked_at: Option<i64>,
    /// Addons de los que no se ha podido saber si hay versión nueva.
    pub failed: Vec<String>,
}

#[derive(Default)]
struct News {
    checked_at: Option<i64>,
    updates: HashMap<String, String>,
    failed: Vec<String>,
}

struct Index {
    read_at: Instant,
    packages: Arc<Vec<Package>>,
}

pub struct Store {
    home: PathBuf,
    cache: PathBuf,
    pub web: Web,
    database: Database,
    indexes: tokio::sync::Mutex<HashMap<String, Index>>,
    news: Mutex<News>,
    /// Lo encontrado en la última dirección o archivo que ha dado el usuario.
    found: Mutex<Option<Package>>,
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .unwrap_or_else(|error| Err(VelaError::Io(error.to_string())))
}

impl Store {
    pub fn new(
        home: &Path,
        cache: &Path,
        database: Database,
        addresses: Addresses,
    ) -> Result<Self> {
        let cache = cache.join("repositories");
        std::fs::create_dir_all(&cache)?;
        install::recover(home);
        Ok(Self {
            home: home.to_owned(),
            cache,
            web: Web::new(addresses)?,
            database,
            indexes: tokio::sync::Mutex::default(),
            news: Mutex::default(),
            found: Mutex::default(),
        })
    }

    pub fn installed(&self, id: &str) -> Option<Installed> {
        installed::is_addon_id(id)
            .then(|| installed::read(&self.home.join("addons").join(id)))
            .flatten()
    }

    /// Vídeo o repositorio: lo que el usuario instala, actualiza y quita.
    pub fn managed(&self, id: &str) -> Result<Installed> {
        self.installed(id)
            .filter(|addon| AddonKind::of(addon) != AddonKind::Other)
            .ok_or_else(|| VelaError::InvalidInput("Ese addon no está en VELA.".into()))
    }

    /// Los que VELA puede leer. El oficial va primero: si un addon está en
    /// varios, manda él.
    fn repositories(&self) -> Vec<Repository> {
        let mut found = vec![Repository::official(&self.web)];
        found.extend(
            installed::all(&self.home)
                .iter()
                .filter(|addon| addon.is_repository && addon.id != OFFICIAL)
                .filter_map(|addon| Repository::read(addon, &self.web).ok()),
        );
        found
    }

    async fn packages(
        &self,
        repository: &Repository,
        max_age: Duration,
    ) -> Result<Arc<Vec<Package>>> {
        let mut indexes = self.indexes.lock().await;
        if let Some(index) = indexes.get(&repository.id)
            && index.read_at.elapsed() < max_age
        {
            return Ok(index.packages.clone());
        }
        let packages = Arc::new(repository.packages(&self.web, &self.cache).await?);
        indexes.insert(
            repository.id.clone(),
            Index {
                read_at: Instant::now(),
                packages: packages.clone(),
            },
        );
        Ok(packages)
    }

    /// Añade a Alfa su corrección más reciente.
    async fn dress(&self, mut package: Package) -> Package {
        if package.manifest.id == alfa::ID && package.patch.is_none() {
            match alfa::patch_for(&self.web, &package.manifest.version).await {
                Ok(Some(patch)) => {
                    package.manifest.version.clone_from(&patch.version);
                    package.patch = Some(patch);
                }
                Ok(None) => {}
                Err(error) => tracing::warn!(%error, "no se sabe si Alfa tiene correcciones"),
            }
        }
        package
    }

    // --- Catálogo ---

    fn offer(&self, package: &Package, origin: Option<String>) -> Offer {
        let manifest = package.manifest.clone();
        Offer {
            kind: AddonKind::of(&manifest),
            installed: self
                .installed(&manifest.id)
                .map(|addon| addon.manifest.version),
            id: manifest.id,
            name: manifest.name,
            version: manifest.version,
            author: manifest.author,
            summary: manifest.summary,
            description: manifest.description,
            icon: package.icon.clone(),
            size: package.size,
            origin,
        }
    }

    /// Addons de vídeo de todos los repositorios.
    pub async fn catalog(&self) -> Catalog {
        let mut offers: BTreeMap<String, (bool, Offer)> = BTreeMap::new();
        let mut failed = Vec::new();
        let mut known = HashSet::new();
        let mut listed = Vec::new();
        for repository in self.repositories() {
            match self.packages(&repository, BROWSING).await {
                Ok(packages) => {
                    known.extend(packages.iter().map(|package| package.manifest.id.clone()));
                    listed.push((repository, packages));
                }
                Err(error) => {
                    tracing::warn!(%error, repository = repository.id, "no se puede leer");
                    failed.push(repository.name);
                }
            }
        }
        for (repository, packages) in listed {
            for package in packages.iter() {
                let manifest = &package.manifest;
                // Los que piden piezas que nadie ofrece no llegarían a abrirse.
                let complete = manifest
                    .requires
                    .iter()
                    .all(|need| need.optional || is_built_in(&need.id) || known.contains(&need.id));
                if manifest.is_video && !manifest.is_broken && complete {
                    offers.entry(manifest.id.clone()).or_insert_with(|| {
                        (
                            repository.id == OFFICIAL,
                            self.offer(package, Some(repository.name.clone())),
                        )
                    });
                }
            }
        }
        // Primero, lo de los repositorios que ha añadido el usuario.
        let mut offers: Vec<(bool, Offer)> = offers.into_values().collect();
        offers.sort_by_cached_key(|(official, offer)| (*official, offer.name.to_lowercase()));
        Catalog {
            offers: offers.into_iter().map(|(_, offer)| offer).collect(),
            failed,
        }
    }

    async fn search(
        &self,
        id: &str,
        least: Option<&str>,
        preferred: Option<&str>,
        max_age: Duration,
    ) -> Result<Option<Package>> {
        let mut repositories = self.repositories();
        repositories.sort_by_key(|repository| Some(repository.id.as_str()) != preferred);
        let mut problem = None;
        for repository in repositories {
            match self.packages(&repository, max_age).await {
                Ok(packages) => {
                    let found = packages.iter().find(|package| {
                        package.manifest.id == id
                            && least.is_none_or(|least| {
                                !version::is_newer(least, &package.manifest.version)
                            })
                    });
                    if let Some(package) = found {
                        return Ok(Some(self.dress(package.clone()).await));
                    }
                }
                Err(error) => problem = Some(error),
            }
        }
        problem.map_or(Ok(None), Err)
    }

    /// Un addon del catálogo.
    pub async fn in_catalog(&self, id: &str) -> Result<Package> {
        self.search(id, None, None, BROWSING)
            .await?
            .ok_or_else(|| VelaError::Unsupported("Ese addon ya no está en el catálogo.".into()))
    }

    // --- Direcciones y archivos que da el usuario ---

    /// Busca un addon en la dirección de un repositorio, un zip o un proyecto
    /// de GitHub.
    pub async fn locate(&self, address: &str) -> Result<Offer> {
        let address = address.trim();
        let address = match address.split_once("://") {
            // Muchas instrucciones antiguas dan la dirección sin cifrar.
            Some(("http", rest)) if !self.web.addresses.local => format!("https://{rest}"),
            Some(_) => address.to_owned(),
            None => format!("https://{address}"),
        };
        let url = self.web.check(&address)?;
        let is_zip = |path: &str| path.to_ascii_lowercase().ends_with(".zip");
        let package = if is_zip(url.path()) {
            self.fetch(url.as_str()).await?
        } else if let Some(project) = github::project_of(url.as_str()) {
            match github::latest(&self.web, &project).await {
                Err(VelaError::Unsupported(reason)) => {
                    let inside = repository::inside_project(&self.web, &project).await?;
                    inside.ok_or(VelaError::Unsupported(reason))?
                }
                other => other?,
            }
        } else {
            let page = self.web.get(url.as_str(), MAX_PAGE).await?;
            let link = repository_link(&String::from_utf8_lossy(&page))
                .and_then(|link| url.join(&link).ok())
                .ok_or_else(|| {
                    VelaError::InvalidInput(
                        "En esa dirección no hay ningún repositorio de Kodi.".into(),
                    )
                })?;
            self.fetch(link.as_str()).await?
        };
        self.keep_found(package)
    }

    async fn fetch(&self, address: &str) -> Result<Package> {
        let file = self.downloads()?.join("encontrado.zip");
        self.web.save(address, &file, MAX_PACKAGE, &|_| {}).await?;
        inspect(file).await
    }

    pub async fn open_file(&self, file: PathBuf) -> Result<Offer> {
        self.keep_found(inspect(file).await?)
    }

    fn keep_found(&self, package: Package) -> Result<Offer> {
        let manifest = &package.manifest;
        if !is_compatible(manifest) || !is_version(&manifest.version) {
            return Err(VelaError::Unsupported(format!(
                "{} no es para esta versión de Kodi o para este sistema.",
                manifest.name
            )));
        }
        let origin = package.origin.as_deref().and_then(github::from_origin);
        let offer = self.offer(
            &package,
            origin.map(|project| format!("GitHub ({project})")),
        );
        if offer.kind == AddonKind::Other {
            return Err(VelaError::Unsupported(format!(
                "{} no es un addon de vídeo ni un repositorio.",
                offer.name
            )));
        }
        *lock(&self.found) = Some(package);
        Ok(offer)
    }

    /// Lo último que se encontró, si es `id`.
    pub fn found(&self, id: &str) -> Result<Package> {
        lock(&self.found)
            .clone()
            .filter(|package| package.manifest.id == id)
            .ok_or_else(|| VelaError::InvalidInput("Vuelve a buscar ese addon.".into()))
    }

    // --- Actualizaciones ---

    /// La última versión, en el sitio del que salió. Si no se sabe cuál fue,
    /// el primero que lo tenga, y ese queda apuntado.
    pub async fn latest(&self, addon: &Installed) -> Result<Option<Package>> {
        let id = &addon.id;
        let origins = self.database.origins().await?;
        let origin = origins.get(id).map(String::as_str);
        if let Some(project) = origin.and_then(github::from_origin) {
            let package = github::latest(&self.web, project).await?;
            return Ok((package.manifest.id == *id).then_some(package));
        }
        let mut places = self.repositories();
        if let Some(known) = places
            .iter()
            .position(|place| Some(place.id.as_str()) == origin)
        {
            places = vec![places.swap_remove(known)];
        } else if addon.is_repository {
            // Un repositorio solo se actualiza desde sí mismo.
            places.retain(|place| place.id == *id);
        }
        for place in places {
            let packages = self.packages(&place, CHECKING).await?;
            if let Some(package) = packages.iter().find(|package| package.manifest.id == *id) {
                self.database.set_origin(id, Some(&place.id)).await?;
                return Ok(Some(self.dress(package.clone()).await));
            }
        }
        let Some(project) = addon.source.as_deref().and_then(github::project_of) else {
            return Ok(None);
        };
        match github::latest(&self.web, &project).await {
            Ok(package) if package.manifest.id == *id => {
                self.database
                    .set_origin(id, package.origin.as_deref())
                    .await?;
                Ok(Some(package))
            }
            // El proyecto existe, pero no publica el addon así.
            Ok(_) | Err(VelaError::Unsupported(_)) => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Pregunta por versiones nuevas. No instala nada.
    pub async fn check(&self) {
        let mut news = News::default();
        for addon in installed::all(&self.home) {
            if AddonKind::of(&addon) == AddonKind::Other || addon.id == OFFICIAL {
                continue;
            }
            match self.latest(&addon).await {
                Ok(Some(package))
                    if version::is_newer(&package.manifest.version, &addon.version) =>
                {
                    news.updates
                        .insert(addon.manifest.id, package.manifest.version);
                }
                Ok(_) => {}
                Err(error) => {
                    tracing::warn!(%error, addon = addon.id, "no se sabe si hay versión nueva");
                    news.failed.push(addon.manifest.name);
                }
            }
        }
        news.checked_at = Some(now_millis());
        *lock(&self.news) = news;
    }

    /// Hay una versión nueva conocida, o ha dejado de haberla.
    pub fn set_update(&self, id: &str, version: Option<String>) {
        let updates = &mut lock(&self.news).updates;
        match version {
            Some(version) => updates.insert(id.to_owned(), version),
            None => updates.remove(id),
        };
    }

    pub async fn state(&self) -> Result<AddonsState> {
        let origins = self.database.origins().await?;
        let present = installed::all(&self.home);
        let previous: HashMap<String, String> = install::previous_versions(&self.home)
            .into_iter()
            .map(|addon| (addon.manifest.id, addon.manifest.version))
            .collect();
        let official = Repository::official(&self.web);
        let place = |origin: &String| -> Option<String> {
            if let Some(project) = github::from_origin(origin) {
                return Some(format!("GitHub ({project})"));
            }
            if *origin == OFFICIAL {
                return Some(official.name.clone());
            }
            present
                .iter()
                .find(|addon| addon.id == *origin)
                .map(|addon| addon.name.clone())
        };
        let news = lock(&self.news);
        let mut addons = vec![AddonState {
            id: official.id.clone(),
            name: official.name.clone(),
            version: official.version.clone(),
            kind: AddonKind::Repository,
            icon: None,
            origin: None,
            update: None,
            previous: None,
            problem: None,
            built_in: true,
        }];
        addons.extend(
            present
                .iter()
                .filter(|addon| AddonKind::of(addon) != AddonKind::Other && addon.id != OFFICIAL)
                .map(|addon| AddonState {
                    id: addon.id.clone(),
                    name: addon.name.clone(),
                    version: addon.version.clone(),
                    kind: AddonKind::of(addon),
                    icon: addon.icon.clone(),
                    origin: origins.get(&addon.id).and_then(place),
                    update: news.updates.get(&addon.id).cloned(),
                    previous: previous.get(&addon.id).cloned(),
                    problem: (AddonKind::of(addon) == AddonKind::Repository)
                        .then(|| Repository::read(addon, &self.web).err())
                        .flatten()
                        .map(|error| error.to_string()),
                    built_in: false,
                }),
        );
        Ok(AddonsState {
            addons,
            checked_at: news.checked_at,
            failed: news.failed.clone(),
        })
    }

    // --- Preparación ---

    /// `package` y lo que le falte, con él en último lugar. Lo que ya está y
    /// sirve no se toca.
    pub async fn plan(&self, package: Package) -> Result<Vec<Package>> {
        let origin = package.origin.clone();
        let mut chosen: Vec<Package> = Vec::new();
        let mut settled: HashSet<String> = HashSet::from([package.manifest.id.clone()]);
        let mut pending: VecDeque<_> = package.manifest.requires.clone().into();
        while let Some(need) = pending.pop_front() {
            if need.optional || is_built_in(&need.id) {
                continue;
            }
            let least = need.version.as_deref();
            let serves =
                |version: &str| least.is_none_or(|least| !version::is_newer(least, version));
            if settled.contains(&need.id) {
                let short = chosen
                    .iter()
                    .find(|other| other.manifest.id == need.id && !serves(&other.manifest.version));
                if short.is_none() {
                    continue;
                }
                return Err(missing(&package.manifest.name, &need.id, least));
            }
            if let Some(present) = self.installed(&need.id)
                && serves(&present.version)
            {
                settled.insert(need.id);
                pending.extend(present.manifest.requires);
                continue;
            }
            let found = self
                .search(&need.id, least, origin.as_deref(), BROWSING)
                .await?
                .ok_or_else(|| missing(&package.manifest.name, &need.id, least))?;
            settled.insert(need.id);
            pending.extend(found.manifest.requires.clone());
            chosen.push(found);
        }
        if package.manifest.id == alfa::ID {
            for id in alfa::EXTRAS {
                if self.installed(id).is_none()
                    && let Ok(Some(found)) = self.search(id, None, None, BROWSING).await
                {
                    chosen.push(found);
                }
            }
        }
        chosen.reverse();
        chosen.push(package);
        Ok(chosen)
    }

    fn downloads(&self) -> Result<PathBuf> {
        let folder = self.home.join("temp").join("descargas");
        std::fs::create_dir_all(&folder)?;
        Ok(folder)
    }

    /// Baja, comprueba y descomprime `package` donde `install::swap` lo espera.
    pub async fn prepare(
        &self,
        package: &Package,
        progress: &(dyn Fn(f32) + Send + Sync),
    ) -> Result<()> {
        let id = package.manifest.id.clone();
        let downloads = self.downloads()?;
        let (zip, fix) = (
            downloads.join(format!("{id}.zip")),
            downloads.join(format!("{id}.fix.zip")),
        );
        let result = self.prepare_in(package, &zip, &fix, progress).await;
        for file in [zip, fix] {
            tokio::fs::remove_file(file).await.ok();
        }
        if result.is_err() {
            let staging = install::staging(&self.home, &id);
            blocking(move || install::remove_folder(&staging))
                .await
                .ok();
        }
        result
    }

    async fn prepare_in(
        &self,
        package: &Package,
        zip: &Path,
        fix: &Path,
        progress: &(dyn Fn(f32) + Send + Sync),
    ) -> Result<()> {
        let source = match &package.file {
            File::Local(file) => file.clone(),
            File::Remote { url, hash } => {
                let expected = match hash {
                    Hash::None => None,
                    Hash::Known(hash) => Some(hash.clone()),
                    Hash::At(address) => {
                        let content = self.web.get(address, 4096).await?;
                        String::from_utf8_lossy(&content)
                            .split_whitespace()
                            .next()
                            .map(str::to_ascii_lowercase)
                    }
                };
                let saved = self.web.save(url, zip, MAX_PACKAGE, progress).await?;
                if !matches!(hash, Hash::None) && expected.as_deref() != Some(&saved.sha256) {
                    return Err(VelaError::Decode(format!(
                        "el paquete de {} no coincide con su huella y no se ha instalado",
                        package.manifest.name
                    )));
                }
                zip.to_owned()
            }
        };
        if let Some(patch) = &package.patch {
            self.web.save(&patch.url, fix, MAX_PACKAGE, &|_| {}).await?;
        }
        let (package, fix) = (package.clone(), fix.to_owned());
        let staging = install::staging(&self.home, &package.manifest.id);
        let web = self.web.clone();
        blocking(move || {
            let wanted = &package.manifest;
            install::unpack(&source, &staging)?;
            if let Some(patch) = &package.patch {
                install::unpack_over(&fix, &staging)?;
                alfa::record(&staging, patch)?;
            }
            if wanted.id == alfa::ID {
                alfa::choose_modules(&staging)?;
            }
            // Lo anunciado y lo que trae el zip tienen que ser lo mismo.
            let Some(got) = installed::read(&staging)
                .filter(|got| got.id == wanted.id && got.version == wanted.version)
            else {
                return Err(VelaError::Decode(format!(
                    "el paquete de {} no contiene lo que anuncia y no se ha instalado",
                    wanted.name
                )));
            };
            if got.is_repository
                && let Err(error) = Repository::read(&got, &web)
            {
                let reason = match error {
                    VelaError::Unsupported(_) => {
                        "Su lista de addons no está en un servidor público con HTTPS.".to_owned()
                    }
                    other => other.to_string(),
                };
                return Err(VelaError::Unsupported(format!(
                    "VELA no puede usar {}. {reason}",
                    wanted.name
                )));
            }
            Ok(())
        })
        .await
    }
}

async fn inspect(file: PathBuf) -> Result<Package> {
    blocking(move || {
        Ok(Package {
            manifest: install::inspect(&file)?,
            size: std::fs::metadata(&file).ok().map(|data| data.len()),
            file: File::Local(file),
            origin: None,
            icon: None,
            patch: None,
        })
    })
    .await
}

fn missing(name: &str, id: &str, least: Option<&str>) -> VelaError {
    let version = least.map(|least| format!(" {least}")).unwrap_or_default();
    VelaError::Unsupported(format!(
        "{name} necesita {id}{version} y ningún repositorio de VELA lo tiene."
    ))
}

/// El enlace a la versión más alta de un `repository.*.zip` en una página.
fn repository_link(page: &str) -> Option<String> {
    let mut best: Option<(&str, &str)> = None;
    for part in page.split("href=").skip(1) {
        let Some(quote) = part.chars().next().filter(|c| matches!(c, '"' | '\'')) else {
            continue;
        };
        let Some(link) = part[1..].split(quote).next() else {
            continue;
        };
        let name = link.rsplit('/').next().unwrap_or(link);
        let Some(stem) = name
            .strip_suffix(".zip")
            .filter(|stem| stem.starts_with("repository."))
        else {
            continue;
        };
        let number = stem.rsplit_once('-').map_or("", |(_, number)| number);
        if best.is_none_or(|(known, _)| version::is_newer(number, known)) {
            best = Some((number, link));
        }
    }
    best.map(|(_, link)| link.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_repository_in_a_page() {
        let page = r#"<a href="../">..</a><a href="plugin.video.a-1.zip">x</a>
            <a href='repository.x-1.9.zip'>x</a><a class="b" href="/zips/repository.x-1.10.zip">x</a>"#;
        assert_eq!(
            repository_link(page).as_deref(),
            Some("/zips/repository.x-1.10.zip")
        );
        assert_eq!(repository_link("<a href=\"otro.zip\">"), None);
    }
}
