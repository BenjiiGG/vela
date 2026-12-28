//! De la dirección que da un addon a algo que el reproductor puede abrir.

use std::path::Path;

use percent_encoding::percent_decode_str;

use crate::errors::{Result, VelaError};
use crate::providers::raw::RawItem;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Source {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub subtitles: Vec<String>,
    /// Segundos.
    pub start: Option<f64>,
}

const SCHEMES: [&str; 8] = [
    "http", "https", "rtmp", "rtmps", "rtmpe", "rtsp", "rtsps", "mms",
];

fn property<'a>(item: &'a RawItem, name: &str) -> Option<&'a str> {
    item.customproperties
        .as_object()?
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))?
        .1
        .as_str()
        .filter(|value| !value.is_empty())
}

/// `clave=valor&clave=valor`, como se escriben las cabeceras tras la barra.
fn parse_headers(options: &str) -> Vec<(String, String)> {
    options
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .filter_map(|(name, value)| {
            let valid = !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
            let value = percent_decode_str(value).decode_utf8_lossy().into_owned();
            // Un salto de línea permitiría colar cabeceras.
            (valid && !value.is_empty() && !value.contains(['\r', '\n', '\0']))
                .then(|| (name.to_owned(), value))
        })
        .collect()
}

impl Source {
    pub fn new(raw: &str, item: Option<&RawItem>) -> Result<Self> {
        let unsupported = |message: &str| Err(VelaError::Playback(message.into()));
        let (url, options) = raw.split_once('|').unwrap_or((raw, ""));
        let mut headers = parse_headers(options);
        let mut subtitles = Vec::new();
        if let Some(item) = item {
            if property(item, "inputstream.adaptive.license_key").is_some()
                || property(item, "inputstream.adaptive.license_type").is_some()
                || property(item, "inputstream.adaptive.drm").is_some()
            {
                return unsupported("Este vídeo está protegido con DRM y VELA no puede abrirlo.");
            }
            for name in [
                "inputstream.adaptive.manifest_headers",
                "inputstream.adaptive.stream_headers",
            ] {
                for (key, value) in parse_headers(property(item, name).unwrap_or_default()) {
                    if !headers
                        .iter()
                        .any(|(known, _)| known.eq_ignore_ascii_case(&key))
                    {
                        headers.push((key, value));
                    }
                }
            }
            subtitles = item
                .subtitles
                .iter()
                .filter(|path| is_allowed(path))
                .cloned()
                .collect();
        }
        if url.is_empty() {
            return unsupported("El addon no ha dado ninguna dirección para este vídeo.");
        }
        if !is_allowed(url) {
            return unsupported("VELA no sabe abrir el tipo de enlace que ha dado el addon.");
        }
        Ok(Self {
            url: url.to_owned(),
            headers,
            subtitles,
            start: None,
        })
    }
}

/// Protocolos de vídeo y archivos que existen. mpv entiende otros esquemas
/// (`edl://`, `lavfi://`...) que un addon no debe poder usar.
fn is_allowed(url: &str) -> bool {
    match url.split_once("://") {
        Some((scheme, rest)) => {
            SCHEMES.contains(&scheme.to_ascii_lowercase().as_str()) && !rest.is_empty()
        }
        None => Path::new(url).is_file(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(value: serde_json::Value) -> RawItem {
        serde_json::from_value(value).unwrap_or_default()
    }

    #[test]
    fn reads_headers_after_the_bar() -> Result<()> {
        let source = Source::new(
            "https://a.es/v.m3u8?x=1|User-Agent=Mozilla%2F5.0&Referer=https://b.es/&Mal=a%0d%0ab",
            None,
        )?;
        assert_eq!(source.url, "https://a.es/v.m3u8?x=1");
        assert_eq!(
            source.headers,
            [
                ("User-Agent".to_owned(), "Mozilla/5.0".to_owned()),
                ("Referer".to_owned(), "https://b.es/".to_owned()),
            ]
        );
        // Alfa deja la barra aunque no haya cabeceras.
        assert_eq!(Source::new("http://a.es/v.mp4|", None)?.headers, []);
        Ok(())
    }

    #[test]
    fn only_opens_known_protocols_and_existing_files() {
        for bad in [
            "",
            "edl://x",
            "lavfi://x",
            "plugin://x/",
            "javascript:1",
            "C:\\no\\existe.mkv",
            "https://",
        ] {
            assert!(Source::new(bad, None).is_err(), "{bad}");
        }
    }

    #[test]
    fn explains_protected_videos() {
        let protected = item(json!({
            "customproperties": { "inputstream.adaptive.license_type": "com.widevine.alpha" },
        }));
        let error = Source::new("https://a.es/v.mpd", Some(&protected))
            .err()
            .map(|error| error.to_string());
        assert!(error.is_some_and(|message| message.contains("DRM")));
    }
}
