//! Mensajes entre VELA y `addon-host/host.py`: una línea de JSON cada uno.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::providers::raw::RawItem;

/// Fallo dentro de un addon. Solo tipo y lugar: el texto puede llevar claves.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Problem {
    pub kind: String,
    pub trace: Vec<String>,
}

/// Lo que cuenta el addon.
#[derive(Debug, Deserialize)]
#[serde(tag = "t", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Incoming {
    Hello {
        python: String,
    },
    Ready,
    Items {
        ok: bool,
        items: Vec<RawItem>,
    },
    Resolved {
        ok: bool,
        url: String,
        item: Option<Box<RawItem>>,
    },
    Play {
        url: String,
        item: Option<Box<RawItem>>,
    },
    Builtin {
        name: String,
        args: Vec<String>,
    },
    Player {
        command: String,
        #[serde(default)]
        value: Value,
    },
    Ask {
        id: u64,
        kind: String,
        #[serde(flatten)]
        details: Map<String, Value>,
    },
    Progress {
        id: u64,
        title: String,
        text: String,
        percent: u8,
        background: bool,
    },
    ProgressClose {
        id: Option<u64>,
    },
    Toast {
        title: String,
        text: String,
        tone: String,
    },
    Prop {
        window: i64,
        key: String,
        value: String,
    },
    Settings {
        addon: String,
    },
    Unsupported {
        window: String,
    },
    Problem {
        #[serde(rename = "where")]
        place: String,
        #[serde(flatten)]
        problem: Problem,
    },
    Done {
        problem: Option<Problem>,
    },
    Bye,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct PlayerInfo {
    pub active: bool,
    pub paused: bool,
    pub url: String,
    pub time: f64,
    pub total: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Plugin,
    Service,
    Settings,
}

/// Lo que se le pide.
#[derive(Debug, Serialize)]
#[serde(tag = "t", rename_all = "camelCase")]
pub enum Outgoing<'a> {
    Warm {
        addon: &'a str,
    },
    Run {
        addon: &'a str,
        url: &'a str,
        action: Action,
    },
    Answer {
        id: u64,
        value: &'a Value,
    },
    Cancel {
        id: u64,
    },
    Prop {
        window: i64,
        key: &'a str,
        value: &'a str,
    },
    Settings {
        addon: &'a str,
    },
    Player {
        #[serde(skip_serializing_if = "Option::is_none")]
        event: Option<&'a str>,
        state: &'a PlayerInfo,
    },
    Abort,
}
