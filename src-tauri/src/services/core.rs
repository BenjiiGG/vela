//! Núcleo de VELA: une addons, caché y reproducción.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
use std::time::{Duration, Instant};

use serde::Serialize;
use tokio::sync::broadcast;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use super::directories::Directories;
use super::images::ImageService;
use super::store::{AddonsState, Catalog, Offer, Store};
use crate::addons::host::{Order, Timing};
use crate::addons::protocol::Action;
use crate::addons::repository::Package;
use crate::addons::web::Addresses;
use crate::addons::{
    AddonHost, Dialog, HostEvent, Request, Runtime, import, install, installed, version,
};
use crate::config::Settings;
use crate::database::Database;
use crate::errors::{Result, VelaError};
use crate::models::{DirectoryPage, MediaItem, Pin, PlaybackState, PlaybackStatus, ProviderInfo};
use crate::playback::{PlaybackController, PlaybackEngine};
use crate::providers::normalize::stable_id;
use crate::providers::{self, MediaProvider, Registry};

const SEARCH_LIMIT: usize = 60;
/// Servicios que VELA no pone en marcha. El de Alfa actualiza el addon por su
/// cuenta, y aquí nada se actualiza sin que el usuario lo pida.
const SKIPPED_SERVICES: [&str; 1] = ["plugin.video.alfa"];

/// Lo que el núcleo comunica a la interfaz.
#[derive(Debug, Clone, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum UiEvent {
    ProvidersChanged,
    /// Ha cambiado lo instalado o lo que se sabe de versiones nuevas.
    AddonsChanged,
    DirectoryUpdated {
        path: String,
    },
    /// Un addon pregunta algo y espera.
    Dialog {
        dialog: Dialog,
    },
    DialogClosed {
        id: u64,
    },
    Progress {
        id: u64,
        title: String,
        text: String,
        percent: u8,
        background: bool,
    },
    ProgressClosed {
        id: u64,
    },
    Toast {
        title: String,
        text: String,
        error: bool,
    },
    /// Un addon abre una de sus carpetas.
    Navigate {
        path: String,
        replace: bool,
    },
    /// Un addon pide releer la carpeta que se está viendo.
    Refresh,
    Playback {
        state: Box<PlaybackState>,
    },
    PlaybackStarted,
    PlaybackFinished,
    HistoryChanged,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostics {
    pub vela_version: &'static str,
    pub addons_folder: PathBuf,
    pub timings: Vec<Timing>,
    pub image_cache_bytes: u64,
}

pub struct Core {
    pub database: Database,
    pub images: ImageService,
    pub playback: Arc<PlaybackController>,
    pub host: AddonHost,
    engine: Arc<dyn PlaybackEngine>,
    directories: Directories,
    events: broadcast::Sender<UiEvent>,
    settings: RwLock<Settings>,
    registry: RwLock<Registry>,
    requests: Mutex<HashMap<String, CancellationToken>>,
    services: Mutex<HashMap<String, Service>>,
    store: Store,
    /// Los cambios de addons, de uno en uno.
    changing: tokio::sync::Mutex<()>,
}

struct Service {
    token: CancellationToken,
    task: JoinHandle<()>,
}

fn read<T: Clone>(lock: &RwLock<T>) -> T {
    lock.read().unwrap_or_else(PoisonError::into_inner).clone()
}

