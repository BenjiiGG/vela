//! Cualquier addon de vídeo, navegado por sus rutas `plugin://`.

use std::collections::VecDeque;

use async_trait::async_trait;

use super::normalize::{media_item, non_empty};
use super::{Listing, MediaProvider};
use crate::addons::host::{RunMessage, Stopper};
use crate::addons::installed::Installed;
use crate::addons::{AddonHost, Request};
use crate::errors::{Result, VelaError};
use crate::models::{Capabilities, ProviderInfo};

pub struct AddonProvider {
    host: AddonHost,
    pub(super) info: ProviderInfo,
}

/// Si nadie espera ya la respuesta, el addon tampoco tiene que seguir.
struct StopOnDrop(Option<Stopper>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        if let Some(stopper) = self.0.take() {
            stopper.stop();
        }
    }
}

impl AddonProvider {
    pub fn new(host: AddonHost, addon: &Installed, enabled: bool) -> Self {
        let picture = |path: &Option<std::path::PathBuf>| {
            path.as_ref()
                .map(|path| path.to_string_lossy().into_owned())
        };
        let info = ProviderInfo {
            id: addon.id.clone(),
            name: addon.name.clone(),
            version: non_empty(addon.version.clone()),
            summary: addon.summary.clone(),
            icon: picture(&addon.icon),
            backdrop: picture(&addon.fanart),
            root: format!(
                "plugin://{}/{}",
                addon.id,
                if addon.is_mixed {
                    "?content_type=video"
                } else {
                    ""
                }
            ),
            enabled,
            capabilities: Capabilities {
                browse: true,
                playback: true,
                settings: addon.has_settings,
                ..Capabilities::default()
            },
            sections: Vec::new(),
        };
        Self { host, info }
    }

    /// Ejecuta el addon y espera su lista. `answers` contesta por adelantado a
    /// los cuadros de texto que abra.
    pub(super) async fn list(&self, path: &str, quiet: bool, answers: &[&str]) -> Result<Listing> {
        if !self.owns(path) {
            return Err(VelaError::InvalidInput(
                "La carpeta no pertenece a este addon.".into(),
            ));
        }
        let mut run = self.host.start(Request {
            answers: answers
                .iter()
                .map(|&text| text.to_owned())
                .collect::<VecDeque<_>>(),
            quiet,
            ..Request::plugin(&self.info.id, path)
        })?;
        let mut guard = StopOnDrop(Some(run.stopper()));
        while let Some(message) = run.next().await {
            match message {
                RunMessage::Items { ok, items } => {
                    // El addon puede seguir trabajando tras entregar la lista.
                    guard.0 = None;
                    if items.is_empty() && run.dismissed() {
                        return Err(VelaError::Cancelled);
                    }
                    if !ok && items.is_empty() {
                        return Err(self.failed());
                    }
                    return Ok(Listing {
                        items: items
                            .into_iter()
                            .filter_map(|raw| media_item(&self.info.id, raw))
                            .collect(),
                        interactive: run.asked(),
                    });
                }
                RunMessage::Done { problem } => {
                    guard.0 = None;
                    if run.dismissed() {
                        return Err(VelaError::Cancelled);
                    }
                    if problem.is_some() {
                        return Err(self.failed());
                    }
                    // Una acción, no una carpeta: ha terminado sin lista.
                    return Ok(Listing {
                        items: Vec::new(),
                        interactive: true,
                    });
                }
                RunMessage::Resolved { .. } | RunMessage::Order(_) => {}
            }
        }
        guard.0 = None;
        Err(if run.dismissed() {
            VelaError::Cancelled
        } else {
            self.failed()
        })
    }

    fn failed(&self) -> VelaError {
        VelaError::Addon(format!(
            "{} no ha podido abrir esta sección. Puede que la web de origen no responda.",
            self.info.name
        ))
    }
}

#[async_trait]
impl MediaProvider for AddonProvider {
    fn info(&self) -> &ProviderInfo {
        &self.info
    }

    fn owns(&self, path: &str) -> bool {
        // Con la barra: `plugin://a/` no debe aceptar `plugin://ab/`.
        path.strip_prefix("plugin://")
            .and_then(|rest| rest.strip_prefix(self.info.id.as_str()))
            .is_some_and(|rest| rest.starts_with('/'))
    }

    async fn browse(&self, path: &str, quiet: bool) -> Result<Listing> {
        self.list(path, quiet, &[]).await
    }
}
