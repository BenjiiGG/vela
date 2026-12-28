//! Motor de reproducción con mpv, dibujado dentro de la ventana de VELA.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::Deserialize;
use tokio::sync::broadcast;

use super::mpv::{Event, Format, Mpv, Reason, Value};
use super::surface::Surface;
use super::{Command, End, EngineEvent, PlaybackEngine, Snapshot, Source};
use crate::errors::Result;
use crate::models::Track;

const OPTIONS: [(&str, &str); 25] = [
    // Nada de la configuración que el usuario tenga para su propio mpv.
    ("config", "no"),
    ("load-scripts", "no"),
    ("ytdl", "no"),
    ("terminal", "no"),
    // Los mandos los pone VELA.
    ("osc", "no"),
    ("osd-level", "0"),
    ("input-default-bindings", "no"),
    ("input-vo-keyboard", "no"),
    ("input-cursor", "no"),
    ("input-media-keys", "no"),
    ("cursor-autohide", "no"),
    ("idle", "yes"),
    ("keep-open", "no"),
    ("vo", "gpu-next"),
    ("gpu-api", "d3d11"),
    ("volume-max", "100"),
    ("audio-client-name", "VELA"),
    // HLS y DASH son listas que remiten a otras direcciones. Tienen que poder
    // seguirlas, pero nunca hasta los archivos de este equipo.
    (
        "demuxer-lavf-o",
        "protocol_whitelist=%53%http,https,tcp,tls,udp,rtp,srtp,crypto,data,httpproxy",
    ),
    ("ordered-chapters", "no"),
    ("network-timeout", "30"),
    ("demuxer-max-bytes", "150MiB"),
    ("demuxer-max-back-bytes", "50MiB"),
    ("alang", "es,spa,es-ES,es-419"),
    ("slang", "es,spa,es-ES,es-419"),
    ("subs-with-matching-audio", "no"),
];

const PROPERTIES: [(&str, Format); 10] = [
    ("pause", Format::Flag),
    ("paused-for-cache", Format::Flag),
    ("seeking", Format::Flag),
    ("time-pos", Format::Double),
    ("duration", Format::Double),
    ("seekable", Format::Flag),
    ("mute", Format::Flag),
    ("track-list", Format::Text),
    ("aid", Format::Text),
    ("sid", Format::Text),
];

/// Las órdenes que no son una carga no necesitan número.
const NO_REPLY: u64 = 0;

struct Shared {
    snapshot: Mutex<Snapshot>,
    events: broadcast::Sender<EngineEvent>,
    surface: Arc<dyn Surface>,
    /// Última carga pedida.
    load: AtomicU64,
}

pub struct MpvEngine {
    library: PathBuf,
    mpv: Mutex<Option<Arc<Mpv>>>,
    shared: Arc<Shared>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl MpvEngine {
    pub fn new(library: PathBuf, surface: Arc<dyn Surface>) -> Self {
        Self {
            library,
            mpv: Mutex::default(),
            shared: Arc::new(Shared {
                snapshot: Mutex::new(Snapshot {
                    volume: 100,
                    ..Snapshot::default()
                }),
                events: broadcast::Sender::new(256),
                surface,
                load: AtomicU64::new(0),
            }),
        }
    }

    /// mpv se carga con el primer vídeo: quien solo mira el catálogo no lo paga.
    fn started(&self) -> Result<Arc<Mpv>> {
        let mut slot = lock(&self.mpv);
        if let Some(mpv) = slot.as_ref() {
            return Ok(mpv.clone());
        }
        let window = self.shared.surface.handle().to_string();
        let volume = lock(&self.shared.snapshot).volume.to_string();
        let mut options = OPTIONS.to_vec();
        options.push(("volume", &volume));
        if window != "0" {
            options.push(("wid", &window));
        }
        let mpv = Arc::new(Mpv::new(&self.library, &options)?);
        for (name, format) in PROPERTIES {
            mpv.observe(name, format)?;
        }
        let (weak, shared) = (Arc::downgrade(&mpv), self.shared.clone());
        std::thread::Builder::new()
            .name("mpv".into())
            .spawn(move || {
                let mut follower = Follower::new(shared);
                // Con la referencia débil, soltar el motor termina este hilo.
                while let Some(mpv) = weak.upgrade() {
                    if !follower.follow(mpv.wait_event(0.5)) {
                        return;
                    }
                }
            })?;
        *slot = Some(mpv.clone());
        Ok(mpv)
    }

    fn running(&self) -> Option<Arc<Mpv>> {
        lock(&self.mpv).clone()
    }
}

impl PlaybackEngine for MpvEngine {
    fn load(&self, source: &Source, hardware_decoding: bool) -> Result<u64> {
        let mpv = self.started()?;
        let load = self.shared.load.fetch_add(1, Ordering::AcqRel) + 1;
        let set = |name: &str, value: &str| mpv.command(NO_REPLY, &["set", name, value]);
        let header = |wanted: &str| {
            source
                .headers
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(wanted))
                .map_or("", |(_, value)| value.as_str())
        };
        set("user-agent", header("user-agent"))?;
        set("referrer", header("referer"))?;
        mpv.command(NO_REPLY, &["change-list", "http-header-fields", "clr", ""])?;
        for (name, value) in &source.headers {
            if !name.eq_ignore_ascii_case("user-agent") && !name.eq_ignore_ascii_case("referer") {
                let line = format!("{name}: {value}");
                mpv.command(
                    NO_REPLY,
                    &["change-list", "http-header-fields", "append", &line],
                )?;
            }
        }
        mpv.command(NO_REPLY, &["change-list", "sub-files", "clr", ""])?;
        for path in &source.subtitles {
            mpv.command(NO_REPLY, &["change-list", "sub-files", "append", path])?;
        }
        set("hwdec", if hardware_decoding { "auto-safe" } else { "no" })?;
        let start = source
            .start
            .map_or("none".to_owned(), |seconds| format!("+{seconds:.1}"));
        set("start", &start)?;
        set("pause", "no")?;
        mpv.command(load, &["loadfile", &source.url, "replace"])?;
        Ok(load)
    }

