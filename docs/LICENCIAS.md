# Licencias

VELA se distribuye con la [licencia MIT](../LICENSE). El instalador incluye además:

| Componente | Versión | Licencia | Texto |
| --- | --- | --- | --- |
| mpv (`mpv/libmpv-2.dll`) | git 5338090dfa, 27-12-2026 | LGPL 2.1 o posterior | [mpv.txt](../licenses/mpv.txt) |
| FFmpeg, dentro de mpv | git 38d393951 | LGPL 3 o posterior | [mpv.txt](../licenses/mpv.txt) |
| Bibliotecas que enlaza mpv | Las de ese día | Varias | [mpv.txt](../licenses/mpv.txt) |
| Python (paquete embebido) | 3.8.10 | PSF | `python/LICENSE.txt` de la instalación |
| Biblioteca estándar de Rust | 1.100 | MIT o Apache 2.0 | [rust-lang.org](https://www.rust-lang.org/policies/licenses) |
| Bibliotecas de Rust | `Cargo.lock` | MIT, Apache 2.0, MPL 2.0 y otras | [rust.txt](../licenses/rust.txt) |
| WebView2Loader, de Microsoft | La de `webview2-com-sys` | BSD de 3 cláusulas | [webview2.txt](../licenses/webview2.txt) |
| Bibliotecas de JavaScript | `package-lock.json` | MIT, ISC | [javascript.txt](../licenses/javascript.txt) |
| Inter, la tipografía | Variable | SIL OFL 1.1 | [javascript.txt](../licenses/javascript.txt) |

- mpv y FFmpeg van juntos en `libmpv-2.dll`, sin modificar, con la edición que sus autores
  compilan para la LGPL. Es un archivo aparte: puedes cambiarlo por otra compilación.
- El código fuente de mpv, el de FFmpeg y la receta con la que se compilaron están enlazados
  al principio de [mpv.txt](../licenses/mpv.txt).
- SQLite, que va dentro de `vela.exe`, es de dominio público.
- Los addons no forman parte de VELA ni se distribuyen con él: el usuario los copia de su
  Kodi o los instala desde sus repositorios, y conservan sus propias licencias.
