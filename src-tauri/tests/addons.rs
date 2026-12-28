//! Pruebas del núcleo con addons de verdad: el Python que lleva VELA ejecuta el
//! addon de `fixtures`. Solo el reproductor es de mentira.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::broadcast;
use vela_lib::addons::web::Addresses;
use vela_lib::addons::{Dialog, Runtime};
use vela_lib::config::Settings;
use vela_lib::database::Database;
use vela_lib::errors::{Result, VelaError};
use vela_lib::models::{MediaItem, MediaKind, PlayMode, PlaybackStatus};
use vela_lib::playback::{Command, End, EngineEvent, PlaybackEngine, Snapshot, Source};
use vela_lib::services::core::{Core, UiEvent};

const ID: &str = "plugin.video.fixture";
const ROOT: &str = "plugin://plugin.video.fixture/";
const LIMIT: Duration = Duration::from_secs(20);

struct FakeEngine {
    loads: Mutex<Vec<Source>>,
    commands: Mutex<Vec<Command>>,
    snapshot: Mutex<Snapshot>,
    events: broadcast::Sender<EngineEvent>,
    count: AtomicU64,
}

impl FakeEngine {
    fn emit(&self, event: EngineEvent) {
        self.events.send(event).unwrap();
    }

    fn at(&self, position: f64, duration: f64) {
        *self.snapshot.lock().unwrap() = Snapshot {
            position,
            duration,
            can_seek: true,
            volume: 80,
            ..Snapshot::default()
        };
        self.emit(EngineEvent::Changed);
    }
}

impl PlaybackEngine for FakeEngine {
    fn load(&self, source: &Source, _: bool) -> Result<u64> {
        self.loads.lock().unwrap().push(source.clone());
        Ok(self.count.fetch_add(1, Ordering::SeqCst) + 1)
    }
    fn command(&self, command: Command) -> Result<()> {
        self.commands.lock().unwrap().push(command);
        Ok(())
    }
    fn add_subtitles(&self, _: &str) -> Result<()> {
        Ok(())
    }
    fn snapshot(&self) -> Snapshot {
        self.snapshot.lock().unwrap().clone()
    }
    fn events(&self) -> broadcast::Receiver<EngineEvent> {
        self.events.subscribe()
    }
    fn shutdown(&self) {}
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

struct Bench {
    core: Arc<Core>,
    engine: Arc<FakeEngine>,
    events: broadcast::Receiver<UiEvent>,
    folder: TempDir,
}

impl Bench {
    fn home(folder: &Path) -> PathBuf {
        folder.join("home")
    }

    fn start() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let project = Path::new(env!("CARGO_MANIFEST_DIR"));
        copy(
            &project.join("tests/fixtures/addons"),
            &Self::home(folder.path()).join("addons"),
        );
        Self::open(folder)
    }

    fn open(folder: TempDir) -> Self {
        let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let engine = Arc::new(FakeEngine {
            loads: Mutex::default(),
            commands: Mutex::default(),
            snapshot: Mutex::default(),
            events: broadcast::Sender::new(64),
            count: AtomicU64::new(0),
        });
        let core = Core::start(
            Database::open(&folder.path().join("vela.db")).unwrap(),
            &folder.path().join("cache"),
            Runtime {
                python: project.join("runtime/python/python.exe"),
                script: project.join("addon-host/host.py"),
                home: Self::home(folder.path()),
            },
            engine.clone(),
            Addresses::default(),
        )
        .unwrap();
        Self {
            events: core.events(),
            core,
            engine,
            folder,
        }
    }

