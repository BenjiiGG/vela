//! Instalar, actualizar y quitar addons desde repositorios servidos por este
//! mismo equipo. Los addons los ejecuta el Python que lleva VELA.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::json;
use sha2::{Digest, Sha256};
use tempfile::TempDir;
use tokio::sync::broadcast;
use vela_lib::addons::Runtime;
use vela_lib::addons::web::{Addresses, hex};
use vela_lib::database::Database;
use vela_lib::errors::Result;
use vela_lib::playback::{Command, EngineEvent, PlaybackEngine, Snapshot, Source};
use vela_lib::services::core::Core;
use vela_lib::services::store::{AddonKind, AddonState};
use zip::write::SimpleFileOptions;

const ID: &str = "plugin.video.uno";
const DEPENDENCY: &str = "script.module.dos";

struct NoEngine(broadcast::Sender<EngineEvent>);

impl PlaybackEngine for NoEngine {
    fn load(&self, _: &Source, _: bool) -> Result<u64> {
        Ok(1)
    }
    fn command(&self, _: Command) -> Result<()> {
        Ok(())
    }
    fn add_subtitles(&self, _: &str) -> Result<()> {
        Ok(())
    }
    fn snapshot(&self) -> Snapshot {
        Snapshot::default()
    }
    fn events(&self) -> broadcast::Receiver<EngineEvent> {
        self.0.subscribe()
    }
    fn shutdown(&self) {}
}

type Files = Arc<Mutex<HashMap<String, Vec<u8>>>>;
/// Identificador, versión, `addon.xml` y los demás archivos.
type Published<'a> = (&'a str, &'a str, String, Vec<(&'a str, String)>);

/// Sirve lo que haya en `files`; lo demás, 404.
fn serve(files: Files) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
            let Some(Ok(first)) = lines.next() else {
                continue;
            };
            for line in lines.by_ref().map_while(std::result::Result::ok) {
                if line.is_empty() {
                    break;
                }
            }
            let path = first.split(' ').nth(1).unwrap_or("/").to_owned();
            let body = files.lock().unwrap().get(&path).cloned();
            let status = if body.is_some() {
                "200 OK"
            } else {
                "404 Not Found"
            };
            let body = body.unwrap_or_default();
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .ok();
            stream.write_all(&body).ok();
        }
    });
    base
}

