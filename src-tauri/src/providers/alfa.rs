//! Alfa: además de navegar, buscador propio y listas de películas y series.
//!
//! Sus rutas son un objeto JSON en base64. Aquí se escriben las de su módulo
//! `search`, que consulta The Movie Database y devuelve fichas con carátula. Al
//! abrir una ficha, Alfa busca ese título en todos sus canales.

use async_trait::async_trait;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use super::{AddonProvider, Listing, MediaProvider};
use crate::errors::Result;
use crate::models::{MediaItem, MediaKind, ProviderInfo, Section};

pub use crate::addons::alfa::ID;

/// Título, tipo y lista de The Movie Database.
const SECTIONS: [(&str, MediaKind, &str); 6] = [
    ("Películas populares", MediaKind::Movie, "movie/popular"),
    ("En cines", MediaKind::Movie, "movie/now_playing"),
    (
        "Películas mejor valoradas",
        MediaKind::Movie,
        "movie/top_rated",
    ),
    ("Series populares", MediaKind::Series, "tv/popular"),
    ("Series en emisión", MediaKind::Series, "tv/on_the_air"),
    ("Series mejor valoradas", MediaKind::Series, "tv/top_rated"),
];

pub struct AlfaProvider(AddonProvider);

fn mode(kind: MediaKind) -> &'static str {
    if kind == MediaKind::Series {
        "tvshow"
    } else {
        "movie"
    }
}

fn route(item: &Value) -> String {
    let encoded = STANDARD.encode(item.to_string());
    let encoded = encoded
        .replace('+', "%2B")
        .replace('/', "%2F")
        .replace('=', "%3D");
    format!("plugin://{ID}/?{encoded}")
}

impl AlfaProvider {
    pub fn new(mut provider: AddonProvider) -> Self {
        provider.info.capabilities.search = true;
        provider.info.capabilities.details = true;
        provider.info.sections = SECTIONS
            .iter()
            .map(|&(title, kind, list)| Section {
                id: format!("alfa.{}", list.replace('/', ".")),
                title: title.into(),
                kind,
                path: route(&json!({
                    "channel": "search",
                    "action": "discover_list",
                    "search_type": "list",
                    "list_type": list,
                    "mode": mode(kind),
                })),
            })
            .collect();
        Self(provider)
    }

    async fn search_kind(&self, query: &str, kind: MediaKind) -> Result<Vec<MediaItem>> {
        let path = route(&json!({
            "channel": "search",
            "action": "new_search",
            "mode": mode(kind),
        }));
        let listing = self.0.list(&path, true, &[query]).await?;
        // La última entrada es «Página siguiente».
        Ok(listing
            .items
            .into_iter()
            .filter(|item| item.kind == kind)
            .collect())
    }
}

#[async_trait]
impl MediaProvider for AlfaProvider {
    fn info(&self) -> &ProviderInfo {
        self.0.info()
    }

    fn owns(&self, path: &str) -> bool {
        self.0.owns(path)
    }

    async fn browse(&self, path: &str, quiet: bool) -> Result<Listing> {
        self.0.browse(path, quiet).await
    }

    async fn search(&self, query: &str) -> Result<Vec<MediaItem>> {
        let (movies, series) = tokio::join!(
            self.search_kind(query, MediaKind::Movie),
            self.search_kind(query, MediaKind::Series),
        );
        match (movies, series) {
            (Err(error), Err(_)) => Err(error),
            (movies, series) => {
                let mut items = movies.unwrap_or_default();
                items.extend(series.unwrap_or_default());
                Ok(items)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_carry_the_item_in_base64() {
        let path = route(&json!({ "title": "¿Qué?>>" }));
        let encoded = path
            .strip_prefix("plugin://plugin.video.alfa/?")
            .unwrap_or_default();
        assert!(!encoded.contains(['+', '/', '=']));
        let decoded = percent_encoding::percent_decode_str(encoded)
            .decode_utf8_lossy()
            .into_owned();
        let bytes = STANDARD.decode(decoded).unwrap_or_default();
        let item: Value = serde_json::from_slice(&bytes).unwrap_or_default();
        assert_eq!(item["title"], "¿Qué?>>");
    }
}
