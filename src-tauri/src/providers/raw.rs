//! Elementos tal y como los describen los addons. Solo los campos que se usan.
//!
//! Los addons rellenan estos campos a su manera, así que todo es opcional y
//! ningún valor raro debe tirar abajo una carpeta entera.

use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// Convierte en valor por defecto cualquier tipo inesperado.
fn lenient<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + serde::de::DeserializeOwned,
{
    let value = Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Art {
    pub poster: Option<String>,
    pub fanart: Option<String>,
    pub landscape: Option<String>,
    pub thumb: Option<String>,
    pub icon: Option<String>,
    #[serde(rename = "tvshow.poster")]
    pub show_poster: Option<String>,
    #[serde(rename = "tvshow.fanart")]
    pub show_fanart: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RawResume {
    pub position: f64,
    pub total: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RawCast {
    pub name: String,
    pub role: Option<String>,
    pub thumbnail: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RawItem {
    #[serde(deserialize_with = "lenient")]
    pub label: String,
    #[serde(deserialize_with = "lenient")]
    pub title: String,
    #[serde(deserialize_with = "lenient")]
    pub file: String,
    #[serde(deserialize_with = "lenient")]
    pub filetype: String,
    #[serde(rename = "type", deserialize_with = "lenient")]
    pub kind: String,
    #[serde(deserialize_with = "lenient")]
    pub art: Art,
    #[serde(deserialize_with = "lenient")]
    pub thumbnail: String,
    #[serde(deserialize_with = "lenient")]
    pub fanart: String,
    #[serde(deserialize_with = "lenient")]
    pub plot: String,
    #[serde(deserialize_with = "lenient")]
    pub outline: String,
    #[serde(deserialize_with = "lenient")]
    pub originaltitle: String,
    #[serde(deserialize_with = "lenient")]
    pub showtitle: String,
    #[serde(deserialize_with = "lenient")]
    pub trailer: String,
    #[serde(deserialize_with = "lenient")]
    pub premiered: String,
    #[serde(deserialize_with = "lenient")]
    pub year: i64,
    #[serde(deserialize_with = "lenient")]
    pub runtime: i64,
    #[serde(deserialize_with = "lenient")]
    pub rating: f64,
    #[serde(deserialize_with = "lenient")]
    pub genre: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    pub director: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    pub cast: Vec<RawCast>,
    #[serde(deserialize_with = "lenient")]
    pub season: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    pub episode: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    pub playcount: i64,
    #[serde(deserialize_with = "lenient")]
    pub resume: RawResume,
    #[serde(deserialize_with = "lenient")]
    pub customproperties: Value,
    #[serde(deserialize_with = "lenient")]
    pub subtitles: Vec<String>,
}
