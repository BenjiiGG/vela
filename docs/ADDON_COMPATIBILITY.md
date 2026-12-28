# Compatibilidad de los addons

Comprobado el 27 y 28-12-2026 en Windows 11, sin Kodi en marcha.
«Comprobado» es ejecutado de verdad; lo que no se ha probado se dice.

## Torrest

| | |
| --- | --- |
| **Nombre** | Torrest |
| **Identificador** | `plugin.video.torrest` |
| **Versión** | 0.0.22 |
| **Navegación** | Comprobada: raíz, lista de torrents y archivos. |
| **Búsqueda** | No tiene. |
| **Metadatos** | Nombre y estado del torrent. |
| **Reproducción** | Comprobada con *Sintel*: vídeo en pantalla a los 17,5 s, saltos, pausa y parada. |
| **Dependencias** | `script.module.requests` y `script.module.routing`. |
| **Diálogos interactivos** | Añadir torrent, avance de la descarga, borrar al terminar y ajustes. |
| **Limitaciones** | Su servidor de torrents (puerto 61335 en VELA) acepta conexiones de la red local, no solo de este equipo, igual que en Kodi; el programa no ofrece otra opción. La superposición de estado sobre el vídeo no se muestra. |
| **Estrategia de integración** | Anfitrión propio. Su servicio dura lo que VELA y usa un puerto distinto del de Kodi para poder convivir. |
| **Estado de compatibilidad** | **Alta**. |

## Otros addons de vídeo

VELA ejecuta con el mismo anfitrión cualquier addon de vídeo en Python. Además de
Torrest, se han probado estos tres del repositorio oficial, instalados desde VELA:

| Addon | Navegación | Reproducción |
| --- | --- | --- |
| RTVE | Comprobada | Comprobada: un programa y La 1 en directo, 4–5 s hasta la imagen. El contenido 4K lleva DRM y VELA avisa de que no puede abrirlo. |
| ESA Videos | Comprobada | Comprobada, 2,8 s. |
| Archive.org | Comprobada | **No funciona**: el addon busca en la web un elemento que ya no existe. No depende de VELA. |

Del resto del catálogo oficial solo se ha revisado (173 paquetes) que las funciones de
Kodi que piden existan en VELA; no se han ejecutado.

Lo que VELA no ofrece a los addons:

- ventanas propias con diseño XML, salvo las que traduce `kodi_api/windows.py`;
- la biblioteca de Kodi y la mayor parte de su JSON-RPC;
- vídeo con DRM (`inputstream.adaptive` con Widevine).

## Instalación y actualización

Comprobado con los repositorios reales, partiendo de cero y también de una copia de Kodi:

| Addon | De dónde sale | Resultado |
| --- | --- | --- |
| Torrest | Versiones de su proyecto en GitHub | Instalado en 0.0.22, la última. |
| RTVE, ESA Videos y Archive.org | Repositorio oficial de Kodi | Instalados con sus dependencias. ESA Videos, además, actualizado y devuelto a la versión anterior. |

Límites:

- Los repositorios que se sirven desde el propio equipo, como `repository.github`, no
  valen: funcionan con un programa que corre dentro de Kodi. VELA lo dice antes de
  instalarlos. En su lugar, pega la dirección del proyecto de GitHub.
- Tampoco los que solo ofrecen HTTP sin cifrar.
- Si un repositorio no publica huella SHA-256, el paquete se acepta por HTTPS y
  comprobando que contiene el addon y la versión anunciados.
- VELA no incluye Pillow. El addon que lo exige aparece en Explorar, pero al instalarlo
  VELA dice qué le falta y no cambia nada. En el catálogo oficial es el caso de
  `plugin.video.ahltv`.