    /// Líneas que ha apuntado el addon.
    fn notes(&self, name: &str) -> Vec<String> {
        let path = Self::home(self.folder.path())
            .join("userdata/addon_data")
            .join(ID)
            .join(format!("{name}.txt"));
        std::fs::read_to_string(path)
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn runs(&self, action: &str) -> usize {
        self.notes("runs")
            .iter()
            .filter(|run| *run == action)
            .count()
    }

    async fn wait_notes(&self, name: &str, expected: &[&str]) {
        let ready = async {
            while self.notes(name) != expected {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        if tokio::time::timeout(LIMIT, ready).await.is_err() {
            panic!("{name}: {:?}, se esperaba {expected:?}", self.notes(name));
        }
    }

    async fn until<T>(&mut self, mut wanted: impl FnMut(UiEvent) -> Option<T>) -> T {
        tokio::time::timeout(LIMIT, async {
            loop {
                if let Some(found) = wanted(self.events.recv().await.unwrap()) {
                    return found;
                }
            }
        })
        .await
        .expect("el aviso esperado no ha llegado")
    }

    async fn dialog(&mut self) -> Dialog {
        self.until(|event| match event {
            UiEvent::Dialog { dialog } => Some(dialog),
            _ => None,
        })
        .await
    }

    async fn status(&mut self, wanted: PlaybackStatus) {
        self.until(|event| match event {
            UiEvent::Playback { state } if state.status == wanted => Some(()),
            _ => None,
        })
        .await;
    }

    async fn loaded(&self, count: usize) -> Source {
        tokio::time::timeout(LIMIT, async {
            loop {
                if let Some(source) = self.engine.loads.lock().unwrap().get(count - 1) {
                    return source.clone();
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("no se ha cargado el vídeo")
    }
}

fn video(action: &str) -> MediaItem {
    serde_json::from_value(json!({
        "id": action, "providerId": ID, "kind": "movie", "title": "Sintel",
        "path": format!("{ROOT}?{action}"), "playMode": "open",
    }))
    .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn discovers_and_browses_addons() {
    let bench = Bench::start();
    let providers = bench.core.providers();
    assert_eq!(providers.len(), 1);
    assert_eq!(providers[0].name, "Prueba");
    assert!(providers[0].capabilities.settings && !providers[0].capabilities.search);

    let page = bench.core.browse(ID, ROOT, false, None).await.unwrap();
    assert!(!page.interactive && !page.stale);
    assert_eq!(page.items[0].title, "Lenta");
    assert_eq!(page.items[0].kind, MediaKind::Folder);
    assert_eq!(page.items[1].kind, MediaKind::Movie);
    assert_eq!(page.items[1].play_mode, PlayMode::Open);
    assert_eq!(page.items[1].year, Some(2010));

    let other = "plugin://plugin.video.otro/";
    assert!(bench.core.browse(ID, other, false, None).await.is_err());
    let settings = Settings {
        disabled_providers: vec![ID.into()],
        ..Settings::default()
    };
    bench.core.update_settings(settings).await.unwrap();
    assert!(bench.core.browse(ID, ROOT, false, None).await.is_err());
    bench.core.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn cached_folders_are_instant_and_refresh_behind() {
    let mut bench = Bench::start();
    bench.core.browse(ID, ROOT, false, None).await.unwrap();
    bench.core.browse(ID, ROOT, false, None).await.unwrap();
    assert_eq!(bench.runs(""), 1);

    let mut settings = Settings::default();
    settings.performance.directory_ttl_minutes = 0;
    bench.core.update_settings(settings).await.unwrap();
    tokio::time::sleep(Duration::from_millis(5)).await;
    let page = bench.core.browse(ID, ROOT, false, None).await.unwrap();
    assert!(page.stale);
    bench
        .until(|event| matches!(event, UiEvent::DirectoryUpdated { .. }).then_some(()))
        .await;
    assert_eq!(bench.runs(""), 2);
    bench.core.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn simultaneous_requests_share_one_run_and_abandoned_ones_stop() {
    let bench = Bench::start();
    let path = format!("{ROOT}?slow");
    let (one, two) = tokio::join!(
        bench.core.browse(ID, &path, true, None),
        bench.core.browse(ID, &path, true, None),
    );
    assert_eq!(one.unwrap().items.len(), two.unwrap().items.len());
    assert_eq!(bench.runs("slow"), 1);

    let forever = format!("{ROOT}?forever");
    let request = bench
        .core
        .browse(ID, &forever, true, Some("petición".into()));
    let cancel = async {
        while bench.runs("forever") == 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        bench.core.cancel_request("petición");
    };
    let (result, ()) = tokio::join!(request, cancel);
    assert!(matches!(result, Err(VelaError::Cancelled)));
    bench.wait_notes("aborted", &[""]).await;
    bench.core.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn questions_reach_the_user_and_are_not_repeated() {
    let mut bench = Bench::start();
    let path = format!("{ROOT}?ask");
    let core = bench.core.clone();
    let ask = |refresh| {
        let (core, path) = (core.clone(), path.clone());
        tokio::spawn(async move { core.browse(ID, &path, refresh, None).await })
    };
    let request = ask(false);
    let dialog = bench.dialog().await;
    assert_eq!(
        (dialog.kind.as_str(), &dialog.details["title"]),
        ("input", &json!("Buscar"))
    );
    assert_eq!(core.host.dialogs().len(), 1);
    core.host.answer(dialog.id, &json!("camión"));
    let page = request.await.unwrap().unwrap();
    assert!(page.interactive);
    assert_eq!(page.items[0].title, "Resultado de camión");

    // Volver atrás no pregunta otra vez; entrar de nuevo, sí.
    assert_eq!(ask(false).await.unwrap().unwrap().items.len(), 1);
    assert_eq!(bench.runs("ask"), 1);
    let request = ask(true);
    let dialog = bench.dialog().await;
    core.host.answer(dialog.id, &Value::Null);
    assert!(matches!(request.await.unwrap(), Err(VelaError::Cancelled)));
    assert!(
        core.database
            .cached_directory(&path)
            .await
            .unwrap()
            .is_none()
    );
    core.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn progress_can_be_cancelled_and_failures_are_explained() {
    let mut bench = Bench::start();
    let (core, path) = (bench.core.clone(), format!("{ROOT}?progress"));
    let request = tokio::spawn(async move { core.browse(ID, &path, false, None).await });
    let id = bench
        .until(|event| match event {
            UiEvent::Progress { id, title, .. } if title == "Buscando" => Some(id),
            _ => None,
        })
        .await;
    bench.core.host.cancel_progress(id);
    assert_eq!(request.await.unwrap().unwrap().items[0].title, "Cancelado");

    let crash = format!("{ROOT}?crash");
    let error = bench
        .core
        .browse(ID, &crash, false, None)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "addon");
    assert!(!error.to_string().contains("secreto"));
    bench.core.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn plays_resumes_and_saves_progress() {
    let mut bench = Bench::start();
    let playback = bench.core.playback.clone();
    playback
        .play(video("play"), None, Some(65.0))
        .await
        .unwrap();
    let source = bench.loaded(1).await;
    assert_eq!(source.url, "https://video.example/sintel.mp4");
    assert_eq!(source.headers, [("User-Agent".into(), "Prueba".into())]);
    assert_eq!(source.start, Some(65.0));

    tokio::time::sleep(Duration::from_millis(50)).await;
    bench.engine.emit(EngineEvent::Started(1));
    bench.status(PlaybackStatus::Playing).await;
    bench.engine.at(400.0, 888.0);
    bench
        .until(|event| match event {
            UiEvent::Playback { state } if state.position == 400.0 => Some(()),
            _ => None,
        })
        .await;
    bench.engine.emit(EngineEvent::Finished {
        load: 1,
        end: End::Stopped,
    });
    bench
        .until(|event| matches!(event, UiEvent::PlaybackFinished).then_some(()))
        .await;
    let history = bench.core.database.history().await.unwrap();
    assert_eq!((history.len(), history[0].position), (1, 400.0));
    assert!(!history[0].watched);

    // El final de un vídeo anterior no afecta al que se está preparando.
    playback.play(video("play"), None, None).await.unwrap();
    bench.engine.emit(EngineEvent::Finished {
        load: 1,
        end: End::Failed("viejo".into()),
    });
    bench.loaded(2).await;
    assert_eq!(playback.state().error, None);
    bench.core.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn follows_one_addon_to_another_and_explains_failures() {
    let mut bench = Bench::start();
    let playback = bench.core.playback.clone();
    playback.play(video("chain"), None, None).await.unwrap();
    assert!(bench.loaded(1).await.url.ends_with("sintel.mp4"));

    // Alfa acaba y es un hilo suyo el que pide el vídeo más tarde.
    let source = MediaItem {
        play_mode: PlayMode::RunPlugin,
        ..video("late")
    };
    playback.play(source, None, None).await.unwrap();
    assert!(bench.loaded(2).await.url.ends_with("sintel.mp4"));
    assert_eq!(playback.state().item.unwrap().title, video("late").title);

    for action in ["nothing", "crash"] {
        playback.play(video(action), None, None).await.unwrap();
        let message = bench
            .until(|event| match event {
                UiEvent::Playback { state } => state.error,
                _ => None,
            })
            .await;
        assert!(message.contains("otra fuente"), "{message}");
    }

    // Una acción no tiene por qué dar un vídeo, pero no puede acabar en silencio.
    for (action, explained) in [("done", true), ("nothing", false)] {
        let action = MediaItem {
            play_mode: PlayMode::RunPlugin,
            ..video(action)
        };
        playback.play(action, None, None).await.unwrap();
        bench.status(PlaybackStatus::Idle).await;
        assert_eq!(playback.state().error.is_none(), explained);
    }

    playback.play(video("forever"), None, None).await.unwrap();
    while bench.runs("forever") == 0 {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    playback.cancel().await.unwrap();
    assert_eq!(playback.state().status, PlaybackStatus::Idle);
    bench.wait_notes("aborted", &[""]).await;
    bench.core.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn addons_follow_their_video_and_can_ask_at_the_end() {
    let mut bench = Bench::start();
    let playback = bench.core.playback.clone();
    playback.play(video("watch"), None, None).await.unwrap();
    bench.loaded(1).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    bench.engine.emit(EngineEvent::Started(1));
    bench.wait_notes("watch", &["playing"]).await;
    bench.engine.emit(EngineEvent::Finished {
        load: 1,
        end: End::Stopped,
    });
    let dialog = bench.dialog().await;
    assert_eq!(dialog.details["text"], "¿Borrar?");
    bench.core.host.answer(dialog.id, &json!(1));
    bench.wait_notes("watch", &["playing", "delete"]).await;
    bench.core.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn addon_settings_are_a_form() {
    let mut bench = Bench::start();
    bench.core.open_addon_settings(ID).unwrap();
    let dialog = bench.dialog().await;
    assert_eq!(dialog.kind, "form");
    assert_eq!(
        dialog.details["fields"][1]["options"],
        json!(["Alta", "Baja"])
    );
    bench.core.host.answer(
        dialog.id,
        &json!({ "action": "ok", "values": { "user": "vela", "quality": 1, "adult": true, "x": 1 } }),
    );
    let file = Bench::home(bench.folder.path())
        .join("userdata/addon_data")
        .join(ID)
        .join("settings.xml");
    tokio::time::timeout(LIMIT, async {
        loop {
            let xml = std::fs::read_to_string(&file).unwrap_or_default();
            if xml.contains(r#"id="user">vela<"#)
                && xml.contains(r#"id="quality">1<"#)
                && xml.contains(r#"id="adult">true<"#)
            {
                assert!(!xml.contains(r#"id="x""#));
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("los ajustes no se han guardado");
    bench.core.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn imports_from_kodi_and_keeps_services_running() {
    let folder = tempfile::tempdir().unwrap();
    let kodi = folder.path().join("Kodi");
    copy(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/addons"),
        &kodi.join("addons"),
    );
    let bench = Bench::open(folder);
    assert!(bench.core.providers().is_empty());
    // La interfaz solo puede elegir instalaciones de Kodi detectadas.
    assert!(bench.core.import_addons(&kodi).await.is_err());

    assert_eq!(bench.core.import_from(&kodi).await.unwrap(), [ID]);
    assert_eq!(bench.core.providers().len(), 1);
    bench.wait_notes("service", &["start"]).await;
    bench.core.import_from(&kodi).await.unwrap();
    bench
        .wait_notes("service", &["start", "stop", "start"])
        .await;
    bench.core.close().await;
    bench
        .wait_notes("service", &["start", "stop", "start", "stop"])
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn lists_and_pins_survive_reopening() {
    let bench = Bench::start();
    let item = video("play");
    let database = &bench.core.database;
    database.set_in_my_list(item.clone(), true).await.unwrap();
    database.remember_search("Sintel".into()).await.unwrap();
    bench.core.close().await;
    let Bench { core, folder, .. } = bench;
    drop(core);
    let bench = Bench::open(folder);
    assert_eq!(bench.core.database.my_list().await.unwrap(), [item]);
    assert_eq!(bench.core.database.searches().await.unwrap(), ["Sintel"]);
    bench.core.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn home_starts_with_the_lists_of_the_imported_addons() {
    let folder = tempfile::tempdir().unwrap();
    let kodi = folder.path().join("Kodi");
    let addon = kodi.join("addons/plugin.video.alfa");
    std::fs::create_dir_all(&addon).unwrap();
    std::fs::write(
        addon.join("addon.xml"),
        r#"<addon id="plugin.video.alfa" name="Alfa" version="1">
            <extension point="xbmc.python.pluginsource" library="default.py"><provides>video</provides></extension></addon>"#,
    )
    .unwrap();
    std::fs::write(addon.join("default.py"), "").unwrap();
    let bench = Bench::open(folder);

    assert_eq!(
        bench.core.import_from(&kodi).await.unwrap(),
        ["plugin.video.alfa"]
    );
    let pins = bench.core.database.pins().await.unwrap();
    assert_eq!(pins.len(), 6);
    assert_eq!(pins[0].title, "Películas populares");

    // Quitar una fila es decisión del usuario: otra copia no la devuelve.
    bench
        .core
        .database
        .replace_pins(pins[..2].to_vec())
        .await
        .unwrap();
    bench.core.import_from(&kodi).await.unwrap();
    assert_eq!(bench.core.database.pins().await.unwrap().len(), 2);
    bench.core.close().await;
}
