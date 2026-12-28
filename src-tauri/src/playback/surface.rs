//! Lugar de la ventana donde se dibuja el vídeo.
//!
//! mpv pinta en una ventana hija situada debajo de la interfaz. Mientras hay
//! vídeo, la interfaz deja su fondo transparente y se ve a través de ella.

pub trait Surface: Send + Sync {
    /// Identificador de la ventana para mpv; 0 si no hay.
    fn handle(&self) -> isize;
    fn show(&self);
    fn hide(&self);
}

/// Sin imagen, para las pruebas.
pub struct NoSurface;

impl Surface for NoSurface {
    fn handle(&self) -> isize {
        0
    }
    fn show(&self) {}
    fn hide(&self) {}
}

#[cfg(windows)]
pub use self::windows_surface::VideoSurface;

#[cfg(windows)]
mod windows_surface {
    use tauri::webview::Color;
    use tauri::{Webview, WebviewWindow};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::{BLACK_BRUSH, GetStockObject, HBRUSH};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, GW_CHILD, GW_HWNDNEXT, GWL_EXSTYLE, GetClientRect,
        GetWindow, GetWindowLongPtrW, HWND_BOTTOM, RegisterClassW, SW_HIDE, SW_SHOWNA,
        SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SetWindowLongPtrW, SetWindowPos, ShowWindowAsync,
        WINDOW_EX_STYLE, WNDCLASSW, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_TRANSPARENT,
    };
    use windows::core::w;

    use super::Surface;

    const OPAQUE: Color = Color(0x09, 0x0A, 0x0C, 0xFF);
    const TRANSPARENT: Color = Color(0, 0, 0, 0);

    unsafe extern "system" fn window_procedure(
        window: HWND,
        message: u32,
        first: WPARAM,
        second: LPARAM,
    ) -> LRESULT {
        // SAFETY: son los argumentos que ha dado Windows, sin tocar.
        unsafe { DefWindowProcW(window, message, first, second) }
    }

    /// Windows recorta cada ventana por donde la tapan sus hermanas, aunque
    /// estas sean transparentes: el vídeo no llegaría a verse. Con este estilo
    /// la interfaz sigue encima y recibe el ratón, pero ya no recorta.
    ///
    /// # Safety
    ///
    /// Desde el hilo que creó las ventanas de `parent`.
    unsafe fn stop_clipping(parent: HWND) {
        // SAFETY: solo recorre las hijas de una ventana del propio programa.
        unsafe {
            let mut sibling = GetWindow(parent, GW_CHILD);
            while let Ok(window) = sibling {
                let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
                #[allow(clippy::cast_possible_wrap)] // Es una marca de bits.
                let style = style | WS_EX_TRANSPARENT.0 as isize;
                SetWindowLongPtrW(window, GWL_EXSTYLE, style);
                sibling = GetWindow(window, GW_HWNDNEXT);
            }
        }
    }

    pub struct VideoSurface {
        window: WebviewWindow,
        /// Identificadores de ventana; no son punteros a memoria.
        parent: isize,
        child: isize,
    }

    impl VideoSurface {
        /// Solo desde el hilo principal, que es el que atiende a la ventana.
        pub fn new(window: WebviewWindow) -> Result<Self, String> {
            let parent = window.hwnd().map_err(|error| error.to_string())?;
            // SAFETY: la clase usa el procedimiento por defecto de Windows, y
            // `parent` es la ventana principal, viva durante la llamada. Al
            // cerrarse ella, Windows destruye también la hija.
            let child = unsafe {
                stop_clipping(HWND(parent.0));
                let instance = GetModuleHandleW(None).map_err(|error| error.message())?;
                let class = WNDCLASSW {
                    lpfnWndProc: Some(window_procedure),
                    hInstance: instance.into(),
                    hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
                    lpszClassName: w!("VelaVideo"),
                    ..WNDCLASSW::default()
                };
                RegisterClassW(&raw const class);
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    w!("VelaVideo"),
                    w!(""),
                    WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                    0,
                    0,
                    1,
                    1,
                    Some(HWND(parent.0)),
                    None,
                    Some(instance.into()),
                    None,
                )
            }
            .map_err(|error| error.message())?;
            let surface = Self {
                window,
                parent: parent.0 as isize,
                child: child.0 as isize,
            };
            surface.fit();
            Ok(surface)
        }

        /// Ajusta el vídeo al tamaño de la ventana.
        pub fn fit(&self) {
            let mut area = RECT::default();
            // SAFETY: si alguna de las ventanas ya no existe, fallan sin más.
            unsafe {
                if GetClientRect(HWND(self.parent as *mut _), &raw mut area).is_ok() {
                    SetWindowPos(
                        HWND(self.child as *mut _),
                        Some(HWND_BOTTOM),
                        0,
                        0,
                        area.right,
                        area.bottom,
                        SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                    )
                    .ok();
                }
            }
        }

        fn set(&self, visible: bool) {
            let webview: &Webview = self.window.as_ref();
            let color = if visible { TRANSPARENT } else { OPAQUE };
            if let Err(error) = webview.set_background_color(Some(color)) {
                tracing::warn!(%error, "no se ha podido cambiar el fondo");
            }
            let command = if visible { SW_SHOWNA } else { SW_HIDE };
            // SAFETY: como en `fit`.
            unsafe { ShowWindowAsync(HWND(self.child as *mut _), command) }
                .ok()
                .ok();
        }
    }

    impl Surface for VideoSurface {
        fn handle(&self) -> isize {
            self.child
        }

        fn show(&self) {
            self.fit();
            self.set(true);
        }

        fn hide(&self) {
            self.set(false);
        }
    }
}
