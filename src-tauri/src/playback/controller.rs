//! Estado de la reproducción: de la ficha al vídeo, y del vídeo al historial.

use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;
use tokio::sync::broadcast;

use super::{Command, End, EngineEvent, PlaybackEngine, Source};
use crate::addons::host::{Order, RunMessage, Stopper, addon_of};
use crate::addons::protocol::PlayerInfo;
use crate::addons::{AddonHost, Request, Run};
use crate::database::{Database, now_millis};
use crate::errors::{Result, VelaError};
use crate::models::{HistoryEntry, MediaItem, PlayMode, PlaybackState, PlaybackStatus};
use crate::providers::normalize::{clean_text, non_empty};
use crate::providers::raw::RawItem;
use crate::services::core::UiEvent;

const TICK: Duration = Duration::from_secs(1);
const SAVE_EVERY: Duration = Duration::from_secs(10);
/// Por debajo de esto no se guarda nada en "Continuar viendo".
const MIN_PROGRESS: f64 = 30.0;
/// A partir de esta fracción se da por visto.
const WATCHED_AT: f64 = 0.92;
/// Un addon puede remitir a otro (Alfa a Torrest), pero no sin fin.
const MAX_HOPS: usize = 5;
/// Cuánto se espera el vídeo de un addon que ya ha acabado pero ha dejado
/// hilos trabajando: Alfa busca así, hasta un minuto, los datos de un magnet.
const LATE_ORDER: Duration = Duration::from_secs(75);

#[derive(Default)]
struct Session {
    state: PlaybackState,
    /// Dirección tal como la dio el addon: con ella reconoce su vídeo.
    url: String,
    load: Option<u64>,
    /// Addon que está buscando el vídeo.
    resolving: Option<Stopper>,
    last_save: Option<Instant>,
}

pub struct PlaybackController {
    engine: Arc<dyn PlaybackEngine>,
    host: AddonHost,
    database: Database,
    events: broadcast::Sender<UiEvent>,
    session: Mutex<Session>,
    hardware_decoding: AtomicBool,
    /// Cambia con cada reproducción; invalida las tareas de la anterior.
    generation: AtomicU64,
}

enum Found {
    Video {
        url: String,
        source: Source,
    },
    /// El addon ha hecho otra cosa o el usuario ha cancelado.
    Nothing,
    /// El addon ha terminado sin dar un vídeo.
    Missing {
        /// Ya ha dicho algo al usuario por su cuenta.
        explained: bool,
    },
}

impl PlaybackController {
    pub fn spawn(
        engine: Arc<dyn PlaybackEngine>,
        host: AddonHost,
        database: Database,
        events: broadcast::Sender<UiEvent>,
        hardware_decoding: bool,
    ) -> Arc<Self> {
        let volume = engine.snapshot().volume;
        let session = Session {
            state: PlaybackState {
                volume,
                ..PlaybackState::default()
            },
            ..Session::default()
        };
        let controller = Arc::new(Self {
            engine,
            host,
            database,
            events,
            session: Mutex::new(session),
            hardware_decoding: AtomicBool::new(hardware_decoding),
            generation: AtomicU64::new(0),
        });
        tokio::spawn(controller.clone().listen());
        controller
    }

    pub fn set_hardware_decoding(&self, enabled: bool) {
        self.hardware_decoding.store(enabled, Ordering::Release);
    }

    fn lock(&self) -> MutexGuard<'_, Session> {
        self.session.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn state(&self) -> PlaybackState {
        self.lock().state.clone()
    }

    fn publish(&self) {
        self.emit(UiEvent::Playback {
            state: Box::new(self.state()),
        });
    }

    fn emit(&self, event: UiEvent) {
        self.events.send(event).ok();
    }

    // --- Empezar ---

    pub async fn play(
        self: &Arc<Self>,
        item: MediaItem,
        context: Option<MediaItem>,
        start_at: Option<f64>,
    ) -> Result<()> {
        if item.play_mode == PlayMode::None {
            return Err(VelaError::InvalidInput(
                "Este elemento es una carpeta.".into(),
            ));
        }
        // Lo demás puede ser un vídeo (las fuentes de Alfa) o una acción, como
        // añadir un torrent: si acaba con un aviso del addon, no es un fallo.
        let is_video = item.play_mode == PlayMode::Open;
        let path = item.path.clone();
        let title = context.as_ref().unwrap_or(&item).title.clone();
        let generation = self.prepare(Some(item), context, Some(title)).await;
        let start = start_at.filter(|position| position.is_finite() && *position > 0.0);
        let controller = self.clone();
        tokio::spawn(async move {
            let found = controller.find_video(generation, path, None).await;
            let found = match found {
                Ok(Found::Missing { explained: true }) if !is_video => Ok(Found::Nothing),
                found => found,
            };
            controller.open(generation, found, start).await;
        });
        Ok(())
    }

