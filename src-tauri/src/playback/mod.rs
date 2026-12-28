//! Reproducción. `PlaybackEngine` separa la lógica del motor concreto, que hoy
//! es mpv.

pub mod controller;
pub mod mpv;
pub mod mpv_engine;
pub mod source;
pub mod surface;

use tokio::sync::broadcast;

use crate::errors::Result;
use crate::models::Track;

pub use controller::PlaybackController;
pub use mpv_engine::MpvEngine;
pub use source::Source;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Snapshot {
    pub paused: bool,
    pub buffering: bool,
    pub position: f64,
    pub duration: f64,
    pub can_seek: bool,
    pub volume: u8,
    pub muted: bool,
    pub audio_tracks: Vec<Track>,
    pub audio_track: Option<i64>,
    pub subtitles: Vec<Track>,
    pub subtitle: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command {
    TogglePause,
    Stop,
    SeekTo(f64),
    SeekBy(i32),
    SetVolume(u8),
    ToggleMute,
    SetAudio(i64),
    /// `None` los desactiva.
    SetSubtitle(Option<i64>),
}

/// Cada aviso lleva el número de la carga a la que se refiere, para no
/// confundir el final de un vídeo con el principio del siguiente.
#[derive(Debug, Clone, PartialEq)]
pub enum EngineEvent {
    Started(u64),
    /// Ha cambiado algo de `snapshot`, aparte de la posición.
    Changed,
    Finished {
        load: u64,
        end: End,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum End {
    /// Ha llegado al final.
    Complete,
    Stopped,
    Failed(String),
}

pub trait PlaybackEngine: Send + Sync {
    /// Empieza a abrir el vídeo y devuelve el número de la carga. El resultado
    /// llega por `events`.
    fn load(&self, source: &Source, hardware_decoding: bool) -> Result<u64>;
    fn command(&self, command: Command) -> Result<()>;
    fn add_subtitles(&self, path: &str) -> Result<()>;
    /// Nunca espera al motor: devuelve lo último que se sabe.
    fn snapshot(&self) -> Snapshot;
    fn events(&self) -> broadcast::Receiver<EngineEvent>;
    fn shutdown(&self);
}
