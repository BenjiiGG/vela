//! Registro en archivo, sin datos sensibles.
//!
//! Regla: las rutas `plugin://` y las URLs de los addons no se escriben nunca
//! enteras, porque pueden llevar tokens. `redact` deja solo el origen.

use std::path::Path;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::EnvFilter;

/// Hay que conservar el guardián: al soltarlo se vuelca lo pendiente.
pub fn init(folder: &Path) -> Option<WorkerGuard> {
    let appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("vela")
        .filename_suffix("log")
        .max_log_files(7)
        .build(folder)
        .ok()?;
    let (writer, guard) = tracing_appender::non_blocking(appender);
    let filter = EnvFilter::try_from_env("VELA_LOG")
        .unwrap_or_else(|_| EnvFilter::new("vela_lib=info,warn"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(writer)
        .with_ansi(false)
        .try_init()
        .ok()?;
    Some(guard)
}

/// `plugin://plugin.video.x/?secreto` → `plugin://plugin.video.x/…`
pub fn redact(path: &str) -> String {
    let Some((scheme, rest)) = path.split_once("://") else {
        return "<ruta local>".into();
    };
    let host = rest.split(['/', '?', '|']).next().unwrap_or_default();
    // Las URLs admiten `usuario:clave@servidor`.
    let host = host.rsplit('@').next().unwrap_or_default();
    format!("{scheme}://{host}/…")
}

#[cfg(test)]
mod tests {
    use super::redact;

    #[test]
    fn hides_everything_after_the_origin() {
        assert_eq!(
            redact("plugin://plugin.video.x/?token=1"),
            "plugin://plugin.video.x/…"
        );
        assert_eq!(redact("https://u:p@host.es/a?k=1"), "https://host.es/…");
        assert_eq!(redact("C:\\Users\\yo\\v.mkv"), "<ruta local>");
    }
}
