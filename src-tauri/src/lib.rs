//! VELA: centro multimedia que ejecuta addons de Kodi sin Kodi.

pub mod addons;
pub mod commands;
pub mod config;
pub mod database;
pub mod diagnostics;
pub mod errors;
pub mod models;
pub mod playback;
pub mod providers;
pub mod services;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use percent_encoding::percent_decode_str;
use tauri::http::{Response, StatusCode, header};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WebviewWindow, WindowEvent};

use addons::Runtime;
use addons::web::Addresses;
use database::Database;
use playback::{MpvEngine, surface};
use services::core::{Core, UiEvent};

const MAIN: &str = "main";
const EVENT: &str = "vela";
/// Entre una búsqueda de versiones nuevas y la siguiente, si VELA sigue abierta.
const UPDATE_PAUSE: Duration = Duration::from_secs(12 * 60 * 60);

fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(MAIN)
}

fn focus(app: &AppHandle) {
    if let Some(window) = main_window(app) {
        window.unminimize().ok();
        window.show().ok();
        window.set_focus().ok();
    }
}

/// Reenvía a la interfaz lo que ocurre en el núcleo.
async fn forward_events(app: AppHandle, core: Arc<Core>) {
    use tokio::sync::broadcast::error::RecvError;
    let mut events = core.events();
    // La pantalla completa la ha puesto VELA para el vídeo.
    let mut entered = false;
    loop {
        match events.recv().await {
            Ok(event) => {
                match &event {
                    UiEvent::PlaybackStarted if core.settings().playback.fullscreen => {
                        if let Some(window) = main_window(&app)
                            && !window.is_fullscreen().unwrap_or(true)
                        {
                            entered = window.set_fullscreen(true).is_ok();
                        }
                    }
                    UiEvent::PlaybackFinished if std::mem::take(&mut entered) => {
                        if let Some(window) = main_window(&app) {
                            window.set_fullscreen(false).ok();
                        }
                    }
                    _ => {}
                }
                app.emit_to(MAIN, EVENT, event).ok();
            }
            Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => return,
        }
    }
}

async fn image_response(core: Arc<Core>, path: String) -> Response<Vec<u8>> {
    let source = percent_decode_str(path.trim_start_matches('/'))
        .decode_utf8_lossy()
        .into_owned();
    let response = match core.images.load(&source).await {
        Ok(image) => Response::builder()
            .header(header::CONTENT_TYPE, image.mime)
            .header(header::CACHE_CONTROL, "private, max-age=86400")
            .header("X-Content-Type-Options", "nosniff")
            .body(image.bytes),
        Err(error) => {
            tracing::debug!(source = diagnostics::redact(&source), %error, "imagen no disponible");
            Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(Vec::new())
        }
    };
    response.unwrap_or_default()
}

/// Lo que se instala junto al programa. Al desarrollar, sale del proyecto.
fn installed(app: &AppHandle, bundled: &str, project: &str) -> PathBuf {
    let bundled = app
        .path()
        .resource_dir()
        .map(|folder| folder.join(bundled))
        .unwrap_or_default();
    // `env!` dejaría en el programa publicado la carpeta de quien lo compila.
    #[cfg(debug_assertions)]
    {
        let project = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join(project);
        if project.exists() {
            return project;
        }
    }
    #[cfg(not(debug_assertions))]
    let _ = project;
    bundled
}

pub fn run() -> tauri::Result<()> {
    let app = tauri::Builder::default()
        // Una segunda instancia solo trae la primera al frente.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| focus(app)))
        .register_asynchronous_uri_scheme_protocol("vimg", |context, request, responder| {
            let core = context.app_handle().try_state::<Arc<Core>>();
            let Some(core) = core.map(|state| state.inner().clone()) else {
                return responder.respond(Response::<Vec<u8>>::default());
            };
            let path = request.uri().path().to_owned();
            tauri::async_runtime::spawn(async move {
                responder.respond(image_response(core, path).await);
            });
        })
        .setup(|app| {
            let paths = app.path();
            let (data, cache) = (paths.app_data_dir()?, paths.app_cache_dir()?);
            if let Some(guard) = diagnostics::init(&paths.app_log_dir()?) {
                app.manage(guard);
            }
            let handle = app.handle();
            let window = main_window(handle).ok_or("falta la ventana principal")?;
            #[cfg(windows)]
            let video = {
                let video = Arc::new(surface::VideoSurface::new(window.clone())?);
                let fitted = video.clone();
                window.on_window_event(move |event| {
                    if matches!(event, WindowEvent::Resized(_)) {
                        fitted.fit();
                    }
                });
                video
            };
            #[cfg(not(windows))]
            let video = Arc::new(surface::NoSurface);
            let library = installed(handle, "mpv/libmpv-2.dll", "runtime/mpv-dev/libmpv-2.dll");
            let runtime = Runtime {
                python: installed(handle, "python/python.exe", "runtime/python/python.exe"),
                script: installed(handle, "addon-host/host.py", "addon-host/host.py"),
                home: data.join("home"),
            };
            std::fs::create_dir_all(&data)?;
            let database = Database::open(&data.join("vela.db")).map_err(|e| e.to_string())?;
            let engine = Arc::new(MpvEngine::new(library, video));
            let core = tauri::async_runtime::block_on(async {
                Core::start(database, &cache, runtime, engine, Addresses::default())
            })
            .map_err(|error| error.to_string())?;
            app.manage(core.clone());
            if core.settings().general.start_fullscreen {
                window.set_fullscreen(true).ok();
            }
            tauri::async_runtime::spawn(forward_events(app.handle().clone(), core.clone()));
            tauri::async_runtime::spawn(async move {
                core.warm_up();
                // Cuando lo que el usuario esté abriendo ya no compite por la red.
                tokio::time::sleep(Duration::from_secs(15)).await;
                core.trim_images().await.ok();
                loop {
                    if core.settings().general.check_updates {
                        core.check_updates().await;
                    }
                    tokio::time::sleep(UPDATE_PAUSE).await;
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::settings_get,
            commands::settings_set,
            commands::providers_list,
            commands::addon_settings,
            commands::import_sources,
            commands::import_addons,
            commands::addons_state,
            commands::addons_check,
            commands::addons_catalog,
            commands::addon_locate,
            commands::addon_open_file,
            commands::addon_install,
            commands::addon_update,
            commands::addon_restore,
            commands::addon_remove,
            commands::dialogs_list,
            commands::dialog_answer,
            commands::progress_cancel,
            commands::pick_path,
            commands::browse,
            commands::cancel_request,
            commands::search,
            commands::searches_list,
            commands::searches_remember,
            commands::searches_clear,
            commands::play,
            commands::playback_state,
            commands::playback_cancel,
            commands::playback_command,
            commands::my_list,
            commands::my_list_set,
            commands::history_list,
            commands::history_remove,
            commands::history_mark_watched,
            commands::pins_list,
            commands::pins_add,
            commands::pins_replace,
            commands::cache_clear,
            commands::diagnostics,
        ])
        .build(tauri::generate_context!())?;
    app.run(|app, event| {
        if matches!(event, RunEvent::Exit)
            && let Some(core) = app.try_state::<Arc<Core>>()
        {
            tauri::async_runtime::block_on(core.close());
        }
    });
    Ok(())
}
