# Anfitrión de addons

El lado Python de VELA. `host.py` ejecuta **un** addon para **una** petición y habla con
VELA con una línea de JSON por mensaje: órdenes por la entrada estándar y respuestas por
la salida. Los mensajes están definidos en `src-tauri/src/addons/protocol.rs`.

| Archivo | Qué es |
| --- | --- |
| `host.py` | Prepara el entorno del addon, lo ejecuta y cuenta cómo ha acabado. |
| `kodi_api/vela.py` | Puente: mensajes, preguntas con respuesta y rutas `special://`. |
| `kodi_api/xbmc*.py` | Los módulos de Kodi que importan los addons. |
| `kodi_api/windows.py` | Ventanas propias de los addons que VELA sabe traducir. |

Necesita Python 3.8: hay addons con código compilado para versiones concretas.

## Añadir algo que falte

- **Una función de Kodi**: impleméntala en su módulo y ejercítala en el addon de prueba
  (`src-tauri/tests/fixtures/addons/plugin.video.fixture`).
- **Una ventana propia de un addon**: añade un adaptador en `ADAPTERS` (`windows.py`). Las
  que no lo tienen hacen que VELA avise de que no puede mostrarlas.