    fn command(&self, command: Command) -> Result<()> {
        if let Command::SetVolume(percent) = command {
            // Se recuerda aunque mpv todavía no esté cargado.
            lock(&self.shared.snapshot).volume = percent.min(100);
            self.shared.events.send(EngineEvent::Changed).ok();
        }
        let Some(mpv) = self.running() else {
            return Ok(());
        };
        let track = |index: Option<i64>| index.map_or("no".to_owned(), |index| index.to_string());
        match command {
            Command::TogglePause => mpv.command(NO_REPLY, &["cycle", "pause"]),
            Command::Stop => mpv.command(NO_REPLY, &["stop"]),
            Command::SeekTo(seconds) => mpv.command(
                NO_REPLY,
                &["seek", &format!("{:.2}", seconds.max(0.0)), "absolute"],
            ),
            Command::SeekBy(seconds) => {
                mpv.command(NO_REPLY, &["seek", &seconds.to_string(), "relative"])
            }
            Command::SetVolume(percent) => {
                mpv.command(NO_REPLY, &["set", "volume", &percent.min(100).to_string()])
            }
            Command::ToggleMute => mpv.command(NO_REPLY, &["cycle", "mute"]),
            Command::SetAudio(index) => mpv.command(NO_REPLY, &["set", "aid", &track(Some(index))]),
            Command::SetSubtitle(index) => mpv.command(NO_REPLY, &["set", "sid", &track(index)]),
        }
    }

    fn add_subtitles(&self, path: &str) -> Result<()> {
        match self.running() {
            Some(mpv) => mpv.command(NO_REPLY, &["sub-add", path, "select"]),
            None => Ok(()),
        }
    }

    fn snapshot(&self) -> Snapshot {
        lock(&self.shared.snapshot).clone()
    }

    fn events(&self) -> broadcast::Receiver<EngineEvent> {
        self.shared.events.subscribe()
    }

