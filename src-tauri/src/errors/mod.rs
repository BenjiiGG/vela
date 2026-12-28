//! Error único de la aplicación. Se serializa hacia la interfaz como
//! `{ code, message }`: la interfaz decide por `code` y muestra `message`.

use serde::ser::{Serialize, SerializeStruct, Serializer};

pub type Result<T> = std::result::Result<T, VelaError>;

#[derive(Debug, Clone, thiserror::Error)]
pub enum VelaError {
    /// El addon ha fallado o no ha devuelto lo que se le pedía.
    #[error("{0}")]
    Addon(String),
    /// El vídeo no se puede abrir.
    #[error("{0}")]
    Playback(String),
    #[error("{0}")]
    Unsupported(String),
    #[error("{0}")]
    InvalidInput(String),
    #[error("Petición cancelada.")]
    Cancelled,
    #[error("Error de la base de datos local: {0}")]
    Database(String),
    #[error("Error de red: {0}")]
    Http(String),
    #[error("Error de archivo: {0}")]
    Io(String),
    #[error("Respuesta no válida: {0}")]
    Decode(String),
}

impl VelaError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Addon(_) => "addon",
            Self::Playback(_) => "playback",
            Self::Unsupported(_) => "unsupported",
            Self::InvalidInput(_) => "invalid_input",
            Self::Cancelled => "cancelled",
            Self::Database(_) => "database",
            Self::Http(_) => "http",
            Self::Io(_) => "io",
            Self::Decode(_) => "decode",
        }
    }
}

impl Serialize for VelaError {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("VelaError", 2)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}

impl From<rusqlite::Error> for VelaError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(error.to_string())
    }
}

impl From<std::io::Error> for VelaError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}

impl From<serde_json::Error> for VelaError {
    fn from(error: serde_json::Error) -> Self {
        Self::Decode(error.to_string())
    }
}

impl From<reqwest::Error> for VelaError {
    fn from(error: reqwest::Error) -> Self {
        // `without_url`: las URLs de los addons pueden llevar tokens.
        Self::Http(error.without_url().to_string())
    }
}
