# Arquitectura

VELA es una sola aplicación de escritorio (Tauri 2) que ejecuta addons de vídeo de
Kodi sin Kodi y reproduce con mpv dentro de su propia ventana.

```
Interfaz (React)  ──órdenes──▶  Núcleo (Rust)  ──JSON por línea──▶  Addon (Python 3.8)
                  ◀──sucesos──                 ◀──────────────────
                                     │
                                     ├──▶ SQLite: ajustes, caché, historial, lista, filas
                                     ├──▶ Caché de imágenes en disco
                                     └──▶ mpv (libmpv), en una ventana hija bajo la interfaz
```

## Piezas

| Carpeta | Qué hace |
| --- | --- |
| `src/` | Interfaz. No sabe nada de Python ni de mpv: solo llama a `services/api.ts`. |
| `src-tauri/src/commands` | Única puerta de la interfaz al núcleo. Valida lo que recibe. |
| `src-tauri/src/services/core.rs` | Une addons, caché y reproducción, y avisa a la interfaz. |
| `src-tauri/src/services/directories.rs` | Carpetas con caché, peticiones compartidas y cancelación. |
| `src-tauri/src/services/store.rs` | Catálogo de addons, búsqueda de versiones nuevas y preparación de lo que se instala. |
| `src-tauri/src/services/images.rs` | Descarga, valida y guarda imágenes. Las sirve como `vimg://`. |
| `src-tauri/src/providers` | `MediaProvider`: qué sabe hacer cada addon y sus datos en un modelo común. |
| `src-tauri/src/addons` | Procesos de Python, protocolo y diálogos. Repositorios, versiones, instalación y copia desde Kodi. |
| `src-tauri/src/playback` | `PlaybackEngine` (hoy, mpv), estado del vídeo e historial. |
| `addon-host/` | El lado Python: módulos `xbmc*` y ventanas que VELA sabe traducir. |

## Un addon, por dentro

- Cada petición (abrir una carpeta, buscar un vídeo) es un proceso de Python que
  termina al acabar, igual que en Kodi. Un addon que falla no arrastra a VELA.
- En un addon grande, cargar sus módulos cuesta más que la petición. Por eso, tras cada
  una, VELA deja otro proceso con los módulos ya cargados para la siguiente (dos como máximo).
- Los servicios (el de Torrest) son un proceso que dura lo que VELA. Si se cae, se
  reinicia cada vez más tarde.
- Todos los procesos están en un objeto de trabajo de Windows: al cerrar VELA, incluso
  de golpe, mueren ellos y lo que hayan abierto.
- Las preguntas del addon (`Dialog`, ajustes, avance) llegan a la interfaz como sucesos
  y el proceso espera la respuesta. Cerrar la pregunta equivale a cancelar.

## Del título al vídeo

1. La interfaz pide `play` con el elemento elegido.
2. El controlador ejecuta el addon. Si este remite a otro (a Torrest, por ejemplo),
   lo sigue, hasta cinco saltos. Si acaba pero deja hilos trabajando, espera hasta 75 s:
   hay addons que piden así el vídeo de un magnet.
3. Con la dirección final, mpv carga el vídeo. El proceso del addon puede seguir vivo:
   Torrest vigila la reproducción hasta el final.
4. Cada 10 s, y al parar o cerrar, se guarda la posición. Con el 92 % visto, se marca
   como visto.

El vídeo se dibuja en una ventana hija bajo la vista web, cuyo fondo pasa a ser
transparente mientras se reproduce. Windows recorta cada ventana por donde la tapan sus
hermanas, así que la vista web lleva `WS_EX_TRANSPARENT` (ver `playback/surface.rs`).

## Instalar y actualizar addons

1. `repository.rs` lee el índice de cada repositorio (el oficial de Kodi y los que añada el
   usuario) y `github.rs`, la última publicación de un proyecto. El índice se guarda en
   disco y solo se vuelve a bajar si ha cambiado su huella.
2. `store.rs` decide qué falta: el addon y las dependencias que no estén o se queden
   cortas. Las opcionales no se instalan.
3. Cada paquete se baja, se comprueba y se descomprime en una carpeta aparte. Si algo
   falla aquí, lo instalado no ha cambiado.
