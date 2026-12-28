//! Addons de Kodi, sin Kodi.
//!
//! VELA guarda sus propias copias en una carpeta con la misma estructura que
//! usa Kodi (`addons` y `userdata`) y los ejecuta con su propio Python. Los
//! módulos `xbmc*` que esperan los sirve `addon-host/`.

pub mod alfa;
pub mod github;
pub mod host;
pub mod import;
pub mod install;
pub mod installed;
mod process;
pub mod protocol;
pub mod repository;
pub mod version;
pub mod web;

pub use host::{AddonHost, Dialog, HostEvent, Request, Run, Runtime};
