//! Modelos comunes que comparten todos los proveedores y la interfaz.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MediaKind {
    Movie,
    Series,
    Season,
    Episode,
    /// Vídeo sin clasificar (fuentes, clips, directos...).
    Video,
    /// Carpeta de navegación sin metadatos propios.
    Folder,
}

/// Cómo hay que abrir un elemento.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlayMode {
    /// Es una carpeta: se navega, no se reproduce.
    None,
    /// Un archivo, o un addon que contesta con la dirección del vídeo.
    Open,
    /// El addon ejecuta una acción propia y lanza él la reproducción.
    RunPlugin,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Resume {
    pub position: f64,
    pub total: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CastMember {
    pub name: String,
    pub role: Option<String>,
    pub thumbnail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaItem {
    /// Estable entre sesiones: depende del proveedor y de la ruta original.
    pub id: String,
    pub provider_id: String,
    pub kind: MediaKind,
    pub title: String,
    /// Ruta original del addon. Imprescindible para navegar y reproducir.
    pub path: String,
    pub play_mode: PlayMode,
    #[serde(default)]
    pub original_title: Option<String>,
    #[serde(default)]
    pub show_title: Option<String>,
    #[serde(default)]
    pub plot: Option<String>,
    #[serde(default)]
    pub year: Option<u32>,
    #[serde(default)]
    pub runtime_seconds: Option<u32>,
    #[serde(default)]
    pub rating: Option<f64>,
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub directors: Vec<String>,
    #[serde(default)]
    pub cast: Vec<CastMember>,
    #[serde(default)]
    pub trailer: Option<String>,
    #[serde(default)]
    pub season: Option<u32>,
    #[serde(default)]
    pub episode: Option<u32>,
    #[serde(default)]
    pub poster: Option<String>,
    #[serde(default)]
    pub thumbnail: Option<String>,
    #[serde(default)]
    pub backdrop: Option<String>,
    #[serde(default)]
    pub watched: bool,
    #[serde(default)]
    pub resume: Option<Resume>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    pub browse: bool,
    pub search: bool,
    pub details: bool,
    pub seasons: bool,
    pub playback: bool,
    /// Tiene pantalla de ajustes propia.
    pub settings: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderInfo {
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    pub summary: Option<String>,
    pub icon: Option<String>,
    pub backdrop: Option<String>,
    /// Ruta por la que empieza la navegación.
    pub root: String,
    pub enabled: bool,
    pub capabilities: Capabilities,
    /// Listas que el proveedor ofrece ya hechas (populares, en cines...).
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub id: String,
    pub title: String,
    pub path: String,
    pub kind: MediaKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryPage {
    pub items: Vec<MediaItem>,
    /// Milisegundos desde época Unix.
    pub fetched_at: i64,
    pub stale: bool,
    /// Salió de una pregunta al usuario: volver a entrar vuelve a preguntar.
    pub interactive: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pin {
    pub id: String,
    pub title: String,
    pub provider_id: String,
    pub path: String,
    pub position: i64,
    pub hidden: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub item: MediaItem,
    /// Ficha desde la que se eligió la fuente, si la hubo.
    pub context: Option<MediaItem>,
    pub position: f64,
    pub total: f64,
    pub watched: bool,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlaybackStatus {
    #[default]
    Idle,
    /// Petición enviada; el addon está resolviendo la fuente.
    Preparing,
    Playing,
    Paused,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub index: i64,
    pub label: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackState {
    pub status: PlaybackStatus,
    pub item: Option<MediaItem>,
    pub context: Option<MediaItem>,
    /// Título del vídeo cuando no hay ficha: lo ha puesto en marcha un addon.
    pub title: Option<String>,
    pub position: f64,
    pub duration: f64,
    pub can_seek: bool,
    /// Esperando datos de la red.
    pub buffering: bool,
    pub volume: u8,
    pub muted: bool,
    pub audio_tracks: Vec<Track>,
    pub audio_track: Option<i64>,
    pub subtitles: Vec<Track>,
    pub subtitle: Option<i64>,
    pub error: Option<String>,
}