    fn shutdown(&self) {
        // El hilo de eventos suelta la última referencia y mpv se destruye.
        if let Some(mpv) = lock(&self.mpv).take() {
            mpv.command(NO_REPLY, &["quit"]).ok();
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
struct RawTrack {
    id: i64,
    #[serde(rename = "type")]
    kind: String,
    title: Option<String>,
    lang: Option<String>,
    codec: Option<String>,
    audio_channels: Option<i64>,
    forced: bool,
}

fn language(code: &str) -> String {
    let name = match code.split(['-', '_']).next().unwrap_or_default() {
        "es" | "spa" if code.contains("419") => "Español latino",
        "es" | "spa" => "Español",
        "en" | "eng" => "Inglés",
        "fr" | "fra" | "fre" => "Francés",
        "de" | "deu" | "ger" => "Alemán",
        "it" | "ita" => "Italiano",
        "pt" | "por" => "Portugués",
        "ca" | "cat" => "Catalán",
        "gl" | "glg" => "Gallego",
        "eu" | "eus" | "baq" => "Euskera",
        "ja" | "jpn" => "Japonés",
        "ko" | "kor" => "Coreano",
        "zh" | "zho" | "chi" => "Chino",
        "ru" | "rus" => "Ruso",
        "und" | "" => return String::new(),
        other => return other.to_uppercase(),
    };
    name.to_owned()
}

fn track(raw: &RawTrack, position: usize) -> Track {
    let mut parts: Vec<String> = Vec::new();
    let mut add = |part: String| {
        if !part.is_empty() && !parts.contains(&part) {
            parts.push(part);
        }
    };
    add(language(raw.lang.as_deref().unwrap_or_default()));
    add(raw.title.clone().unwrap_or_default());
    match raw.audio_channels {
        Some(1) => add("mono".into()),
        Some(2) => add("estéreo".into()),
        Some(6) => add("5.1".into()),
        Some(8) => add("7.1".into()),
        _ => {}
    }
    if raw.forced {
        add("forzados".into());
    }
    if parts.is_empty() {
        parts.push(match &raw.codec {
            Some(codec) => format!("Pista {position} ({codec})"),
            None => format!("Pista {position}"),
        });
    }
    Track {
        index: raw.id,
        label: parts.join(", "),
    }
}

fn tracks(json: &str, kind: &str) -> Vec<Track> {
    let all: Vec<RawTrack> = serde_json::from_str(json).unwrap_or_default();
    all.iter()
        .filter(|raw| raw.kind == kind)
        .zip(1..)
        .map(|(raw, position)| track(raw, position))
        .collect()
}

fn explain(error: i32) -> &'static str {
    match error {
        -13 => {
            "No se ha podido abrir el vídeo. Puede que el enlace haya caducado: prueba con otra fuente."
        }
        -14 => "No se ha podido abrir la salida de audio.",
        -15 => "No se ha podido iniciar la imagen. Actualiza el controlador de la tarjeta gráfica.",
        -16 => "El enlace no contiene ningún vídeo. Prueba con otra fuente.",
        -17 | -18 => "El formato del vídeo no se reconoce. Prueba con otra fuente.",
        _ => "La reproducción se ha interrumpido. Prueba con otra fuente.",
    }
}

/// Traduce lo que cuenta mpv. Vive en su propio hilo.
struct Follower {
    shared: Arc<Shared>,
    /// Entrada de mpv → número de carga.
    entries: HashMap<i64, u64>,
    current: Option<u64>,
    /// Ya se ha avisado de que la carga actual se ve.
    announced: bool,
    waiting_cache: bool,
    seeking: bool,
}

impl Follower {
    fn new(shared: Arc<Shared>) -> Self {
        Self {
            shared,
            entries: HashMap::new(),
            current: None,
            announced: false,
            waiting_cache: false,
            seeking: false,
        }
    }

    fn emit(&self, event: EngineEvent) {
        self.shared.events.send(event).ok();
    }

    fn finish(&mut self, load: u64, end: End) {
        // Si ya se ha pedido otro vídeo, la imagen sigue en su sitio.
        if self.shared.load.load(Ordering::Acquire) == load {
            self.shared.surface.hide();
        }
        {
            let mut snapshot = lock(&self.shared.snapshot);
            *snapshot = Snapshot {
                volume: snapshot.volume,
                muted: snapshot.muted,
                position: snapshot.position,
                duration: snapshot.duration,
                ..Snapshot::default()
            };
        }
        self.emit(EngineEvent::Finished { load, end });
    }

    /// `false` cuando mpv se ha cerrado.
    fn follow(&mut self, event: Event) -> bool {
        match event {
            Event::Shutdown => return false,
            Event::Reply {
                userdata,
                error,
                entry,
            } if userdata != NO_REPLY => match entry {
                Some(entry) if error >= 0 => {
                    self.entries.insert(entry, userdata);
                }
                _ => self.finish(userdata, End::Failed(explain(error).into())),
            },
            Event::Start { entry } => {
                self.current = self.entries.get(&entry).copied();
                self.announced = false;
            }
            Event::Restart => {
                if let Some(load) = self.current
                    && !self.announced
                {
                    self.announced = true;
                    self.shared.surface.show();
                    self.emit(EngineEvent::Started(load));
                }
            }
            Event::End { entry, reason } => {
                let Some(load) = self.entries.remove(&entry) else {
                    return true;
                };
                let end = match reason {
                    Reason::Redirected(first, count) => {
                        self.entries
                            .extend((0..i64::from(count)).map(|offset| (first + offset, load)));
                        return true;
                    }
                    Reason::Complete => End::Complete,
                    Reason::Stopped => End::Stopped,
                    Reason::Failed(error) => End::Failed(explain(error).into()),
                };
                self.finish(load, end);
            }
            Event::Property { name, value } => self.on_property(&name, value),
            Event::None | Event::Other | Event::Reply { .. } => {}
        }
        true
    }

    fn on_property(&mut self, name: &str, value: Value) {
        let shared = self.shared.clone();
        let mut snapshot = lock(&shared.snapshot);
        let flag = value == Value::Flag(true);
        let number = if let Value::Double(number) = value {
            Some(number)
        } else {
            None
        };
        let chosen = |value: &Value| match value {
            Value::Text(text) => text.parse().ok(),
            _ => None,
        };
        match name {
            // Al terminar desaparece; la última posición aún hace falta.
            "time-pos" => {
                if let Some(position) = number {
                    snapshot.position = position.max(0.0);
                }
                return;
            }
            "duration" => {
                if let Some(duration) = number {
                    snapshot.duration = duration;
                }
            }
            "pause" => snapshot.paused = flag,
            "paused-for-cache" => self.waiting_cache = flag,
            "seeking" => self.seeking = flag,
            "seekable" => snapshot.can_seek = flag,
            "mute" => snapshot.muted = flag,
            "aid" => snapshot.audio_track = chosen(&value),
            "sid" => snapshot.subtitle = chosen(&value),
            "track-list" => {
                if let Value::Text(json) = &value {
                    snapshot.audio_tracks = tracks(json, "audio");
                    snapshot.subtitles = tracks(json, "sub");
                }
            }
            _ => return,
        }
        snapshot.buffering = self.waiting_cache || self.seeking;
        drop(snapshot);
        self.emit(EngineEvent::Changed);
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::path::Path;
    use std::time::{Duration, Instant};

    use super::super::mpv::Reason;
    use super::*;

    /// Una lista HLS con un solo trozo, servida por este equipo.
    fn serve(segment: &str) -> std::io::Result<String> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let address = format!("http://{}/lista.m3u8", listener.local_addr()?);
        let list = format!(
            "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:2\n#EXTINF:2,\n{segment}\n#EXT-X-ENDLIST\n"
        );
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut lines = match stream.try_clone() {
                    Ok(reader) => BufReader::new(reader)
                        .lines()
                        .map_while(std::io::Result::ok),
                    Err(_) => continue,
                };
                let first = lines.next().unwrap_or_default();
                lines.find(String::is_empty);
                let body: &[u8] = if first.contains(".m3u8") {
                    list.as_bytes()
                } else {
                    include_bytes!("../../tests/fixtures/clip.ts")
                };
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
                .ok();
                stream.write_all(body).ok();
            }
        });
        Ok(address)
    }

    /// Con el mpv de VELA y sus mismas opciones, sin ventana ni sonido.
    fn plays(address: &str) -> Result<bool> {
        let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../runtime/mpv-dev/libmpv-2.dll");
        let mut options = OPTIONS.to_vec();
        options.extend([("vo", "null"), ("ao", "null")]);
        let mpv = Mpv::new(&library, &options)?;
        mpv.command(NO_REPLY, &["loadfile", address, "replace"])?;
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(15) {
            match mpv.wait_event(0.5) {
                Event::Restart => return Ok(true),
                Event::End {
                    reason: Reason::Failed(_),
                    ..
                } => return Ok(false),
                _ => {}
            }
        }
        Ok(false)
    }

    #[test]
    fn plays_lists_but_not_the_files_of_this_computer() -> Result<()> {
        let clip = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/clip.ts");
        let clip = clip.to_string_lossy().replace('\\', "/");
        assert!(plays(&clip)?);
        assert!(plays(&serve("trozo.ts")?)?);
        assert!(!plays(&serve(&clip)?)?);
        assert!(!plays(&serve(&format!("file:///{clip}"))?)?);
        Ok(())
    }

    #[test]
    fn names_tracks_in_spanish() {
        let json = r#"[
            {"id":1,"type":"video","codec":"h264"},
            {"id":1,"type":"audio","lang":"spa","title":"Español","audio-channels":6},
            {"id":2,"type":"audio","codec":"aac"},
            {"id":1,"type":"sub","lang":"es-419","forced":true}
        ]"#;
        let labels = |kind| -> Vec<String> {
            tracks(json, kind)
                .into_iter()
                .map(|track| track.label)
                .collect()
        };
        assert_eq!(labels("audio"), ["Español, 5.1", "Pista 2 (aac)"]);
        assert_eq!(labels("sub"), ["Español latino, forzados"]);
        assert!(tracks("no es json", "audio").is_empty());
    }
}
