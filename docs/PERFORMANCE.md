# Rendimiento

Medido el 28-12-2026 en un PC con Windows 11, con la compilación de uso real
(`target/release`), la ventana a 1440×900 con Torrest y otro addon grande instalados. No son
estimaciones: en otro equipo cambiarán.

| Objetivo | Medida | ¿Cumplido? |
| --- | --- | --- |
| Interfaz en menos de 1 s con caché | Primer contenido a los 657, 674 y 696 ms de abrir el programa; portada con su imagen a los 953 ms | Sí |
| Navegación local en menos de 100 ms | 18 cambios de página: mediana de 26 ms, máximo de 40 ms | Sí |
| 60 imágenes por segundo | 75 (el máximo del monitor) al desplazar Inicio, en vertical y en horizontal, sin ningún cuadro lento en 3 s cada uno | Sí |

## Memoria y procesador

| Situación | Memoria privada en uso |
| --- | --- |
| En Inicio, con los addons preparados y el servidor de Torrest | 239 MB |
| Reproduciendo a pantalla completa (1080p en monitor de 1440p) | 574 MB |

Unos 200 MB son de WebView2, el navegador que dibuja la interfaz.

## Addons

Aquí manda el addon y la web que consulte. VELA guarda lo ya visto para no repetirlo.

| Operación | Tiempo |
| --- | --- |
| Copiar los addons desde Kodi (115 MB) hasta ver Inicio lleno | 32–35 s, una sola vez |
| Abrir Explorar (184 addons) | 1,7 s la primera vez; después, 18 ms |
| Instalar un addon grande, con 11 dependencias | 38 s |
| Instalar Torrest desde GitHub | 1,8 s |
| Buscar versiones nuevas | 0,8 s |
| Actualizar un addon grande / uno pequeño | 26 s / 2,7 s |
| Volver a la versión anterior | 0,1 s |
| Abrir una carpeta de un addon | 0,3–0,5 s |
| Buscar un título | 1,3 s hasta los primeros resultados |
| Abrir una película en un addon que busca en muchas webs | 27–34 s, con avance y botón de cancelar |
| Abrir después una fuente de esa película | 0,4–4,8 s |
| Vídeo por torrent (*Sintel*) | 17,5 y 21,6 s hasta la primera imagen |

## Cómo repetir las medidas

Abre VELA con `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333` y
conecta las herramientas de desarrollo de Edge a `127.0.0.1:9333`:

- arranque: `performance.timeOrigin` más `first-contentful-paint`, frente a la hora de
  lanzamiento del proceso;
- navegación: del clic en la barra lateral al segundo cuadro con la página ya dibujada;
- fluidez: intervalos de `requestAnimationFrame` durante el desplazamiento.

En **Ajustes → Diagnóstico** se ve lo que ha tardado cada petición a los addons.
