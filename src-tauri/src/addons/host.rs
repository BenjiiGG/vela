//! Ejecución de addons: un proceso por petición, como hace Kodi.
//!
//! Cargar los módulos de un addon grande cuesta más que la petición en sí, así
//! que tras cada una se deja otro proceso precargado para la siguiente.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{Map, Value};
use tokio::sync::{broadcast, mpsc};

use super::process::{Input, Process};
use super::protocol::{Action, Incoming, Outgoing, PlayerInfo, Problem};
use crate::errors::Result;
use crate::providers::normalize::clean_text;
use crate::providers::raw::RawItem;

/// Procesos precargados a la vez. Cada uno ocupa unas decenas de MB.
const MAX_WARM: usize = 2;
/// Margen para que un addon se despida antes de terminar su proceso.
const GRACE: Duration = Duration::from_secs(4);
const MAX_TIMINGS: usize = 40;

#[derive(Debug, Clone)]
pub struct Runtime {
    pub python: PathBuf,
    pub script: PathBuf,
    /// Carpeta con `addons` y `userdata`.
    pub home: PathBuf,
}

/// Pregunta de un addon que espera respuesta.
#[derive(Debug, Clone, Serialize)]
pub struct Dialog {
    pub id: u64,
    pub addon: String,
    pub kind: String,
    #[serde(flatten)]
    pub details: Map<String, Value>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Timing {
    pub addon: String,
    pub millis: u64,
    pub warm: bool,
    pub ok: bool,
}

#[derive(Debug, Clone)]
pub enum HostEvent {
    Ask(Dialog),
    /// La pregunta ya no hace falta: respondida o su addon ha terminado.
    AskClosed(u64),
    Progress {
        id: u64,
        title: String,
        text: String,
        percent: u8,
        background: bool,
    },
    ProgressClosed(u64),
    Toast {
        title: String,
        text: String,
        error: bool,
    },
    Order(Order),
    /// Un addon da órdenes al reproductor.
    Player {
        command: String,
        value: Value,
    },
    /// El addon ha abierto una ventana propia que VELA no sabe mostrar.
    Unsupported {
        addon: String,
    },
}

/// Algo que el addon pide que ocurra fuera de él.
#[derive(Debug, Clone)]
pub enum Order {
    Play {
        url: String,
        item: Option<Box<RawItem>>,
    },
    Navigate {
        path: String,
        replace: bool,
    },
    Refresh,
}

#[derive(Debug)]
pub enum RunMessage {
    Items {
        ok: bool,
        items: Vec<RawItem>,
    },
    Resolved {
        ok: bool,
        url: String,
        item: Option<Box<RawItem>>,
    },
    Order(Order),
    Done {
        problem: Option<Problem>,
    },
}

pub struct Request {
    pub addon: String,
    pub url: String,
    pub action: Action,
    /// Respuestas ya sabidas para los cuadros de texto (una búsqueda).
    pub answers: VecDeque<String>,
    /// Las órdenes llegan solo a quien hace la petición, no a toda la aplicación.
    pub private_orders: bool,
    /// El usuario no lo ha pedido: no se le enseña ni se le pregunta nada.
    pub quiet: bool,
}

impl Request {
    pub fn plugin(addon: &str, url: &str) -> Self {
        Self {
            addon: addon.to_owned(),
            url: url.to_owned(),
            action: Action::Plugin,
            answers: VecDeque::new(),
            private_orders: false,
            quiet: false,
        }
    }
}

#[derive(Default)]
struct Flags {
    /// Ha preguntado algo: repetir la petición volvería a preguntarlo.
    asked: AtomicBool,
    /// El usuario ha cerrado una pregunta sin responder.
    dismissed: AtomicBool,
    /// Ha enseñado algo al usuario: una pregunta, un mensaje o un aviso.
    spoke: AtomicBool,
}

/// Permite parar una petición sin tener su `Run`.
#[derive(Clone)]
pub struct Stopper {
    input: Input,
    kill: Arc<tokio::sync::Notify>,
}

impl Stopper {
    /// Pide al addon que lo deje y, si no hace caso, lo termina.
    pub fn stop(&self) {
        self.input.send(&Outgoing::Abort);
        let kill = self.kill.clone();
        tokio::spawn(async move {
            tokio::time::sleep(GRACE).await;
            kill.notify_one();
        });
    }