fn write<T>(lock: &RwLock<T>, value: T) {
    *lock.write().unwrap_or_else(PoisonError::into_inner) = value;
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Core {
    /// Requiere un runtime de Tokio activo.
    pub fn start(
        database: Database,
        cache: &Path,
        runtime: Runtime,
        engine: Arc<dyn PlaybackEngine>,
        addresses: Addresses,
    ) -> Result<Arc<Self>> {
        // Unos ajustes dañados no deben impedir abrir la aplicación.
        let settings: Settings = database.load_settings()?;
        let settings = match settings.validate() {
            Ok(()) => settings,
            Err(_) => Settings::default(),
        };
        // Tiene que existir ya para poder dar permiso a sus imágenes.
        std::fs::create_dir_all(runtime.home.join("addons"))?;
        let images = ImageService::new(cache.join("images"))?;
        images.allow_folders([runtime.home.join("addons")]);
        let store = Store::new(&runtime.home, cache, database.clone(), addresses)?;
        let events = broadcast::Sender::new(512);
        let host = AddonHost::new(runtime);
        let core = Arc::new(Self {
            playback: PlaybackController::spawn(
                engine.clone(),
                host.clone(),
                database.clone(),
                events.clone(),
                settings.playback.hardware_decoding,
            ),
            directories: Directories::new(database.clone(), events.clone()),
            registry: RwLock::default(),
            requests: Mutex::default(),
            services: Mutex::default(),
            store,
            changing: tokio::sync::Mutex::default(),
            settings: RwLock::new(settings),
            database,
            images,
            host,
            engine,
            events,
        });
        tokio::spawn(core.clone().follow_addons());
        core.reload_providers();
        Ok(core)
    }

    pub fn events(&self) -> broadcast::Receiver<UiEvent> {
        self.events.subscribe()
    }

    fn emit(&self, event: UiEvent) {
        self.events.send(event).ok();
    }

    /// Guarda por dónde iba el vídeo y cierra los addons con orden.
    pub async fn close(&self) {
        self.playback.save_progress().await;
        self.engine.shutdown();
        for service in lock(&self.services).values() {
            service.token.cancel();
        }
        self.host.shutdown().await;
    }

    // --- Addons ---

    async fn follow_addons(self: Arc<Self>) {
        let mut events = self.host.events();
        loop {
            let event = match events.recv().await {
                Ok(event) => event,
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => return,
            };
            match event {
                HostEvent::Ask(dialog) => self.emit(UiEvent::Dialog { dialog }),
                HostEvent::AskClosed(id) => self.emit(UiEvent::DialogClosed { id }),
                HostEvent::Progress {
                    id,
                    title,
                    text,
                    percent,
                    background,
                } => self.emit(UiEvent::Progress {
                    id,
                    title,
                    text,
                    percent,
                    background,
                }),
                HostEvent::ProgressClosed(id) => self.emit(UiEvent::ProgressClosed { id }),
                HostEvent::Toast { title, text, error } => {
                    self.emit(UiEvent::Toast { title, text, error });
                }
                HostEvent::Unsupported { addon } => {
                    let name = self
                        .provider(&addon)
                        .map_or(addon, |provider| provider.info().name.clone());
                    self.emit(UiEvent::Toast {
                        title: name,
                        text: "Ha abierto una ventana propia que VELA no puede mostrar.".into(),
                        error: true,
                    });
                }
                HostEvent::Player { command, value } => {
                    self.playback.addon_command(&command, &value);
                }
                HostEvent::Order(Order::Play { url, item }) => {
                    self.playback.play_order(url, item).await;
                }
                HostEvent::Order(Order::Navigate { path, replace }) => {
                    self.emit(UiEvent::Navigate { path, replace });
                }
                HostEvent::Order(Order::Refresh) => self.emit(UiEvent::Refresh),
            }
        }
    }

    fn reload_providers(self: &Arc<Self>) {
        let disabled = self.settings().disabled_providers;
        write(&self.registry, providers::discover(&self.host, &disabled));
        self.sync_services();
        self.emit(UiEvent::ProvidersChanged);
    }

    pub fn providers(&self) -> Vec<ProviderInfo> {
        read(&self.registry)
            .values()
            .map(|provider| provider.info().clone())
            .collect()
    }

    fn provider(&self, id: &str) -> Option<Arc<dyn MediaProvider>> {
        read(&self.registry).get(id).cloned()
    }

    fn enabled_provider(&self, id: &str) -> Result<Arc<dyn MediaProvider>> {
        let provider = self
            .provider(id)
            .ok_or_else(|| VelaError::Unsupported("Este addon ya no está en VELA.".into()))?;
        if !provider.info().enabled {
            return Err(VelaError::Unsupported(format!(
                "{} está desactivado.",
                provider.info().name
            )));
        }
        Ok(provider)
    }

    /// Prepara los addons que se van a usar, para que la primera carpeta no
    /// pague su arranque.
    pub fn warm_up(&self) {
        for provider in self.providers() {
            if provider.enabled {
                self.host.warm_up(&provider.id);
            }
        }
    }

    pub fn open_addon_settings(&self, id: &str) -> Result<()> {
        let provider = self.enabled_provider(id)?;
        if !provider.info().capabilities.settings {
            return Err(VelaError::Unsupported(
                "Este addon no tiene ajustes.".into(),
            ));
        }
        let mut run = self.host.start(Request {
            action: Action::Settings,
            ..Request::plugin(id, "")
        })?;
        tokio::spawn(async move { while run.next().await.is_some() {} });
        Ok(())
    }

    /// Pone en marcha los servicios que faltan y para los que sobran.
    fn sync_services(self: &Arc<Self>) {
        let disabled = self.settings().disabled_providers;
        let wanted: HashSet<String> = installed::video_addons(self.host.home())
            .into_iter()
            .filter(|addon| addon.has_service && !disabled.contains(&addon.id))
            .map(|addon| addon.manifest.id)
            .filter(|id| !SKIPPED_SERVICES.contains(&id.as_str()))
            .collect();
        let mut services = lock(&self.services);
        services.retain(|id, service| {
            let keep = wanted.contains(id);
            if !keep {
                service.token.cancel();
            }
            keep
        });
        for id in wanted {
            services.entry(id).or_insert_with_key(|id| {
                let token = CancellationToken::new();
                let service = keep_service(self.host.clone(), id.clone(), token.clone());
                Service {
                    token,
                    task: tokio::spawn(service),
                }
            });
        }
    }

    /// Con un servicio en marcha no se pueden sustituir sus archivos.
    async fn stop_services(&self, wanted: impl Fn(&str) -> bool) {
        let stopped: Vec<Service> = lock(&self.services)
            .extract_if(|id, _| wanted(id))
            .map(|(_, service)| service)
            .collect();
        for service in &stopped {
            service.token.cancel();
        }
        for service in stopped {
            service.task.await.ok();
        }
    }

    // --- Copia desde Kodi ---

    pub async fn import_sources(&self) -> Result<Vec<import::Source>> {
        tokio::task::spawn_blocking(import::sources)
            .await
            .map_err(|error| VelaError::Io(error.to_string()))
    }

    /// `path` tiene que ser una de las carpetas de `import_sources`.
    pub async fn import_addons(self: &Arc<Self>, path: &Path) -> Result<Vec<String>> {
        let known = self
            .import_sources()
            .await?
            .into_iter()
            .any(|source| source.path == path);
        if !known {
            return Err(VelaError::InvalidInput(
                "Esa carpeta no es de una instalación de Kodi.".into(),
            ));
        }
        self.import_from(path).await
    }

    /// Inicio empieza con las listas de los addons; después manda el usuario.
    async fn pin_sections(&self) -> Result<()> {
        for provider in self.providers() {
            self.pin_sections_of(&provider).await?;
        }
        Ok(())
    }

    async fn pin_sections_of(&self, provider: &ProviderInfo) -> Result<()> {
        for section in &provider.sections {
            let pin = Pin {
                id: stable_id(&provider.id, &section.path),
                title: section.title.clone(),
                provider_id: provider.id.clone(),
                path: section.path.clone(),
                position: 0,
                hidden: false,
            };
            self.database.add_pin(pin).await?;
        }
        Ok(())
    }

    pub async fn import_from(self: &Arc<Self>, path: &Path) -> Result<Vec<String>> {
        let _only = self.changing.lock().await;
        self.stop_services(|_| true).await;
        self.host.cool_down_all();
        let (from, home) = (path.to_owned(), self.host.home().to_owned());
        let web = self.store.web.clone();
        let result = tokio::task::spawn_blocking(move || import::run(&from, &home, &web))
            .await
            .unwrap_or_else(|error| Err(VelaError::Io(error.to_string())));
        self.after_change().await?;
        result
    }

    /// Vuelve a mirar qué addons hay.
    async fn after_change(self: &Arc<Self>) -> Result<()> {
        self.reload_providers();
        self.emit(UiEvent::AddonsChanged);
        if self.database.pins().await?.is_empty() {
            self.pin_sections().await?;
        }
        self.warm_up();
        Ok(())
    }

    // --- Instalar, actualizar y quitar ---

    pub async fn addons(&self) -> Result<AddonsState> {
        self.store.state().await
    }

    pub async fn catalog(&self) -> Catalog {
        self.store.catalog().await
    }

    /// Pregunta si hay versiones nuevas. No instala nada.
    pub async fn check_updates(&self) {
        self.store.check().await;
        self.emit(UiEvent::AddonsChanged);
    }

    pub async fn locate_addon(&self, address: &str) -> Result<Offer> {
        self.store.locate(address).await
    }

    pub async fn open_addon_file(&self, file: PathBuf) -> Result<Offer> {
        self.store.open_file(file).await
    }

    pub async fn install_addon(self: &Arc<Self>, id: &str) -> Result<()> {
        let package = self.store.in_catalog(id).await?;
        self.install(package).await
    }

    /// Lo que encontró `locate_addon` u `open_addon_file`.
    pub async fn install_found(self: &Arc<Self>, id: &str) -> Result<()> {
        let package = self.store.found(id)?;
        self.install(package).await
    }

    pub async fn update_addon(self: &Arc<Self>, id: &str) -> Result<()> {
        let addon = self.store.managed(id)?;
        let package = self.store.latest(&addon).await?.ok_or_else(|| {
            VelaError::Unsupported(format!("No sé de dónde actualizar {}.", addon.name))
        })?;
        if !version::is_newer(&package.manifest.version, &addon.version) {
            self.store.set_update(id, None);
            self.emit(UiEvent::AddonsChanged);
            return Ok(());
        }
        self.install(package).await
    }

    /// Cambiar un addon a mitad de un vídeo lo cortaría.
    fn check_free(&self, id: &str, name: &str) -> Result<()> {
        let state = self.playback.state();
        let is_playing = state.status != PlaybackStatus::Idle;
        let is_involved = lock(&self.services).contains_key(id)
            || [&state.item, &state.context]
                .into_iter()
                .flatten()
                .any(|item| item.provider_id == id);
        if is_playing && is_involved {
            return Err(VelaError::InvalidInput(format!(
                "Cierra el vídeo antes de cambiar {name}: lo está usando."
            )));
        }
        Ok(())
    }

    async fn install(self: &Arc<Self>, package: Package) -> Result<()> {
        let _only = self.changing.lock().await;
        let (id, name) = (package.manifest.id.clone(), package.manifest.name.clone());
        let origin = package.origin.clone();
        self.check_free(&id, &name)?;
        let is_new = self.store.installed(&id).is_none();
        let notice = self.host.number();
        let tell = |text: &str, percent: u8| {
            self.emit(UiEvent::Progress {
                id: notice,
                title: format!(
                    "{} {name}",
                    if is_new { "Instalando" } else { "Actualizando" }
                ),
                text: text.to_owned(),
                percent,
                background: true,
            });
        };
        tell("", 0);
        let result = async {
            let plan = self.store.plan(package).await?;
            for (number, part) in plan.iter().enumerate() {
                let last = Mutex::new(0);
                let progress = |fraction: f32| {
                    #[allow(
                        clippy::cast_precision_loss,
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss
                    )]
                    let percent = ((number as f32 + fraction) / plan.len() as f32 * 100.0) as u8;
                    // Un aviso por cada punto, no por cada trozo recibido.
                    if std::mem::replace(&mut *lock(&last), percent) != percent {
                        tell(&part.manifest.name, percent);
                    }
                };
                self.store.prepare(part, &progress).await?;
            }
            self.check_free(&id, &name)?;
            let ids: Vec<String> = plan.into_iter().map(|part| part.manifest.id).collect();
            self.stop_services(|service| ids.iter().any(|id| id == service))
                .await;
            self.host.cool_down_all();
            let home = self.host.home().to_owned();
            let main = id.clone();
            tokio::task::spawn_blocking(move || {
                ids.iter()
                    .try_for_each(|part| install::swap(&home, part, *part == main))
            })
            .await
            .unwrap_or_else(|error| Err(VelaError::Io(error.to_string())))
        }
        .await;
        self.emit(UiEvent::ProgressClosed { id: notice });
        if result.is_ok() {
            self.store.set_update(&id, None);
            self.database.set_origin(&id, origin.as_deref()).await?;
        }
        // También si ha fallado: puede haber servicios que volver a arrancar.
        self.after_change().await?;
        if result.is_ok()
            && is_new
            && let Some(provider) = self.provider(&id)
        {
            self.pin_sections_of(provider.info()).await?;
        }
        result
    }

    /// Vuelve a la versión que había antes de la última actualización.
    pub async fn restore_addon(self: &Arc<Self>, id: &str) -> Result<()> {
        let addon = self.store.managed(id)?;
        let _only = self.changing.lock().await;
        self.change_files(&addon.id, &addon.name, |home, id| {
            install::restore(home, id)
        })
        .await?;
        if let Some(present) = self.store.installed(id) {
            let is_older = version::is_newer(&addon.version, &present.version);
            self.store
                .set_update(id, is_older.then(|| addon.version.clone()));
        }
        self.after_change().await
    }

    pub async fn remove_addon(self: &Arc<Self>, id: &str, data: bool) -> Result<()> {
        let addon = self.store.managed(id)?;
        let _only = self.changing.lock().await;
        self.change_files(&addon.id, &addon.name, move |home, id| {
            install::remove(home, id, data)
        })
        .await?;
        self.store.set_update(id, None);
        self.database.set_origin(id, None).await?;
        self.database.remove_pins_of(id).await?;
        let mut settings = self.settings();
        settings.disabled_providers.retain(|other| other != id);
        self.database.save_settings(&settings).await?;
        write(&self.settings, settings);
        self.after_change().await
    }

    async fn change_files(
        &self,
        id: &str,
        name: &str,
        change: impl FnOnce(&Path, &str) -> Result<()> + Send + 'static,
    ) -> Result<()> {
        self.check_free(id, name)?;
        self.stop_services(|service| service == id).await;
        self.host.cool_down_all();
        let (home, id) = (self.host.home().to_owned(), id.to_owned());
        tokio::task::spawn_blocking(move || change(&home, &id))
            .await
            .unwrap_or_else(|error| Err(VelaError::Io(error.to_string())))
    }

    // --- Ajustes ---

    pub fn settings(&self) -> Settings {
        read(&self.settings)
    }

    pub async fn update_settings(self: &Arc<Self>, settings: Settings) -> Result<Settings> {
        settings.validate()?;
        self.database.save_settings(&settings).await?;
        let previous = self.settings();
        write(&self.settings, settings.clone());
        self.playback
            .set_hardware_decoding(settings.playback.hardware_decoding);
        if previous.disabled_providers != settings.disabled_providers {
            self.reload_providers();
        }
        Ok(settings)
    }

    // --- Contenido ---

    pub async fn browse(
        &self,
        provider_id: &str,
        path: &str,
        refresh: bool,
        request: Option<String>,
    ) -> Result<DirectoryPage> {
        let provider = self.enabled_provider(provider_id)?;
        if !provider.owns(path) {
            return Err(VelaError::InvalidInput(
                "La carpeta no pertenece a este addon.".into(),
            ));
        }
        let minutes = self.settings().performance.directory_ttl_minutes;
        let cancel = CancellationToken::new();
        if let Some(request) = &request {
            lock(&self.requests).insert(request.clone(), cancel.clone());
        }
        let page = self
            .directories
            .browse(
                provider,
                path,
                refresh,
                Duration::from_secs(u64::from(minutes) * 60),
                cancel,
            )
            .await;
        if let Some(request) = &request {
            lock(&self.requests).remove(request);
        }
        page
    }

    pub fn cancel_request(&self, request: &str) {
        if let Some(token) = lock(&self.requests).remove(request) {
            token.cancel();
        }
    }

    /// `None` busca en lo ya visto, sin preguntar a ningún addon.
    pub async fn search(&self, provider_id: Option<&str>, query: &str) -> Result<Vec<MediaItem>> {
        let query = query.trim();
        if query.chars().count() < 2 {
            return Ok(Vec::new());
        }
        let Some(id) = provider_id else {
            return self.database.search_cached(query, SEARCH_LIMIT).await;
        };
        self.enabled_provider(id)?.search(query).await
    }

    // --- Mantenimiento ---

    pub async fn trim_images(&self) -> Result<u64> {
        let megabytes = self.settings().performance.image_cache_mb;
        self.trim_images_to(u64::from(megabytes) * 1024 * 1024)
            .await
    }

    async fn trim_images_to(&self, limit: u64) -> Result<u64> {
        let images = self.images.clone();
        tokio::task::spawn_blocking(move || images.trim(limit))
            .await
            .map_err(|error| VelaError::Io(error.to_string()))
    }

    pub async fn clear_cache(&self) -> Result<()> {
        self.directories.clear();
        self.database.clear_directories().await?;
        self.trim_images_to(0).await.map(drop)
    }

    pub async fn diagnostics(&self) -> Result<Diagnostics> {
        let images = self.images.clone();
        let image_cache_bytes = tokio::task::spawn_blocking(move || images.size())
            .await
            .map_err(|error| VelaError::Io(error.to_string()))?;
        Ok(Diagnostics {
            vela_version: env!("CARGO_PKG_VERSION"),
            addons_folder: self.host.home().to_owned(),
            timings: self.host.timings(),
            image_cache_bytes,
        })
    }
}

/// Mantiene vivo el servicio de un addon (en Torrest, el que descarga). Si se
/// cae una y otra vez, espera cada vez más antes de volver a intentarlo.
async fn keep_service(host: AddonHost, id: String, token: CancellationToken) {
    const STABLE: Duration = Duration::from_secs(60);
    const LONGEST: Duration = Duration::from_secs(300);
    let mut pause = Duration::from_secs(2);
    loop {
        let started = Instant::now();
        match host.start(Request {
            action: Action::Service,
            quiet: true,
            ..Request::plugin(&id, "")
        }) {
            Ok(mut run) => loop {
                tokio::select! {
                    message = run.next() => if message.is_none() { break },
                    () = token.cancelled() => {
                        run.stopper().stop();
                        while run.next().await.is_some() {}
                        return;
                    }
                }
            },
            Err(error) => tracing::warn!(%error, addon = id, "el servicio no arranca"),
        }
        if started.elapsed() > STABLE {
            pause = Duration::from_secs(2);
        }
        tracing::warn!(addon = id, "el servicio se ha parado; se reinicia");
        tokio::select! {
            () = tokio::time::sleep(pause) => {}
            () = token.cancelled() => return,
        }
        pause = (pause * 2).min(LONGEST);
    }
}