    /// Un addon pone en marcha un vídeo por su cuenta.
    pub async fn play_order(self: &Arc<Self>, url: String, item: Option<Box<RawItem>>) {
        let title = item
            .as_ref()
            .and_then(|item| non_empty(clean_text(&item.label)));
        let generation = self.prepare(None, None, title).await;
        let controller = self.clone();
        tokio::spawn(async move {
            let found = controller.find_video(generation, url, item).await;
            controller.open(generation, found, None).await;
        });
    }

    async fn prepare(
        &self,
        item: Option<MediaItem>,
        context: Option<MediaItem>,
        title: Option<String>,
    ) -> u64 {
        self.end_current("stopped").await;
        let generation = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
        {
            let mut session = self.lock();
            session.state = PlaybackState {
                status: PlaybackStatus::Preparing,
                title,
                item,
                context,
                volume: session.state.volume,
                muted: session.state.muted,
                ..PlaybackState::default()
            };
            session.last_save = None;
        }
        self.publish();
        generation
    }

    /// Deja atrás lo que hubiera en marcha, guardando por dónde iba.
    async fn end_current(&self, event: &str) {
        self.save_progress().await;
        let (resolving, active) = {
            let mut session = self.lock();
            let active = matches!(
                session.state.status,
                PlaybackStatus::Playing | PlaybackStatus::Paused
            );
            session.load = None;
            session.url.clear();
            (session.resolving.take(), active)
        };
        if let Some(stopper) = resolving {
            stopper.stop();
        }
        self.engine.command(Command::Stop).ok();
        if active {
            self.host.tell_player(Some(event), PlayerInfo::default());
        }
    }

    async fn open(self: Arc<Self>, generation: u64, found: Result<Found>, start: Option<f64>) {
        if !self.is_preparing(generation) {
            return;
        }
        self.lock().resolving = None;
        match found {
            Ok(Found::Nothing) => self.reset(None),
            Ok(Found::Missing { .. }) => self.reset(Some(
                VelaError::Addon(
                    "El addon no ha dado ningún vídeo. Prueba con otra fuente.".into(),
                )
                .to_string(),
            )),
            Err(error) => self.reset(Some(error.to_string())),
            Ok(Found::Video { url, mut source }) => {
                source.start = start;
                let hardware = self.hardware_decoding.load(Ordering::Acquire);
                let (engine, loading) = (self.engine.clone(), source);
                // La primera vez carga la biblioteca de mpv, que tarda.
                let load = tokio::task::spawn_blocking(move || engine.load(&loading, hardware))
                    .await
                    .unwrap_or_else(|error| Err(VelaError::Playback(error.to_string())));
                if !self.is_preparing(generation) {
                    self.engine.command(Command::Stop).ok();
                    return;
                }
                match load {
                    Ok(load) => {
                        let mut session = self.lock();
                        session.load = Some(load);
                        session.url = url;
                    }
                    Err(error) => self.reset(Some(error.to_string())),
                }
            }
        }
    }

    /// Ejecuta el addon, y los que este llame, hasta dar con el vídeo.
    async fn find_video(
        self: &Arc<Self>,
        generation: u64,
        mut url: String,
        mut item: Option<Box<RawItem>>,
    ) -> Result<Found> {
        for _ in 0..MAX_HOPS {
            if !url.starts_with("plugin://") {
                let source = Source::new(&url, item.as_deref())?;
                return Ok(Found::Video { url, source });
            }
            let addon = addon_of(&url).unwrap_or_default();
            if !self.host.home().join("addons").join(addon).is_dir() || addon.is_empty() {
                return Err(VelaError::Addon(format!(
                    "Este vídeo necesita el addon {addon}, que no está en VELA."
                )));
            }
            let mut run = self.host.start(Request {
                private_orders: true,
                ..Request::plugin(addon, &url)
            })?;
            self.lock().resolving = Some(run.stopper());
            let next = self.wait_for_video(generation, &mut run).await;
            // Puede seguir vivo: Torrest vigila la reproducción hasta el final.
            let (dismissed, explained) = (run.dismissed(), run.spoke());
            tokio::spawn(self.clone().attend(run));
            match next? {
                Some((found, details)) => {
                    url = found;
                    // Si el segundo addon no da detalles, valen los del primero.
                    item = details.or(item);
                }
                None if dismissed || !self.is_preparing(generation) => return Ok(Found::Nothing),
                None => return Ok(Found::Missing { explained }),
            }
        }
        Err(VelaError::Addon(
            "Los addons se remiten unos a otros sin llegar a un vídeo.".into(),
        ))
    }