    pub fn kill(&self) {
        self.kill.notify_one();
    }
}

pub struct Run {
    messages: mpsc::UnboundedReceiver<RunMessage>,
    stopper: Stopper,
    flags: Arc<Flags>,
}

impl Run {
    /// `None` cuando el proceso ha terminado.
    pub async fn next(&mut self) -> Option<RunMessage> {
        self.messages.recv().await
    }

    pub fn stopper(&self) -> Stopper {
        self.stopper.clone()
    }

    pub fn asked(&self) -> bool {
        self.flags.asked.load(Ordering::Acquire)
    }

    pub fn dismissed(&self) -> bool {
        self.flags.dismissed.load(Ordering::Acquire)
    }

    pub fn spoke(&self) -> bool {
        self.flags.spoke.load(Ordering::Acquire)
    }
}

struct Pending {
    dialog: Dialog,
    /// Número que le dio el addon.
    number: u64,
    input: Input,
    flags: Arc<Flags>,
}

struct Inner {
    runtime: Runtime,
    warm: Mutex<VecDeque<(String, Process)>>,
    running: Mutex<HashMap<u64, Input>>,
    pending: Mutex<BTreeMap<u64, Pending>>,
    progress: Mutex<HashMap<u64, (u64, Input)>>,
    properties: Mutex<HashMap<(i64, String), String>>,
    player: Mutex<PlayerInfo>,
    timings: Mutex<VecDeque<Timing>>,
    events: broadcast::Sender<HostEvent>,
    next: AtomicU64,
}

#[derive(Clone)]
pub struct AddonHost(Arc<Inner>);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Textos que el addon escribe para el usuario, ya sin marcas de Kodi. Los
/// identificadores y valores se devuelven tal cual llegaron.
fn clean_details(value: &mut Value) {
    const TEXTS: [&str; 10] = [
        "title", "text", "label", "detail", "section", "yes", "no", "custom", "extra", "options",
    ];
    match value {
        Value::Object(map) => {
            for (key, value) in map.iter_mut() {
                match value {
                    Value::String(text) if TEXTS.contains(&key.as_str()) => {
                        *text = clean_text(text)
                    }
                    Value::Array(items) if key == "options" => {
                        for item in items {
                            match item {
                                Value::String(text) => *text = clean_text(text),
                                other => clean_details(other),
                            }
                        }
                    }
                    Value::Array(items) if key == "fields" => {
                        items.iter_mut().for_each(clean_details);
                    }
                    _ => {}
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(clean_details),
        _ => {}
    }
}

impl AddonHost {
    pub fn new(runtime: Runtime) -> Self {
        Self(Arc::new(Inner {
            runtime,
            warm: Mutex::default(),
            running: Mutex::default(),
            pending: Mutex::default(),
            progress: Mutex::default(),
            properties: Mutex::default(),
            player: Mutex::default(),
            timings: Mutex::default(),
            events: broadcast::Sender::new(512),
            next: AtomicU64::new(1),
        }))
    }

    pub fn home(&self) -> &std::path::Path {
        &self.0.runtime.home
    }

    pub fn events(&self) -> broadcast::Receiver<HostEvent> {
        self.0.events.subscribe()
    }

    fn emit(&self, event: HostEvent) {
        self.0.events.send(event).ok();
    }

    /// Número nuevo para una pregunta o un aviso de progreso.
    pub fn number(&self) -> u64 {
        self.0.next.fetch_add(1, Ordering::Relaxed)
    }

    pub fn timings(&self) -> Vec<Timing> {
        lock(&self.0.timings).iter().rev().cloned().collect()
    }

    fn spawn(&self) -> Result<Process> {
        let runtime = &self.0.runtime;
        let process = Process::spawn(&runtime.python, &runtime.script, &runtime.home)?;
        for ((window, key), value) in lock(&self.0.properties).iter() {
            process.input.send(&Outgoing::Prop {
                window: *window,
                key,
                value,
            });
        }
        process.input.send(&Outgoing::Player {
            event: None,
            state: &lock(&self.0.player),
        });
        Ok(process)
    }

    /// Deja un proceso listo para la próxima petición a ese addon.
    pub fn warm_up(&self, addon: &str) {
        let mut warm = lock(&self.0.warm);
        if warm.iter().any(|(name, _)| name == addon) {
            return;
        }
        match self.spawn() {
            Ok(process) => {
                process.input.send(&Outgoing::Warm { addon });
                warm.push_back((addon.to_owned(), process));
                if warm.len() > MAX_WARM {
                    warm.pop_front();
                }
            }
            Err(error) => tracing::warn!(%error, "no se ha podido precargar el addon"),
        }
    }

    /// Los ajustes se leen al cargar los módulos: hay que empezar de nuevo.
    pub fn cool_down(&self, addon: &str) {
        lock(&self.0.warm).retain(|(name, _)| name != addon);
    }

    /// Cualquiera puede tener cargado un módulo que va a cambiar.
    pub fn cool_down_all(&self) {
        lock(&self.0.warm).clear();
    }

    fn take(&self, addon: &str) -> Result<(Process, bool)> {
        let ready = {
            let mut warm = lock(&self.0.warm);
            let position = warm.iter().position(|(name, _)| name == addon);
            position.and_then(|position| warm.remove(position))
        };
        match ready {
            Some((_, process)) => Ok((process, true)),
            None => Ok((self.spawn()?, false)),
        }
    }

    pub fn start(&self, request: Request) -> Result<Run> {
        let (process, warm) = self.take(&request.addon)?;
        let id = self.number();
        process.input.send(&Outgoing::Run {
            addon: &request.addon,
            url: &request.url,
            action: request.action,
        });
        lock(&self.0.running).insert(id, process.input.clone());
        let (sender, messages) = mpsc::unbounded_channel();
        let stopper = Stopper {
            input: process.input.clone(),
            kill: Arc::default(),
        };
        let flags = Arc::<Flags>::default();
        let run = Run {
            messages,
            stopper: stopper.clone(),
            flags: flags.clone(),
        };
        let supervisor = Supervisor {
            host: self.clone(),
            id,
            request,
            process,
            sender,
            stopper,
            flags,
            started: Instant::now(),
            warm,
            progress: HashMap::new(),
            replaced: false,
        };
        tokio::spawn(supervisor.follow());
        Ok(run)
    }

    // --- Preguntas ---

    pub fn dialogs(&self) -> Vec<Dialog> {
        lock(&self.0.pending)
            .values()
            .map(|pending| pending.dialog.clone())
            .collect()
    }

    /// `Null` equivale a cerrar la pregunta sin responder.
    pub fn answer(&self, id: u64, value: &Value) {
        let Some(pending) = lock(&self.0.pending).remove(&id) else {
            return;
        };
        if value.is_null() || value.get("action").is_some_and(|action| action == "cancel") {
            pending.flags.dismissed.store(true, Ordering::Release);
        }
        pending.input.send(&Outgoing::Answer {
            id: pending.number,
            value,
        });
        self.emit(HostEvent::AskClosed(id));
    }

    pub fn cancel_progress(&self, id: u64) {
        if let Some((number, input)) = lock(&self.0.progress).get(&id) {
            input.send(&Outgoing::Cancel { id: *number });
        }
    }

    // --- Lo que comparten todos los addons ---

    fn broadcast(&self, except: u64, message: &Outgoing<'_>) {
        for (id, input) in lock(&self.0.running).iter() {
            if *id != except {
                input.send(message);
            }
        }
        for (_, process) in lock(&self.0.warm).iter() {
            process.input.send(message);
        }
    }

    pub fn tell_player(&self, event: Option<&str>, state: PlayerInfo) {
        self.broadcast(
            0,
            &Outgoing::Player {
                event,
                state: &state,
            },
        );
        *lock(&self.0.player) = state;
    }

    fn settings_changed(&self, from: u64, addon: &str) {
        self.broadcast(from, &Outgoing::Settings { addon });
        self.cool_down(addon);
    }

    /// Cierra con orden los procesos en marcha.
    pub async fn shutdown(&self) {
        lock(&self.0.warm).clear();
        for input in lock(&self.0.running).values() {
            input.send(&Outgoing::Abort);
        }
        let started = Instant::now();
        while started.elapsed() < GRACE && !lock(&self.0.running).is_empty() {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    }
}

/// Atiende a un proceso desde que recibe la petición hasta que termina.
struct Supervisor {
    host: AddonHost,
    id: u64,
    request: Request,
    process: Process,
    sender: mpsc::UnboundedSender<RunMessage>,
    stopper: Stopper,
    flags: Arc<Flags>,
    started: Instant,
    warm: bool,
    /// Número del addon → número para la interfaz.
    progress: HashMap<u64, u64>,
    replaced: bool,
}

impl Supervisor {
    async fn follow(mut self) {
        loop {
            tokio::select! {
                message = self.process.output.recv() => match message {
                    None | Some(Incoming::Bye) => break,
                    Some(message) => self.on_message(message),
                },
                () = self.stopper.kill.notified() => break,
            }
        }
        self.close();
    }

    fn close(mut self) {
        lock(&self.host.0.running).remove(&self.id);
        let orphans: Vec<u64> = {
            let mut pending = lock(&self.host.0.pending);
            let mine: Vec<u64> = pending
                .iter()
                .filter(|(_, pending)| Arc::ptr_eq(&pending.flags, &self.flags))
                .map(|(id, _)| *id)
                .collect();
            for id in &mine {
                pending.remove(id);
            }
            mine
        };
        for id in orphans {
            self.host.emit(HostEvent::AskClosed(id));
        }
        for (_, id) in std::mem::take(&mut self.progress) {
            lock(&self.host.0.progress).remove(&id);
            self.host.emit(HostEvent::ProgressClosed(id));
        }
        self.replace();
    }

    /// Prepara el siguiente proceso cuando este ya ha entregado lo suyo.
    fn replace(&mut self) {
        if !self.replaced && self.request.action == Action::Plugin {
            self.replaced = true;
            self.host.warm_up(&self.request.addon);
        }
    }

    fn measure(&self, ok: bool) {
        let mut timings = lock(&self.host.0.timings);
        timings.push_back(Timing {
            addon: self.request.addon.clone(),
            millis: u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX),
            warm: self.warm,
            ok,
        });
        if timings.len() > MAX_TIMINGS {
            timings.pop_front();
        }
    }

    fn order(&self, order: Order) {
        if self.request.private_orders {
            self.sender.send(RunMessage::Order(order)).ok();
        } else {
            self.host.emit(HostEvent::Order(order));
        }
    }

    fn on_message(&mut self, message: Incoming) {
        match message {
            Incoming::Hello { .. } | Incoming::Ready | Incoming::Bye => {}
            Incoming::Items { ok, items } => {
                // Con preguntas de por medio se mediría al usuario.
                if !self.flags.asked.load(Ordering::Acquire) {
                    self.measure(ok);
                }
                self.sender.send(RunMessage::Items { ok, items }).ok();
                self.replace();
            }
            Incoming::Resolved { ok, url, item } => {
                self.sender
                    .send(RunMessage::Resolved { ok, url, item })
                    .ok();
            }
            Incoming::Play { url, item } => self.order(Order::Play { url, item }),
            Incoming::Builtin { name, args } => self.on_builtin(&name, args),
            Incoming::Player { command, value } => {
                self.host.emit(HostEvent::Player { command, value });
            }
            Incoming::Ask { id, kind, details } => self.on_ask(id, kind, details),
            Incoming::Progress { .. } | Incoming::Toast { .. } if self.request.quiet => {}
            Incoming::Progress {
                id,
                title,
                text,
                percent,
                background,
            } => {
                let shown = *self.progress.entry(id).or_insert_with(|| {
                    let shown = self.host.number();
                    lock(&self.host.0.progress).insert(shown, (id, self.process.input.clone()));
                    shown
                });
                self.host.emit(HostEvent::Progress {
                    id: shown,
                    title: clean_text(&title),
                    text: clean_text(&text),
                    percent,
                    background,
                });
            }
            Incoming::ProgressClose { id } => {
                if let Some(shown) = id.and_then(|id| self.progress.remove(&id)) {
                    lock(&self.host.0.progress).remove(&shown);
                    self.host.emit(HostEvent::ProgressClosed(shown));
                }
            }
            Incoming::Toast { title, text, tone } => {
                self.flags.spoke.store(true, Ordering::Release);
                self.host.emit(HostEvent::Toast {
                    title: clean_text(&title),
                    text: clean_text(&text),
                    error: tone == "error",
                });
            }
            Incoming::Prop { window, key, value } => {
                self.host.broadcast(
                    self.id,
                    &Outgoing::Prop {
                        window,
                        key: &key,
                        value: &value,
                    },
                );
                lock(&self.host.0.properties).insert((window, key), value);
            }
            Incoming::Settings { addon } => self.host.settings_changed(self.id, &addon),
            Incoming::Unsupported { window } => {
                tracing::info!(
                    addon = self.request.addon,
                    window,
                    "ventana sin equivalente"
                );
                if self.request.quiet {
                    return;
                }
                self.host.emit(HostEvent::Unsupported {
                    addon: self.request.addon.clone(),
                });
            }
            Incoming::Problem { place, problem } => self.report(&place, &problem),
            Incoming::Done { problem } => {
                if let Some(problem) = &problem {
                    self.report("main", problem);
                }
                self.sender.send(RunMessage::Done { problem }).ok();
                self.replace();
            }
        }
    }

    fn report(&self, place: &str, problem: &Problem) {
        tracing::warn!(
            addon = self.request.addon,
            place,
            kind = problem.kind,
            trace = problem.trace.join(" < "),
            "fallo dentro del addon"
        );
    }

    fn on_ask(&mut self, number: u64, kind: String, details: Map<String, Value>) {
        if kind == "input"
            && let Some(answer) = self.request.answers.pop_front()
        {
            self.process.input.send(&Outgoing::Answer {
                id: number,
                value: &Value::String(answer),
            });
            return;
        }
        if !matches!(kind.as_str(), "ok" | "text") {
            self.flags.asked.store(true, Ordering::Release);
        }
        if self.request.quiet {
            self.flags.dismissed.store(true, Ordering::Release);
            self.process.input.send(&Outgoing::Answer {
                id: number,
                value: &Value::Null,
            });
            return;
        }
        self.flags.spoke.store(true, Ordering::Release);
        let mut details = Value::Object(details);
        clean_details(&mut details);
        let Value::Object(details) = details else {
            return;
        };
        let dialog = Dialog {
            id: self.host.number(),
            addon: self.request.addon.clone(),
            kind,
            details,
        };
        lock(&self.host.0.pending).insert(
            dialog.id,
            Pending {
                dialog: dialog.clone(),
                number,
                input: self.process.input.clone(),
                flags: self.flags.clone(),
            },
        );
        self.host.emit(HostEvent::Ask(dialog));
    }

    /// Órdenes internas de Kodi que tienen sentido en VELA. El resto se ignora.
    fn on_builtin(&self, name: &str, args: Vec<String>) {
        let mut args = args.into_iter();
        match name {
            "playmedia" => {
                if let Some(url) = args.next() {
                    self.order(Order::Play { url, item: None });
                }
            }
            "runplugin" | "runaddon" => {
                let Some(url) = args.next() else { return };
                let url = if url.starts_with("plugin://") {
                    url
                } else {
                    format!("plugin://{url}/")
                };
                let Some(addon) = addon_of(&url) else { return };
                if let Err(error) = self.host.start(Request::plugin(addon, &url)) {
                    tracing::warn!(%error, "no se ha podido ejecutar la acción del addon");
                }
            }
            "container.update" | "activatewindow" => {
                let mut args: Vec<String> = args.collect();
                let Some(position) = args.iter().position(|arg| arg.starts_with("plugin://"))
                else {
                    return;
                };
                let path = args.swap_remove(position);
                self.order(Order::Navigate {
                    path,
                    replace: args.iter().any(|arg| arg.eq_ignore_ascii_case("replace")),
                });
            }
            "container.refresh" => self.order(Order::Refresh),
            "playercontrol" => {
                let command = args.next().unwrap_or_default().to_ascii_lowercase();
                if matches!(command.as_str(), "stop" | "play") {
                    self.host.emit(HostEvent::Player {
                        command: if command == "play" {
                            "pause".into()
                        } else {
                            command
                        },
                        value: Value::Null,
                    });
                }
            }
            _ => tracing::debug!(name, "orden de Kodi sin equivalente"),
        }
    }
}

/// `plugin://plugin.video.x/…` → `plugin.video.x`
pub fn addon_of(url: &str) -> Option<&str> {
    url.strip_prefix("plugin://")?
        .split(['/', '?'])
        .next()
        .filter(|id| super::installed::is_addon_id(id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn finds_the_addon_of_a_path() {
        assert_eq!(
            addon_of("plugin://plugin.video.x/?a"),
            Some("plugin.video.x")
        );
        assert_eq!(
            addon_of("plugin://plugin.video.x?a"),
            Some("plugin.video.x")
        );
        assert_eq!(addon_of("plugin://../x"), None);
        assert_eq!(addon_of("https://plugin.video.x/"), None);
    }

    #[test]
    fn cleans_texts_but_not_values() {
        let mut details = json!({
            "title": "[B]Elige[/B]",
            "value": "[B]x[/B]",
            "options": ["[COLOR red]uno[/COLOR]", { "label": "[I]dos[/I]" }],
            "fields": [{ "id": "[B]", "label": "[B]a[/B]", "options": ["[B]b[/B]"], "value": "[B]" }],
        });
        clean_details(&mut details);
        assert_eq!(
            details,
            json!({
                "title": "Elige",
                "value": "[B]x[/B]",
                "options": ["uno", { "label": "dos" }],
                "fields": [{ "id": "[B]", "label": "a", "options": ["b"], "value": "[B]" }],
            })
        );
    }
}
