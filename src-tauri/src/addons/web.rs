//! Descargas de addons: solo HTTPS, solo a servidores públicos y con límite.

use std::net::IpAddr;
use std::path::Path;
use std::time::Duration;

use reqwest::{Response, StatusCode, Url};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use crate::errors::{Result, VelaError};

/// Dónde está cada servicio. Las pruebas ponen uno suyo.
#[derive(Debug, Clone)]
pub struct Addresses {
    /// Repositorio oficial de Kodi.
    pub kodi: String,
    pub github_api: String,
    /// Archivos sueltos de los proyectos de GitHub.
    pub github_files: String,
    /// Correcciones de Alfa entre versiones.
    pub alfa_fixes: String,
    /// Permite conexiones al propio equipo.
    pub local: bool,
}

impl Default for Addresses {
    fn default() -> Self {
        Self {
            kodi: "https://mirrors.kodi.tv/addons/omega".into(),
            github_api: "https://api.github.com".into(),
            github_files: "https://raw.githubusercontent.com".into(),
            alfa_fixes: "https://extra.alfa-addon.com/addon_updates".into(),
            local: false,
        }
    }
}

#[derive(Clone)]
pub struct Web {
    http: reqwest::Client,
    pub addresses: Addresses,
}

/// Lo que se ha bajado a un archivo.
pub struct Saved {
    pub bytes: u64,
    pub sha256: String,
}

/// Nadie debe poder usar VELA para llamar a servicios de la red local.
pub fn is_public(url: &Url) -> bool {
    if !matches!(url.scheme(), "http" | "https") {
        return false;
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    match host.trim_matches(['[', ']']).parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => {
            !(ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_unspecified())
        }
        Ok(IpAddr::V6(ip)) => {
            !(ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_unique_local()
                || ip.is_unicast_link_local()
                || ip.to_ipv4_mapped().is_some())
        }
        Err(_) => !host.eq_ignore_ascii_case("localhost") && !host.ends_with(".localhost"),
    }
}

fn is_allowed(url: &Url, local: bool) -> bool {
    (url.scheme() == "https" && is_public(url)) || (local && url.host_str() == Some("127.0.0.1"))
}

fn host(url: &Url) -> &str {
    url.host_str().unwrap_or("el servidor")
}

fn too_big(url: &Url) -> VelaError {
    VelaError::Decode(format!("{} envía más datos de lo razonable", host(url)))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

impl Web {
    pub fn new(addresses: Addresses) -> Result<Self> {
        let local = addresses.local;
        let redirects = reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() > 5 || !is_allowed(attempt.url(), local) {
                attempt.stop()
            } else {
                attempt.follow()
            }
        });
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(Duration::from_secs(30))
            .redirect(redirects)
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
            .build()?;
        Ok(Self { http, addresses })
    }

    /// Comprueba una dirección antes de guardarla o usarla.
    pub fn check(&self, address: &str) -> Result<Url> {
        let url = Url::parse(address)
            .map_err(|_| VelaError::InvalidInput("Esa dirección no es válida.".into()))?;
        if is_allowed(&url, self.addresses.local) {
            return Ok(url);
        }
        if !matches!(url.scheme(), "http" | "https") {
            return Err(VelaError::InvalidInput(
                "La dirección tiene que empezar por https://.".into(),
            ));
        }
        Err(VelaError::Unsupported(if is_public(&url) {
            format!("{} no ofrece una conexión segura (https).", host(&url))
        } else {
            "Esa dirección es de este equipo o de la red local.".into()
        }))
    }

    /// `None` si no existe.
    async fn open(&self, address: &str) -> Result<Option<(Url, Response)>> {
        let url = self.check(address)?;
        let response = self.http.get(url.clone()).send().await.map_err(|error| {
            tracing::warn!(host = host(&url), error = %error.without_url(), "sin respuesta");
            VelaError::Http(format!("{} no responde.", host(&url)))
        })?;
        match response.status() {
            StatusCode::NOT_FOUND => Ok(None),
            status if status.is_success() => Ok(Some((url, response))),
            status => Err(VelaError::Http(format!(
                "{} ha respondido {}.",
                host(&url),
                status.as_u16()
            ))),
        }
    }

    pub async fn find(&self, address: &str, limit: usize) -> Result<Option<Vec<u8>>> {
        let Some((url, mut response)) = self.open(address).await? else {
            return Ok(None);
        };
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            if bytes.len() + chunk.len() > limit {
                return Err(too_big(&url));
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(Some(bytes))
    }

    pub async fn get(&self, address: &str, limit: usize) -> Result<Vec<u8>> {
        let found = self.find(address, limit).await?;
        found.ok_or_else(|| {
            let host = Url::parse(address)
                .ok()
                .map(|url| host(&url).to_owned())
                .unwrap_or_default();
            VelaError::Http(format!("{host} ya no tiene ese archivo."))
        })
    }

    /// `progress` recibe la fracción descargada, si se conoce el tamaño.
    pub async fn save(
        &self,
        address: &str,
        file: &Path,
        limit: u64,
        progress: &(dyn Fn(f32) + Send + Sync),
    ) -> Result<Saved> {
        let (url, mut response) = self
            .open(address)
            .await?
            .ok_or_else(|| VelaError::Http("El paquete ya no está en el servidor.".into()))?;
        let total = response.content_length();
        let mut output = tokio::fs::File::create(file).await?;
        let mut hash = Sha256::new();
        let mut bytes = 0u64;
        while let Some(chunk) = response.chunk().await? {
            bytes += chunk.len() as u64;
            if bytes > limit {
                return Err(too_big(&url));
            }
            hash.update(&chunk);
            output.write_all(&chunk).await?;
            if let Some(total) = total.filter(|total| *total > 0) {
                #[allow(clippy::cast_precision_loss)]
                progress((bytes as f32 / total as f32).min(1.0));
            }
        }
        output.flush().await?;
        if total.is_some_and(|total| total != bytes) {
            return Err(VelaError::Http("La descarga se ha cortado.".into()));
        }
        Ok(Saved {
            bytes,
            sha256: hex(&hash.finalize()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_secure_and_public_addresses() -> Result<()> {
        let web = Web::new(Addresses::default())?;
        assert!(web.check("https://example.org/a.zip").is_ok());
        for address in [
            "http://example.org/a.zip",
            "https://127.0.0.1/a",
            "http://127.0.0.1:61234/addons.xml",
            "https://192.168.1.1/a",
            "https://localhost/a",
            "file:///C:/Windows/win.ini",
            "nada",
        ] {
            assert!(web.check(address).is_err(), "{address}");
        }
        Ok(())
    }
}