    async fn wait_for_video(
        &self,
        generation: u64,
        run: &mut Run,
    ) -> Result<Option<(String, Option<Box<RawItem>>)>> {
        let mut limit = None;
        loop {
            let next = match limit {
                Some(limit) => tokio::time::timeout_at(limit, run.next()).await,
                None => Ok(run.next().await),
            };
            let Ok(Some(message)) = next else {
                return Ok(None);
            };
            if !self.is_preparing(generation) {
                return Ok(None);
            }
            match message {
                RunMessage::Resolved {
                    ok: true,
                    url,
                    item,
                }
                | RunMessage::Order(Order::Play { url, item }) => return Ok(Some((url, item))),
                // Alfa responde que no y después llama a otro addon.
                RunMessage::Resolved { ok: false, .. } => {}
                RunMessage::Order(order) => {
                    let leaves = matches!(order, Order::Navigate { .. });
                    self.pass_order(order);
                    if leaves {
                        self.reset(None);
                        return Ok(None);
                    }
                }
                RunMessage::Items { items, .. } => {
                    if !items.is_empty() {
                        return Err(VelaError::Addon(
                            "El addon ha abierto una lista en vez de un vídeo.".into(),
                        ));
                    }
                }
                RunMessage::Done { problem } => {
                    if problem.is_some() {
                        return Err(VelaError::Addon(
                            "El addon ha fallado al buscar el vídeo. Prueba con otra fuente."
                                .into(),
                        ));
                    }
                    if run.dismissed() {
                        return Ok(None);
                    }
                    limit = Some(tokio::time::Instant::now() + LATE_ORDER);
                }
            }
        }
    }

    fn pass_order(&self, order: Order) {
        match order {
            Order::Navigate { path, replace } => self.emit(UiEvent::Navigate { path, replace }),
            Order::Refresh => self.emit(UiEvent::Refresh),
            Order::Play { .. } => {}
        }
    }

    /// Escucha a un addon que sigue en marcha tras entregar su vídeo.
    ///
    /// En una caja porque el vídeo siguiente vuelve a pasar por aquí.
    fn attend(self: Arc<Self>, mut run: Run) -> Pin<Box<dyn Future<Output = ()> + Send>> {
        Box::pin(async move {
            while let Some(message) = run.next().await {
                match message {
                    RunMessage::Order(Order::Play { url, item }) => {
                        self.play_order(url, item).await;
                    }
                    RunMessage::Order(order) => self.pass_order(order),
                    _ => {}
                }
            }
        })
    }

    fn is_preparing(&self, generation: u64) -> bool {
        self.generation.load(Ordering::Acquire) == generation
            && self.lock().state.status == PlaybackStatus::Preparing
    }

    fn reset(&self, error: Option<String>) {
        {
            let mut session = self.lock();
            session.state = PlaybackState {
                volume: session.state.volume,
                muted: session.state.muted,
                error,
                ..PlaybackState::default()
            };
            session.load = None;
            session.url.clear();
        }
        self.publish();
    }

    /// Deja de buscar o de abrir el vídeo.
    pub async fn cancel(&self) -> Result<()> {
        if self.lock().state.status == PlaybackStatus::Preparing {
            self.generation.fetch_add(1, Ordering::AcqRel);
            self.end_current("stopped").await;
            self.reset(None);
        }
        Ok(())
    }

    // --- Mandos ---

    pub async fn command(&self, command: Command) -> Result<()> {
        if command == Command::Stop && self.lock().state.status == PlaybackStatus::Preparing {
            return self.cancel().await;
        }
        self.engine.command(command)
    }

    /// Órdenes que da un addon al reproductor.
    pub fn addon_command(&self, command: &str, value: &Value) {
        let result = match command {
            "stop" => self.engine.command(Command::Stop),
            "pause" => self.engine.command(Command::TogglePause),
            "seek" => match value.as_f64() {
                Some(seconds) => self.engine.command(Command::SeekTo(seconds)),
                None => Ok(()),
            },
            "subtitles" => Source::new(value.as_str().unwrap_or_default(), None)
                .and_then(|source| self.engine.add_subtitles(&source.url)),
            _ => Ok(()),
        };
        if let Err(error) = result {
            tracing::warn!(%error, command, "orden de un addon al reproductor");
        }
    }

