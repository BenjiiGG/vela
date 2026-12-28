//! Imágenes de los addons, con caché en disco.
//!
//! La interfaz las pide por el protocolo `vimg`. Así nunca carga contenido
//! remoto directamente y todo pasa por estas comprobaciones.

use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock};
use std::time::{Duration, SystemTime};

use percent_encoding::percent_decode_str;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, REFERER, USER_AGENT};
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;

use crate::addons::web::is_public;
use crate::errors::{Result, VelaError};

const MAX_BYTES: usize = 15 * 1024 * 1024;
const MAX_DOWNLOADS: usize = 8;

#[derive(Debug)]
pub struct Image {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
}

/// `image://<codificado>/`, como las nombra Kodi → ruta original. Las que genera
/// al vuelo (`image://video@...`) no tienen un archivo detrás.
pub fn unwrap_kodi_url(raw: &str) -> Option<String> {
    let Some(inner) = raw.strip_prefix("image://") else {
        return (!raw.is_empty()).then(|| raw.to_owned());
    };
    let inner = inner.split_once('/').map_or(inner, |(path, _)| path);
    if inner.contains('@') {
        return None;
    }
    let decoded = percent_decode_str(inner).decode_utf8().ok()?;
    (!decoded.is_empty()).then(|| decoded.into_owned())
}

/// Tipo real según los primeros bytes. No se confía en lo que diga el servidor.
fn sniff(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0xFF, 0xD8, 0xFF, ..] => Some("image/jpeg"),
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("image/webp"),
        [
            _,
            _,
            _,
            _,
            b'f',
            b't',
            b'y',
            b'p',
            b'a',
            b'v',
            b'i',
            b'f',
            ..,
        ] => Some("image/avif"),
        [b'B', b'M', ..] => Some("image/bmp"),
        _ => None,
    }
}

/// Los addons pueden añadir cabeceras tras una barra: `https://...|Referer=...`.
fn split_headers(source: &str) -> (&str, HeaderMap) {
    let mut headers = HeaderMap::new();
    let Some((url, options)) = source.split_once('|') else {
        return (source, headers);
    };
    for (name, value) in options.split('&').filter_map(|pair| pair.split_once('=')) {
        let name: Option<HeaderName> = match name.to_ascii_lowercase().as_str() {
            "user-agent" => Some(USER_AGENT),
            "referer" => Some(REFERER),
            _ => None,
        };
        let value = percent_decode_str(value)
            .decode_utf8()
            .ok()
            .and_then(|value| HeaderValue::from_str(&value).ok());
        if let (Some(name), Some(value)) = (name, value) {
            headers.insert(name, value);
        }
    }
    (url, headers)
}

#[derive(Clone)]
pub struct ImageService {
    folder: PathBuf,
    http: reqwest::Client,
    downloads: Arc<Semaphore>,
    /// Carpetas de las que se pueden leer imágenes locales.
    allowed: Arc<RwLock<Vec<PathBuf>>>,
}

impl ImageService {
    pub fn new(folder: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&folder)?;
        let redirects = reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() > 5 || !is_public(attempt.url()) {
                attempt.stop()
            } else {
                attempt.follow()
            }
        });
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(6))
            .timeout(Duration::from_secs(20))
            .redirect(redirects)
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
            .build()?;
        Ok(Self {
            folder,
            http,
            downloads: Arc::new(Semaphore::new(MAX_DOWNLOADS)),
            allowed: Arc::default(),
        })
    }

    pub fn allow_folders(&self, folders: impl IntoIterator<Item = PathBuf>) {
        *self.allowed.write().unwrap_or_else(PoisonError::into_inner) = folders
            .into_iter()
            .filter_map(|folder| folder.canonicalize().ok())
            .collect();
    }

    pub async fn load(&self, source: &str) -> Result<Image> {
        if source.starts_with("http://") || source.starts_with("https://") {
            self.remote(source).await
        } else {
            self.local(source).await
        }
    }

    async fn local(&self, source: &str) -> Result<Image> {
        let path = tokio::fs::canonicalize(source).await?;
        let allowed = self
            .allowed
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .any(|folder| path.starts_with(folder));
        if !allowed {
            return Err(VelaError::InvalidInput(
                "Imagen fuera de las carpetas de los addons.".into(),
            ));
        }
        let size = tokio::fs::metadata(&path).await?.len();
        if size > MAX_BYTES as u64 {
            return Err(too_big());
        }
        into_image(tokio::fs::read(&path).await?)
    }

    async fn remote(&self, source: &str) -> Result<Image> {
        let file = self.folder.join(cache_name(source));
        if let Ok(bytes) = tokio::fs::read(&file).await {
            touch(&file);
            return into_image(bytes);
        }
        let (url, headers) = split_headers(source);
        let url = reqwest::Url::parse(url)
            .ok()
            .filter(is_public)
            .ok_or_else(|| VelaError::InvalidInput("Dirección de imagen no permitida.".into()))?;
        let _slot = self
            .downloads
            .acquire()
            .await
            .map_err(|_| VelaError::Cancelled)?;
        let mut response = self
            .http
            .get(url)
            .headers(headers)
            .send()
            .await?
            .error_for_status()?;
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            if bytes.len() + chunk.len() > MAX_BYTES {
                return Err(too_big());
            }
            bytes.extend_from_slice(&chunk);
        }
        let image = into_image(bytes)?;
        // Escribir y renombrar evita dejar a la vista un archivo a medias.
        let partial = file.with_extension(format!("{:?}.tmp", std::thread::current().id()));
        if tokio::fs::write(&partial, &image.bytes).await.is_ok() {
            tokio::fs::rename(&partial, &file).await.ok();
        }
        Ok(image)
    }

    fn files(&self) -> Vec<(PathBuf, u64, SystemTime)> {
        std::fs::read_dir(&self.folder)
            .into_iter()
            .flatten()
            .filter_map(|entry| {
                let entry = entry.ok()?;
                let metadata = entry.metadata().ok()?;
                metadata.is_file().then(|| {
                    (
                        entry.path(),
                        metadata.len(),
                        metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                    )
                })
            })
            .collect()
    }

    /// Borra las imágenes menos usadas hasta caber en `limit` bytes.
    /// Con `0` vacía la caché. Bloquea: llamar desde `spawn_blocking`.
    pub fn trim(&self, limit: u64) -> u64 {
        let mut files = self.files();
        let mut total: u64 = files.iter().map(|(_, size, _)| size).sum();
        files.sort_by_key(|(_, _, used)| *used);
        for (path, size, _) in files {
            if total <= limit {
                break;
            }
            if std::fs::remove_file(path).is_ok() {
                total -= size;
            }
        }
        total
    }

    pub fn size(&self) -> u64 {
        self.files().iter().map(|(_, size, _)| size).sum()
    }
}