4. `Core` espera a que nadie use el addon, para su servicio y cambia las carpetas de
   nombre (`install.rs`). La versión anterior queda en `home/previous` para poder volver.
5. Si el equipo se apaga a mitad, `install::recover` lo arregla al abrir.

Los ajustes y cuentas viven en otra carpeta (`home/userdata`) y no se tocan. VELA busca
versiones nuevas al abrirse y cada 12 h, y avisa con un punto en el menú; instalarlas es
siempre cosa del usuario.

Hay addons que publican correcciones entre versiones y las instalan con un servicio propio.
En los que VELA conoce, no arranca ese servicio: trata cada corrección como una versión más.

## Caché

- Carpetas: lo guardado se enseña al momento y, si ha pasado el plazo (30 min por
  defecto), se refresca por detrás. Lo que nace de una pregunta, como una búsqueda, solo
  se recuerda mientras VELA está abierto.
- Imágenes: en disco, con límite de tamaño configurable.

## Seguridad

- La vista web tiene cuatro permisos de Tauri: escuchar y dejar de escuchar sucesos, y
  leer y cambiar la pantalla completa. No puede leer archivos, abrir programas ni
  llamar a la red; la CSP lo impide también.
- VELA no abre ningún puerto. Con los addons habla por tuberías.
- Una lista HLS o DASH puede remitir a otras direcciones, pero no a archivos de este
  equipo: el lector de mpv solo admite protocolos de red (`playback/mpv_engine.rs`).
- Las imágenes que piden los addons no pueden apuntar a la red local, y las del disco
  solo salen de la carpeta de addons.
- Los repositorios y paquetes solo se piden por HTTPS y a servidores públicos, también tras
  una redirección. Si el repositorio publica la huella SHA-256 del paquete, tiene que
  coincidir. Al descomprimir se rechazan rutas que salgan de su carpeta, enlaces y
  tamaños fuera de lo normal.
- La interfaz no elige archivos del disco: el selector de Windows lo abre el núcleo.
- El registro no guarda direcciones enteras, textos de errores de addons ni respuestas
  del usuario: solo tipo de fallo y lugar.
- **Un addon es código de terceros y se ejecuta con los permisos del usuario**, igual que
  en Kodi. VELA lo separa en otro proceso, pero no lo encierra.
- Las cuentas de los addons se guardan como las guardan ellos: en sus archivos de
  ajustes, sin cifrar, dentro de la carpeta de datos de VELA.

## Decisiones

| Fecha | Decisión | Motivo |
| --- | --- | --- |
| 27-12-2026 | Prescindir de Kodi | Una sola aplicación que instalar y mantener. Además, Kodi atiende su API en un solo hilo, no dibuja minimizado y no tiene modo sin ventana. |
| 27-12-2026 | Python 3.8 incluido | Hay addons con código compilado para versiones concretas, que fallan con otras más nuevas. |
| 27-12-2026 | Un proceso por petición, con otro ya preparado | Es lo que esperan los addons, que guardan estado global, y aísla los fallos. |
| 27-12-2026 | mpv como biblioteca y no como programa | El vídeo va dentro de VELA, con sus controles encima. |
| 27-12-2026 | Edición LGPL de mpv, cargada al primer vídeo | Licencia más flexible, y quien solo mira el catálogo no paga su carga. |
| 27-12-2026 | Kodi solo se lee | La copia reescribe las rutas de los ajustes y cambia el puerto de Torrest, para que ambos convivan. |
| 27-12-2026 | No arrancar los servicios que actualizan un addon | Lo cambian por su cuenta. Nada se actualiza sin que lo pidas. |
| 28-12-2026 | No copiar el `.pid` de Torrest | Con él, el Torrest de VELA cerraría el servidor del de Kodi. |
| 28-12-2026 | Avisar de versiones nuevas, pero no instalarlas | Nada se actualiza sin que lo pidas. |
| 28-12-2026 | Aceptar proyectos de GitHub además de repositorios | Torrest se publica así; el repositorio de Kodi que lo ofrece necesita un servidor propio en el equipo. |
| 28-12-2026 | Fuentes en lista, no en carátulas | Todas tienen la misma carátula; lo que se compara es calidad, idioma y tamaño. |
