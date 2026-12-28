//! Lo justo de la API de libmpv (cliente 2.x), cargada al usarla.
//!
//! Todo el código `unsafe` del reproductor está aquí. Los números y las
//! estructuras salen de `mpv/client.h`.

use std::ffi::{CStr, CString, c_char, c_double, c_int, c_void};
use std::path::Path;

use libloading::Library;

use crate::errors::{Result, VelaError};

type Handle = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy)]
union NodeValue {
    text: *const c_char,
    integer: i64,
    list: *const NodeList,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Node {
    value: NodeValue,
    format: c_int,
}

#[repr(C)]
struct NodeList {
    count: c_int,
    values: *const Node,
    keys: *const *const c_char,
}

#[repr(C)]
struct RawEvent {
    id: c_int,
    error: c_int,
    userdata: u64,
    data: *const c_void,
}

#[repr(C)]
struct RawProperty {
    name: *const c_char,
    format: c_int,
    data: *const c_void,
}

#[repr(C)]
struct RawStart {
    entry: i64,
}

#[repr(C)]
struct RawEnd {
    reason: c_int,
    error: c_int,
    entry: i64,
    insert_id: i64,
    insert_count: c_int,
}

#[derive(Debug, Clone, Copy)]
#[repr(i32)]
pub enum Format {
    Text = 1,
    Flag = 3,
    Double = 5,
}

const FORMAT_INTEGER: c_int = 4;
const FORMAT_MAP: c_int = 8;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// La propiedad no existe en este momento.
    None,
    Text(String),
    Flag(bool),
    Double(f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Complete,
    Stopped,
    Failed(i32),
    /// Lo sustituyen otras entradas: la primera y cuántas son.
    Redirected(i64, i32),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// No ha pasado nada en el tiempo de espera.
    None,
    Shutdown,
    /// Respuesta a una orden. `entry` es el vídeo que ha creado, si es el caso.
    Reply {
        userdata: u64,
        error: i32,
        entry: Option<i64>,
    },
    Start {
        entry: i64,
    },
    Restart,
    End {
        entry: i64,
        reason: Reason,
    },
    Property {
        name: String,
        value: Value,
    },
    Other,
}

struct Api {
    create: unsafe extern "C" fn() -> Handle,
    initialize: unsafe extern "C" fn(Handle) -> c_int,
    destroy: unsafe extern "C" fn(Handle),
    set_option: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    command: unsafe extern "C" fn(Handle, u64, *const *const c_char) -> c_int,
    observe: unsafe extern "C" fn(Handle, u64, *const c_char, c_int) -> c_int,
    wait_event: unsafe extern "C" fn(Handle, c_double) -> *const RawEvent,
    _library: Library,
}

impl Api {
    fn load(path: &Path) -> std::result::Result<Self, libloading::Error> {
        // SAFETY: es la biblioteca que se instala con VELA y las firmas son las
        // de su cabecera. `_library` la mantiene cargada tanto como las funciones.
        unsafe {
            let library = Library::new(path)?;
            Ok(Self {
                create: *library.get(b"mpv_create\0")?,
                initialize: *library.get(b"mpv_initialize\0")?,
                destroy: *library.get(b"mpv_terminate_destroy\0")?,
                set_option: *library.get(b"mpv_set_option_string\0")?,
                command: *library.get(b"mpv_command_async\0")?,
                observe: *library.get(b"mpv_observe_property\0")?,
                wait_event: *library.get(b"mpv_wait_event\0")?,
                _library: library,
            })
        }
    }
}

pub struct Mpv {
    api: Api,
    handle: Handle,
}

// SAFETY: la API de libmpv se puede llamar desde cualquier hilo. La excepción es
// `wait_event`, que solo usa el hilo de eventos del motor.
unsafe impl Send for Mpv {}
unsafe impl Sync for Mpv {}

fn text(value: &str) -> Result<CString> {
    CString::new(value).map_err(|_| VelaError::Playback("Texto no válido para el vídeo.".into()))
}

fn failed(what: &str) -> VelaError {
    VelaError::Playback(format!("El reproductor no arranca ({what})."))
}

/// # Safety
/// `pointer` es nulo o apunta a una cadena terminada en cero.
unsafe fn owned(pointer: *const c_char) -> String {
    if pointer.is_null() {
        return String::new();
    }
    // SAFETY: lo garantiza quien llama.
    unsafe { CStr::from_ptr(pointer) }
        .to_string_lossy()
        .into_owned()
}

impl Mpv {
    pub fn new(library: &Path, options: &[(&str, &str)]) -> Result<Self> {
        let api = Api::load(library).map_err(|error| {
            tracing::error!(%error, "no se puede cargar libmpv");
            failed("falta su biblioteca")
        })?;
        // SAFETY: `handle` se comprueba y se destruye una sola vez, en `drop`.
        let handle = unsafe { (api.create)() };
        if handle.is_null() {
            return Err(failed("sin memoria"));
        }
        let mpv = Self { api, handle };
        for (name, value) in options {
            let (key, content) = (text(name)?, text(value)?);
            // SAFETY: las dos cadenas viven durante la llamada.
            let code = unsafe { (mpv.api.set_option)(mpv.handle, key.as_ptr(), content.as_ptr()) };
            if code < 0 {
                tracing::warn!(name, code, "mpv no admite una opción");
            }
        }
        // SAFETY: `handle` es válido y aún no se ha inicializado.
        if unsafe { (mpv.api.initialize)(mpv.handle) } < 0 {
            return Err(failed("inicio"));
        }
        Ok(mpv)
    }