    // --- Seguimiento ---

    async fn listen(self: Arc<Self>) {
        let mut events = self.engine.events();
        let mut tick = tokio::time::interval(TICK);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                event = events.recv() => match event {
                    Ok(EngineEvent::Started(load)) => self.on_started(load),
                    Ok(EngineEvent::Changed) => self.refresh(),
                    Ok(EngineEvent::Finished { load, end }) => self.on_finished(load, end).await,
                    Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(broadcast::error::RecvError::Closed) => return,
                },
                _ = tick.tick(), if self.lock().state.status == PlaybackStatus::Playing => {
                    self.refresh();
                    self.host.tell_player(None, self.player_info());
                    let due = self
                        .lock()
                        .last_save
                        .is_none_or(|saved| saved.elapsed() >= SAVE_EVERY);
                    if due {
                        self.save_progress().await;
                    }
                }
            }
        }
    }

    fn player_info(&self) -> PlayerInfo {
        let session = self.lock();
        PlayerInfo {
            active: matches!(
                session.state.status,
                PlaybackStatus::Playing | PlaybackStatus::Paused
            ),
            paused: session.state.status == PlaybackStatus::Paused,
            url: session.url.clone(),
            time: session.state.position,
            total: session.state.duration,
        }
    }

    fn on_started(&self, load: u64) {
        {
            let mut session = self.lock();
            if session.load != Some(load) {
                return;
            }
            session.state.status = PlaybackStatus::Playing;
        }
        self.refresh();
        self.host.tell_player(Some("started"), self.player_info());
        self.emit(UiEvent::PlaybackStarted);
    }

    async fn on_finished(&self, load: u64, end: End) {
        {
            let mut session = self.lock();
            if session.load != Some(load) {
                return;
            }
            if end == End::Complete && session.state.duration > 0.0 {
                session.state.position = session.state.duration;
            }
        }
        self.save_progress().await;
        let (event, error) = match end {
            End::Complete => ("ended", None),
            End::Stopped => ("stopped", None),
            End::Failed(message) => ("error", Some(message)),
        };
        self.reset(error);
        self.host.tell_player(Some(event), PlayerInfo::default());
        self.emit(UiEvent::PlaybackFinished);
    }

    fn refresh(&self) {
        let snapshot = self.engine.snapshot();
        let changed = {
            let mut session = self.lock();
            let state = &mut session.state;
            state.volume = snapshot.volume;
            state.muted = snapshot.muted;
            let before = state.status;
            if !matches!(before, PlaybackStatus::Playing | PlaybackStatus::Paused) {
                None
            } else {
                state.status = if snapshot.paused {
                    PlaybackStatus::Paused
                } else {
                    PlaybackStatus::Playing
                };
                state.position = snapshot.position;
                state.duration = snapshot.duration;
                state.can_seek = snapshot.can_seek;
                state.buffering = snapshot.buffering;
                state.audio_tracks = snapshot.audio_tracks;
                state.audio_track = snapshot.audio_track;
                state.subtitles = snapshot.subtitles;
                state.subtitle = snapshot.subtitle;
                (state.status != before).then_some(snapshot.paused)
            }
        };
        self.publish();
        if let Some(paused) = changed {
            let event = if paused { "paused" } else { "resumed" };
            self.host.tell_player(Some(event), self.player_info());
        }
    }

    pub async fn save_progress(&self) {
        let entry = {
            let mut session = self.lock();
            let state = &session.state;
            let active = matches!(
                state.status,
                PlaybackStatus::Playing | PlaybackStatus::Paused
            );
            let Some(item) = state.item.clone().filter(|_| active) else {
                return;
            };
            if state.position < MIN_PROGRESS || state.duration <= 0.0 {
                return;
            }
            let entry = HistoryEntry {
                item,
                context: state.context.clone(),
                position: state.position,
                total: state.duration,
                watched: state.position / state.duration >= WATCHED_AT,
                updated_at: now_millis(),
            };
            session.last_save = Some(Instant::now());
            entry
        };
        match self.database.save_progress(entry).await {
            Ok(()) => self.emit(UiEvent::HistoryChanged),
            Err(error) => tracing::warn!(%error, "no se ha guardado el progreso"),
        }
    }
}
