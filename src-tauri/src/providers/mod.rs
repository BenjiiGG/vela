//! Proveedores de contenido.
//!
//! Cada proveedor declara lo que sabe hacer de verdad. Lo que no soporta usa
//! la implementación por defecto, que responde `Unsupported`.

pub mod addon;
pub mod alfa;
pub mod normalize;
pub mod raw;

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;

use crate::addons::{AddonHost, installed};
use crate::errors::{Result, VelaError};
use crate::models::{MediaItem, ProviderInfo};

pub use addon::AddonProvider;
pub use alfa::AlfaProvider;

#[derive(Debug)]
pub struct Listing {
    pub items: Vec<MediaItem>,
    /// Ha preguntado algo al usuario por el camino.
    pub interactive: bool,
}

#[async_trait]
pub trait MediaProvider: Send + Sync {
    fn info(&self) -> &ProviderInfo;

    /// `true` si `path` pertenece a este proveedor.
    fn owns(&self, path: &str) -> bool;

    /// Contenido de una carpeta. `path` sale de `info().root`, de una sección o
    /// de un elemento que haya devuelto este mismo proveedor.
    ///
    /// `quiet` es para refrescos que el usuario no ha pedido: no puede enseñar
    /// nada, y si el addon necesita preguntar algo, falla.
    async fn browse(&self, path: &str, quiet: bool) -> Result<Listing>;

    async fn search(&self, _query: &str) -> Result<Vec<MediaItem>> {
        Err(VelaError::Unsupported(format!(
            "{} no permite buscar desde VELA.",
            self.info().name
        )))
    }
}

pub type Registry = BTreeMap<String, Arc<dyn MediaProvider>>;

/// Un proveedor por cada addon de vídeo que VELA tenga copiado.
pub fn discover(host: &AddonHost, disabled: &[String]) -> Registry {
    installed::video_addons(host.home())
        .into_iter()
        .map(|addon| {
            let enabled = !disabled.contains(&addon.id);
            let provider = AddonProvider::new(host.clone(), &addon, enabled);
            let provider: Arc<dyn MediaProvider> = if addon.id == alfa::ID {
                Arc::new(AlfaProvider::new(provider))
            } else {
                Arc::new(provider)
            };
            (addon.manifest.id, provider)
        })
        .collect()
}