    /// Encola una orden. El resultado llega como `Event::Reply`.
    pub fn command(&self, userdata: u64, args: &[&str]) -> Result<()> {
        let owned: Vec<CString> = args.iter().map(|arg| text(arg)).collect::<Result<_>>()?;
        let mut pointers: Vec<*const c_char> = owned.iter().map(|arg| arg.as_ptr()).collect();
        pointers.push(std::ptr::null());
        // SAFETY: la lista acaba en nulo y mpv copia los textos antes de volver.
        let code = unsafe { (self.api.command)(self.handle, userdata, pointers.as_ptr()) };
        if code < 0 {
            return Err(VelaError::Playback(
                "El reproductor no admite esa orden.".into(),
            ));
        }
        Ok(())
    }

    pub fn observe(&self, name: &str, format: Format) -> Result<()> {
        let name = text(name)?;
        // SAFETY: mpv copia el nombre.
        unsafe { (self.api.observe)(self.handle, 0, name.as_ptr(), format as c_int) };
        Ok(())
    }

    /// Solo desde un hilo.
    pub fn wait_event(&self, seconds: f64) -> Event {
        // SAFETY: mpv devuelve siempre un puntero válido hasta la siguiente
        // llamada, y aquí se copia todo antes de volver.
        unsafe { decode(&*(self.api.wait_event)(self.handle, seconds)) }
    }
}

impl Drop for Mpv {
    fn drop(&mut self) {
        // SAFETY: es el último uso de `handle`.
        unsafe { (self.api.destroy)(self.handle) };
    }
}

/// # Safety
/// `event` viene de `mpv_wait_event` y `data` es del tipo que indica `id`.
unsafe fn decode(event: &RawEvent) -> Event {
    // SAFETY: cada rama interpreta `data` según la tabla de `mpv_event`.
    unsafe {
        match event.id {
            0 => Event::None,
            1 => Event::Shutdown,
            5 => Event::Reply {
                userdata: event.userdata,
                error: event.error,
                entry: event
                    .data
                    .cast::<Node>()
                    .as_ref()
                    .and_then(|node| entry_id(node)),
            },
            6 => event
                .data
                .cast::<RawStart>()
                .as_ref()
                .map_or(Event::Other, |start| Event::Start { entry: start.entry }),
            7 => event
                .data
                .cast::<RawEnd>()
                .as_ref()
                .map_or(Event::Other, |end| Event::End {
                    entry: end.entry,
                    reason: match end.reason {
                        0 => Reason::Complete,
                        4 => Reason::Failed(end.error),
                        5 => Reason::Redirected(end.insert_id, end.insert_count),
                        _ => Reason::Stopped,
                    },
                }),
            21 => Event::Restart,
            22 => event
                .data
                .cast::<RawProperty>()
                .as_ref()
                .map_or(Event::Other, |property| Event::Property {
                    name: owned(property.name),
                    value: value(property),
                }),
            _ => Event::Other,
        }
    }
}

/// # Safety
/// `data` apunta a un valor del tipo que indica `format`.
unsafe fn value(property: &RawProperty) -> Value {
    if property.data.is_null() {
        return Value::None;
    }
    // SAFETY: lo garantiza quien llama.
    unsafe {
        match property.format {
            1 => Value::Text(owned(*property.data.cast::<*const c_char>())),
            3 => Value::Flag(*property.data.cast::<c_int>() != 0),
            5 => Value::Double(*property.data.cast::<c_double>()),
            _ => Value::None,
        }
    }
}

/// `playlist_entry_id` de la respuesta de `loadfile`.
///
/// # Safety
/// `node` es un nodo válido de mpv.
unsafe fn entry_id(node: &Node) -> Option<i64> {
    if node.format != FORMAT_MAP {
        return None;
    }
    // SAFETY: con `FORMAT_MAP`, `list` tiene `count` claves y valores.
    unsafe {
        let list = node.value.list.as_ref()?;
        (0..usize::try_from(list.count).ok()?).find_map(|index| {
            let item = &*list.values.add(index);
            let is_id = owned(*list.keys.add(index)) == "playlist_entry_id";
            if is_id && item.format == FORMAT_INTEGER {
                Some(item.value.integer)
            } else {
                None
            }
        })
    }
}
