# Desarrollo

## Requisitos

- Windows 11 x64 con WebView2 (viene con el sistema)
- Rust estable 1.100 o posterior y las herramientas de C++ de Visual Studio
- Node 24

Además, en `runtime/` (no está en el control de versiones):

| Ruta | Qué es |
| --- | --- |
| `runtime/python/` | Contenido de [`python-3.8.10-embed-amd64.zip`](https://www.python.org/ftp/python/3.8.10/python-3.8.10-embed-amd64.zip) |
| `runtime/mpv-dev/libmpv-2.dll` | Sale de [`mpv-dev-lgpl-x86_64-20261227-git-5338090dfa.7z`](https://github.com/zhongfly/mpv-winbuild/releases/tag/2026-12-27-5338090dfa). Si ya no está, vale otra `mpv-dev-lgpl-x86_64-*.7z` más nueva |

Huellas SHA-256 de esos dos archivos:

```
abbe314e9b41603dde0a823b76f5bbbe17b3de3e5ac4ef06b759da5466711271  python-3.8.10-embed-amd64.zip
d9cde090c65f6ff79d756ed46b3bca0858c08f6303c064201a039510cf804ab7  mpv-dev-lgpl-x86_64-20261227-git-5338090dfa.7z
```

## Órdenes

| Orden | Para qué |
| --- | --- |
| `npm ci` | Instalar dependencias |
| `npm run app` | VELA con recarga al guardar |
| `npm run dev` | Solo la interfaz en un navegador, con **datos simulados** (`?primera` enseña el primer uso) |
| `npm run check` | Tipos, estilo y pruebas de la interfaz |
| `cargo test` (en `src-tauri`) | Pruebas del núcleo. Las de `tests/` ejecutan un addon de verdad e instalan otros desde un repositorio servido en el propio equipo |
| `cargo clippy --all-targets` (en `src-tauri`) | Revisión de Rust |
| `npm run app:build` | Ejecutable e instalador, sin las rutas de tu equipo dentro (`tauri build` a secas las deja) |

El instalador queda en `src-tauri/target/release/bundle/nsis/`.

## Licencias

El instalador lleva `licenses/`. Tras cambiar una dependencia, ejecuta
`npm run licenses`, que rehace `rust.txt` y `javascript.txt` y avisa si a alguna le falta el
texto. Si cambias `libmpv-2.dll`, actualiza a mano `licenses/mpv.txt`: la compilación, los
commits de mpv y FFmpeg y lo que lleva dentro.

## Datos

| Carpeta | Contenido |
| --- | --- |
| `%APPDATA%\app.vela.desktop\vela.db` | Ajustes, historial, lista, filas de Inicio y caché de carpetas |
| `%APPDATA%\app.vela.desktop\home` | Addons (`addons`), sus datos **con sus cuentas** (`userdata`) y la versión anterior de cada uno (`previous`) |
| `%LOCALAPPDATA%\app.vela.desktop` | Caché de imágenes y de repositorios, registros y datos de WebView2 |

`VELA_LOG=vela_lib=debug` da un registro más detallado.

## Añadir un addon con integración propia

Cualquier addon de vídeo funciona con el proveedor genérico (`providers/addon.rs`). Para
darle búsqueda o listas propias, implementa `MediaProvider` (`providers/mod.rs`) y
regístralo en `providers::discover`. Declara solo las capacidades que tenga: la interfaz
esconde lo que un addon no sabe hacer.

Los arreglos que necesite un addon por dentro van en `addon-host/kodi_api/tweaks.py`,
nunca en sus archivos.

## Cambiar de reproductor

Implementa `PlaybackEngine` (`playback/mod.rs`) y cámbialo en `lib.rs`. El resto del
programa no sabe que existe mpv.