fn zip(files: &[(String, String)]) -> Vec<u8> {
    let mut output = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, content) in files {
        output
            .start_file(name.as_str(), SimpleFileOptions::default())
            .unwrap();
        output.write_all(content.as_bytes()).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn video(id: &str, version: &str, requires: &str) -> String {
    format!(
        r#"<addon id="{id}" name="Uno" version="{version}" provider-name="Alguien"><requires><import addon="xbmc.python" version="3.0.0"/>{requires}</requires><extension point="xbmc.python.pluginsource" library="main.py"><provides>video</provides></extension><extension point="xbmc.addon.metadata"><summary lang="es">Prueba</summary></extension></addon>"#
    )
}

fn module(version: &str) -> String {
    format!(
        r#"<addon id="{DEPENDENCY}" name="Dos" version="{version}"><extension point="xbmc.python.module" library="lib"/></addon>"#
    )
}

/// Enseña qué versión se está ejecutando y qué módulo ha cargado.
fn main_py(version: &str) -> String {
    format!(
        "import sys, dos, xbmcgui, xbmcplugin\n\
         h = int(sys.argv[1])\n\
         xbmcplugin.addDirectoryItem(h, sys.argv[0] + 'x', xbmcgui.ListItem('{version} con ' + dos.V), True)\n\
         xbmcplugin.endOfDirectory(h)\n"
    )
}

fn open(folder: &Path, base: &str) -> Arc<Core> {
    let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    Core::start(
        Database::open(&folder.join("vela.db")).unwrap(),
        &folder.join("cache"),
        Runtime {
            python: project.join("runtime/python/python.exe"),
            script: project.join("addon-host/host.py"),
            home: folder.join("home"),
        },
        Arc::new(NoEngine(broadcast::Sender::new(4))),
        Addresses {
            kodi: format!("{base}/kodi"),
            github_api: format!("{base}/api"),
            github_files: format!("{base}/raw"),
            alfa_fixes: format!("{base}/alfa"),
            local: true,
        },
    )
    .unwrap()
}

struct Bench {
    core: Arc<Core>,
    files: Files,
    base: String,
    folder: TempDir,
}

impl Bench {
    fn start() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let files = Files::default();
        let base = serve(files.clone());
        let core = open(folder.path(), &base);
        let bench = Self {
            core,
            files,
            base,
            folder,
        };
        bench.publish("kodi", &[]);
        bench
    }

    fn put(&self, path: &str, content: impl Into<Vec<u8>>) {
        let path = path.to_owned();
        self.files.lock().unwrap().insert(path, content.into());
    }

    /// Publica en `/{place}` un repositorio con la huella de cada zip.
    fn publish(&self, place: &str, addons: &[Published<'_>]) {
        let mut index = String::from("<addons>");
        for (id, version, manifest, more) in addons {
            index.push_str(manifest);
            let files: Vec<(String, String)> = std::iter::once(("addon.xml", manifest.clone()))
                .chain(more.iter().cloned())
                .map(|(name, content)| (format!("{id}/{name}"), content))
                .collect();
            let content = zip(&files);
            let path = format!("/{place}/{id}/{id}-{version}.zip");
            self.put(&format!("{path}?sha256"), hex(&Sha256::digest(&content)));
            self.put(&path, content);
        }
        index.push_str("</addons>");
        let mut output = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        output.write_all(index.as_bytes()).unwrap();
        let content = output.finish().unwrap();
        let path = format!("/{place}/addons.xml.gz");
        self.put(&format!("{path}?sha256"), hex(&Sha256::digest(&content)));
        self.put(&path, content);
    }

    fn publish_uno(&self, version: &str, module_version: &str) {
        let requires = format!(r#"<import addon="{DEPENDENCY}" version="{module_version}"/>"#);
        self.publish(
            "kodi",
            &[
                (
                    ID,
                    version,
                    video(ID, version, &requires),
                    vec![("main.py", main_py(version))],
                ),
                (
                    DEPENDENCY,
                    module_version,
                    module(module_version),
                    vec![("lib/dos.py", format!("V = '{module_version}'\n"))],
                ),
            ],
        );
    }

    fn home(&self) -> PathBuf {
        self.folder.path().join("home")
    }

    async fn state(&self, id: &str) -> Option<AddonState> {
        let state = self.core.addons().await.unwrap();
        state.addons.into_iter().find(|addon| addon.id == id)
    }

    /// Lo que enseña el addon al abrirlo.
    async fn shows(&self) -> String {
        let root = format!("plugin://{ID}/");
        let page = self.core.browse(ID, &root, true, None).await.unwrap();
        page.items[0].title.clone()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn installs_updates_goes_back_and_removes() {
    let bench = Bench::start();
    let core = &bench.core;
    bench.publish_uno("1.0", "1.1");
    let catalog = core.catalog().await;
    assert!(catalog.failed.is_empty());
    let offer = &catalog.offers[0];
    assert_eq!((offer.id.as_str(), offer.version.as_str()), (ID, "1.0"));
    assert_eq!(offer.kind, AddonKind::Video);
    assert!(offer.installed.is_none());

    core.install_addon(ID).await.unwrap();
    assert_eq!(bench.shows().await, "1.0 con 1.1");
    let state = bench.state(ID).await.unwrap();
    assert_eq!(state.origin.as_deref(), Some("Repositorio oficial de Kodi"));
    assert!(state.update.is_none() && state.previous.is_none());

    // Los ajustes son del usuario: sobreviven a los cambios de versión.
    let data = bench.home().join("userdata/addon_data").join(ID);
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("cuenta.json"), "{}").unwrap();

    bench.publish_uno("2.0", "1.2");
    assert_eq!(bench.shows().await, "1.0 con 1.1", "nada se instala solo");
    // La lista ya leída vale un minuto más: se abre VELA de nuevo.
    core.close().await;
    let bench = Bench {
        core: open(bench.folder.path(), &bench.base),
        ..bench
    };
    let core = &bench.core;
    core.check_updates().await;
    let state = bench.state(ID).await.unwrap();
    assert_eq!(state.update.as_deref(), Some("2.0"));
    assert_eq!(bench.shows().await, "1.0 con 1.1");
    core.update_addon(ID).await.unwrap();
    assert_eq!(bench.shows().await, "2.0 con 1.2");
    let state = bench.state(ID).await.unwrap();
    assert_eq!(state.previous.as_deref(), Some("1.0"));
    assert!(state.update.is_none());

    core.restore_addon(ID).await.unwrap();
    assert_eq!(bench.shows().await, "1.0 con 1.2");
    let state = bench.state(ID).await.unwrap();
    assert_eq!(state.update.as_deref(), Some("2.0"));
    assert!(data.join("cuenta.json").exists());

    core.remove_addon(ID, false).await.unwrap();
    assert!(bench.state(ID).await.is_none() && core.providers().is_empty());
    assert!(data.exists());
    core.install_addon(ID).await.unwrap();
    core.remove_addon(ID, true).await.unwrap();
    assert!(!data.exists());
    core.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_bad_package_changes_nothing() {
    let bench = Bench::start();
    let core = &bench.core;
    bench.publish_uno("1.0", "1.1");
    core.catalog().await;
    let zip_path = format!("/kodi/{ID}/{ID}-1.0.zip");

    // Alterado: no coincide con su huella.
    let good = bench.files.lock().unwrap()[&zip_path].clone();
    bench.put(&zip_path, b"otra cosa".to_vec());
    assert!(core.install_addon(ID).await.is_err());
    // Un repositorio que solo sirve dentro de Kodi.
    let inside_kodi = r#"<addon id="repository.dentro" name="Dentro" version="1.0"><extension point="xbmc.addon.repository"><dir><info>http://10.0.0.1/addons.xml</info><datadir>http://10.0.0.1/</datadir></dir></extension></addon>"#;
    bench.put(
        "/dentro.zip",
        zip(&[("repository.dentro/addon.xml".into(), inside_kodi.into())]),
    );
    core.locate_addon(&format!("{}/dentro.zip", bench.base))
        .await
        .unwrap();
    let refused = core.install_found("repository.dentro").await.unwrap_err();
    assert_eq!(
        refused.to_string(),
        "VELA no puede usar Dentro. Su lista de addons no está en un servidor público con HTTPS."
    );
    // Con huella buena, pero de otro addon.
    let other = zip(&[(
        "plugin.video.otro/addon.xml".into(),
        video("plugin.video.otro", "1.0", ""),
    )]);
    bench.put(&format!("{zip_path}?sha256"), hex(&Sha256::digest(&other)));
    bench.put(&zip_path, other);
    assert!(core.install_addon(ID).await.is_err());
    // Le falta una pieza.
    bench
        .files
        .lock()
        .unwrap()
        .remove(&format!("/kodi/{DEPENDENCY}/{DEPENDENCY}-1.1.zip"));
    bench.put(&format!("{zip_path}?sha256"), hex(&Sha256::digest(&good)));
    bench.put(&zip_path, good);
    assert!(core.install_addon(ID).await.is_err());

    assert!(core.providers().is_empty());
    let left = std::fs::read_dir(bench.home().join("addons")).unwrap();
    assert_eq!(left.count(), 0, "no quedan restos");
    core.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn adds_a_repository_from_its_page() {
    let bench = Bench::start();
    let (core, base) = (&bench.core, &bench.base);
    let repository = format!(
        r#"<addon id="repository.mio" name="El mío" version="1.0"><extension point="xbmc.addon.repository"><dir><info>{base}/mio/addons.xml.gz</info><checksum verify="sha256">{base}/mio/addons.xml.gz?sha256</checksum><datadir>{base}/mio/</datadir></dir></extension></addon>"#
    );
    bench.publish(
        "mio",
        &[(
            ID,
            "3.0",
            video(ID, "3.0", ""),
            vec![("main.py", String::new())],
        )],
    );
    bench.put(
        "/pagina/",
        r#"<a href="repository.mio-1.0.zip">repository.mio-1.0.zip</a>"#,
    );
    bench.put(
        "/pagina/repository.mio-1.0.zip",
        zip(&[("repository.mio/addon.xml".into(), repository)]),
    );
    assert!(core.install_found("repository.mio").await.is_err());
    let found = core.locate_addon(&format!("{base}/pagina/")).await.unwrap();
    assert_eq!(
        (found.id.as_str(), found.kind),
        ("repository.mio", AddonKind::Repository)
    );
    core.install_found("repository.mio").await.unwrap();

    let catalog = core.catalog().await;
    assert_eq!(catalog.offers[0].origin.as_deref(), Some("El mío"));
    core.install_addon(ID).await.unwrap();
    assert_eq!(bench.state(ID).await.unwrap().version, "3.0");
    core.close().await;
}

#[cfg(all(windows, target_arch = "x86_64"))]
#[tokio::test(flavor = "multi_thread")]
async fn follows_a_github_project() {
    let bench = Bench::start();
    let (core, base) = (&bench.core, &bench.base);
    let release = |version: &str| {
        let manifest = video(ID, version, "");
        let content = zip(&[
            (format!("{ID}/addon.xml"), manifest.clone()),
            (format!("{ID}/main.py"), String::new()),
        ]);
        let answer = json!({ "tag_name": format!("v{version}"), "assets": [
            { "name": format!("{ID}-{version}.linux_x64.zip"), "browser_download_url": format!("{base}/no.zip"), "size": 1 },
            { "name": format!("{ID}-{version}.windows_x64.zip"), "browser_download_url": format!("{base}/{version}.zip"),
              "size": content.len(), "digest": format!("sha256:{}", hex(&Sha256::digest(&content))) },
        ]});
        bench.put("/api/repos/alguien/uno/releases/latest", answer.to_string());
        bench.put(&format!("/raw/alguien/uno/v{version}/addon.xml"), manifest);
        bench.put(&format!("/{version}.zip"), content);
    };
    release("0.1");
    let found = core
        .locate_addon("github.com/alguien/uno/releases")
        .await
        .unwrap();
    assert_eq!(found.origin.as_deref(), Some("GitHub (alguien/uno)"));
    core.install_found(ID).await.unwrap();
    release("0.2");
    core.check_updates().await;
    assert_eq!(
        bench.state(ID).await.unwrap().update.as_deref(),
        Some("0.2")
    );
    core.update_addon(ID).await.unwrap();
    assert_eq!(bench.state(ID).await.unwrap().version, "0.2");
    core.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn alfa_comes_with_its_latest_fix() {
    const ALFA: &str = "plugin.video.alfa";
    let bench = Bench::start();
    let core = &bench.core;
    bench.publish(
        "kodi",
        &[(
            ALFA,
            "3.0",
            video(ALFA, "3.0", ""),
            vec![
                ("main.py", String::new()),
                ("channels/a.py", "viejo".into()),
                ("lib/planb_py3.py", "otro python".into()),
                ("lib/planb_py3_3_08.py", "viejo".into()),
            ],
        )],
    );
    let fix = |number: u32| {
        let record = json!({ "addon_version": "3.0", "fix_version": number, "files": { "0": ["channels", "a.py"], "7": ["lib", "planb_py3_3_08.py"] } });
        bench.put("/alfa/json/3.0.json", record.to_string());
        bench.put(
            "/alfa/zip/3.0.zip",
            zip(&[
                ("channels/a.py".into(), format!("arreglo {number}")),
                ("lib/planb_py3_3_08.py".into(), format!("arreglo {number}")),
            ]),
        );
    };
    let read = |name: &str| {
        std::fs::read_to_string(bench.home().join("addons").join(ALFA).join(name)).unwrap()
    };
    core.install_addon(ALFA).await.unwrap();
    assert_eq!(bench.state(ALFA).await.unwrap().version, "3.0");
    assert_eq!(read("lib/planb_py3.py"), "viejo", "el de este Python");

    fix(2);
    core.check_updates().await;
    let state = bench.state(ALFA).await.unwrap();
    assert_eq!(state.update.as_deref(), Some("3.0.fix2"));
    core.update_addon(ALFA).await.unwrap();
    assert_eq!(bench.state(ALFA).await.unwrap().version, "3.0.fix2");
    assert_eq!(read("channels/a.py"), "arreglo 2");
    assert_eq!(read("lib/planb_py3.py"), "arreglo 2");
    let record: serde_json::Value = serde_json::from_str(&read("last_fix.json")).unwrap();
    assert_eq!((&record["last_id"], record.get("files")), (&json!(7), None));

    core.restore_addon(ALFA).await.unwrap();
    assert_eq!(read("channels/a.py"), "viejo");
    core.close().await;
}

/// Consultas al propio Kodi y ajustes con el formato más antiguo, sueltos y
/// con el valor por defecto escrito con palabras.
#[tokio::test(flavor = "multi_thread")]
async fn runs_addons_written_for_older_kodis() {
    const MAIN: &str = "import ssl, sys, xbmc, xbmcaddon, xbmcgui, xbmcplugin, xbmcvfs\n\
        ssl.create_default_context(cafile=xbmcvfs.translatePath('special://xbmc/system/certs/cacert.pem'))\n\
        a = xbmcaddon.Addon()\n\
        parts = [xbmcaddon.Addon('xbmc.addon').getAddonInfo('version')[:2], a.getSetting('sort'), a.getSetting('debug'),\n\
                 str(xbmc.getCondVisibility('System.HasAddon(inputstream.adaptive)'))]\n\
        h = int(sys.argv[1])\n\
        xbmcplugin.addDirectoryItem(h, sys.argv[0] + 'x', xbmcgui.ListItem(' '.join(parts)), True)\n\
        xbmcplugin.endOfDirectory(h)\n";
    const SETTINGS: &str = r#"<settings><setting id="sort" type="enum" label="Orden" values="Fecha|Votos" default="Votos"/><setting id="debug" type="bool" label="Registro"/></settings>"#;
    let bench = Bench::start();
    let core = &bench.core;
    bench.publish(
        "kodi",
        &[(
            ID,
            "1.0",
            video(ID, "1.0", ""),
            vec![
                ("main.py", MAIN.into()),
                ("resources/settings.xml", SETTINGS.into()),
            ],
        )],
    );
    core.install_addon(ID).await.unwrap();
    assert_eq!(bench.shows().await, "21 1 false True");

    core.open_addon_settings(ID).unwrap();
    let form = tokio::time::timeout(std::time::Duration::from_secs(20), async {
        loop {
            if let Some(dialog) = core.host.dialogs().into_iter().next() {
                return dialog;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    let fields = form.details["fields"].as_array().unwrap();
    assert_eq!(fields.len(), 2);
    assert_eq!(fields[0]["value"], json!(1));
    // Guardar sin cambiar nada también deja el archivo.
    core.host
        .answer(form.id, &json!({ "action": "ok", "values": {} }));
    let file = bench
        .home()
        .join("userdata/addon_data")
        .join(ID)
        .join("settings.xml");
    tokio::time::timeout(std::time::Duration::from_secs(20), async {
        while !file.exists() {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    core.close().await;
}
