# VELA

Centro multimedia de escritorio para Windows. Ejecuta tus addons de vídeo de Kodi sin Kodi
y reproduce dentro de su propia ventana.

## Instalar

Descarga `VELA_0.1.0_x64-setup.exe` de la última publicación (*Releases*) y ejecútalo, o
[compílalo tú](docs/DEVELOPMENT.md). Se instala solo para tu usuario, sin permisos de
administrador. El instalador no está firmado: Windows puede pedir que confirmes. Necesita
Windows 11 de 64 bits.

La primera vez, si tienes Kodi, VELA te ofrece copiar sus addons con ajustes y cuentas.
De Kodi solo se lee, y después puedes desinstalarlo. Si no lo tienes, busca addons en
**Addons → Explorar**.

Lo que no se copia: los vídeos descargados por Torrest y su lista de torrents.

## Addons

En **Addons** hay tres pestañas:

- **Instalados**: actualizarlos, cambiar sus ajustes, volver a la versión anterior o
  quitarlos. Al quitar uno se conservan sus ajustes y cuentas, salvo que pidas borrarlos.
- **Explorar**: todos los addons de vídeo del repositorio oficial de Kodi y de los que
  añadas.
- **Repositorios**: añade uno con su dirección, con un archivo `.zip` o con la página de
  un proyecto de GitHub.

Si no sabes por dónde empezar, estos funcionan bien en VELA. Es solo una recomendación:

- **RTVE**: programas a la carta y La 1 en directo. Está en **Explorar**.
- **ESA Videos**: vídeos de la Agencia Espacial Europea. Está en **Explorar**.
- **Torrest**: reproduce torrents. Pega en **Repositorios**
  `https://github.com/i96751414/plugin.video.torrest`.
- **Alfa**: busca películas y series en muchas webs. Pega en **Repositorios**
  `https://github.com/alfa-addon/alfa-repo` y después instálalo desde **Explorar**.

VELA no incluye addons ni contenidos, y no revisa los que instales: cada uno es un programa
de terceros que se ejecuta con tus permisos. Úsalos solo con contenido al que tengas derecho.

## Usar

| | Teclado | Mando |
| --- | --- | --- |
| Moverse | Flechas | Cruceta o palanca izquierda |
| Elegir | Intro | A |
| Volver, o minimizar el vídeo | Esc o Retroceso | B |
| Pausar y seguir | Espacio | Start |
| Avanzar o retroceder 10 s en el vídeo | Izquierda y derecha | Izquierda y derecha |
| Silenciar el vídeo | M | |
| Pantalla completa | F | |
| Buscar | Ctrl+K | |

## Actualizar

- **VELA**: ejecuta un instalador más nuevo encima. Se conserva todo.
- **Addons**: VELA busca versiones nuevas al abrirse y avisa con un punto en **Addons**.
  No instala nada hasta que pulsas **Actualizar**. Si la nueva te da problemas, en los
  tres puntos del addon puedes volver a la anterior. El aviso se quita en **Ajustes**.

## Desinstalar

Desde *Configuración → Aplicaciones* de Windows. El desinstalador pregunta si quieres
borrar también los datos; si dices que no, quedan en `%APPDATA%\app.vela.desktop` y
`%LOCALAPPDATA%\app.vela.desktop`.

## Más

[Arquitectura](docs/ARCHITECTURE.md) · [Compatibilidad](docs/ADDON_COMPATIBILITY.md) ·
[Rendimiento](docs/PERFORMANCE.md) · [Desarrollo](docs/DEVELOPMENT.md) ·
[Licencias](docs/LICENCIAS.md) · [Hoja de ruta](ROADMAP.md)

## Licencia

VELA se distribuye con la [licencia MIT](LICENSE). El instalador incluye además Python, mpv,
FFmpeg y otras bibliotecas con sus propias licencias, que están en [licenses](licenses) y en
la carpeta `licenses` de la instalación.

VELA es un proyecto independiente, sin relación con Kodi ni con los autores de los addons.
Kodi es una marca de la XBMC Foundation.