fn too_big() -> VelaError {
    VelaError::Http("la imagen es demasiado grande".into())
}

fn into_image(bytes: Vec<u8>) -> Result<Image> {
    match sniff(&bytes) {
        Some(mime) => Ok(Image { bytes, mime }),
        None => Err(VelaError::Decode("el archivo no es una imagen".into())),
    }
}

fn cache_name(source: &str) -> String {
    Sha256::digest(source.as_bytes())
        .iter()
        .take(16)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// La fecha de modificación hace de "último uso" para la política LRU.
fn touch(path: &Path) {
    if let Ok(file) = std::fs::File::options().append(true).open(path) {
        file.set_modified(SystemTime::now()).ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 1, 2, 3, 4];

    #[test]
    fn unwraps_kodi_image_urls() {
        assert_eq!(
            unwrap_kodi_url("image://https%3a%2f%2fa.es%2fb%20c.jpg/").as_deref(),
            Some("https://a.es/b c.jpg")
        );
        assert_eq!(unwrap_kodi_url("image://video@D%3a%5cx.mkv/"), None);
        assert_eq!(unwrap_kodi_url(""), None);
        assert_eq!(
            unwrap_kodi_url("https://a.es/b.jpg").as_deref(),
            Some("https://a.es/b.jpg")
        );
    }

    #[test]
    fn blocks_local_network_targets() {
        let public = |url: &str| reqwest::Url::parse(url).is_ok_and(|url| is_public(&url));
        assert!(public("https://image.tmdb.org/t/p/w500/a.jpg"));
        for url in [
            "http://127.0.0.1/a.png",
            "http://192.168.1.1/a.png",
            "http://[::1]/a.png",
            "http://[::ffff:127.0.0.1]/a.png",
            "http://localhost:8080/a.png",
            "file:///C:/a.png",
        ] {
            assert!(!public(url), "{url}");
        }
    }

    #[test]
    fn keeps_only_harmless_headers() {
        let (url, headers) =
            split_headers("https://a.es/x.jpg|Referer=https%3A%2F%2Fa.es&Cookie=1");
        assert_eq!(url, "https://a.es/x.jpg");
        assert_eq!(headers.len(), 1);
        assert_eq!(headers[REFERER], "https://a.es");
    }

    #[tokio::test]
    async fn local_images_must_be_inside_the_allowed_folders() -> Result<()> {
        let root = tempfile::tempdir()?;
        let (kodi, outside) = (root.path().join("kodi"), root.path().join("fuera.png"));
        std::fs::create_dir(&kodi)?;
        std::fs::write(kodi.join("icono.png"), PNG)?;
        std::fs::write(kodi.join("texto.png"), "hola")?;
        std::fs::write(&outside, PNG)?;
        let service = ImageService::new(root.path().join("cache"))?;
        service.allow_folders([kodi.clone()]);
        let load = async |path: PathBuf| service.load(&path.to_string_lossy()).await;
        assert_eq!(load(kodi.join("icono.png")).await?.mime, "image/png");
        assert!(load(kodi.join("texto.png")).await.is_err());
        assert!(load(outside).await.is_err());
        assert!(load(kodi.join("..").join("fuera.png")).await.is_err());
        Ok(())
    }

    #[test]
    fn trim_removes_the_least_recently_used() -> Result<()> {
        let root = tempfile::tempdir()?;
        let service = ImageService::new(root.path().to_owned())?;
        for (name, age) in [("vieja", 300), ("media", 200), ("nueva", 100)] {
            let path = root.path().join(name);
            std::fs::write(&path, [0; 10])?;
            std::fs::File::options()
                .append(true)
                .open(&path)?
                .set_modified(SystemTime::now() - Duration::from_secs(age))?;
        }
        assert_eq!(service.trim(20), 20);
        assert!(!root.path().join("vieja").exists());
        assert!(root.path().join("nueva").exists());
        assert_eq!(service.trim(0), 0);
        Ok(())
    }
}
