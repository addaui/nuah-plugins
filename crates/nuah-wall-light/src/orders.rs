// SPDX-License-Identifier: Apache-2.0
//! What *hand* understands: one line of JSON each way over a unix socket. The bytes of files follow the line, one after the other, each
//! as long as the line says.
use serde::{Deserialize, Serialize};
use std::net::IpAddr;

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "order", rename_all = "snake_case", deny_unknown_fields)]
pub enum Order {
    /// What the wall proved when *hand* started.
    Prove,
    Rooms,
    Start(Start),
    /// New output, or the end. Waits for either, at most `wait_ms`.
    Follow {
        room: String,
        #[serde(default)]
        from: u64,
        #[serde(default)]
        wait_ms: u64,
    },
    Stop {
        room: String,
    },
    /// The files the room promised. Only when it has ended.
    Collect {
        room: String,
    },
    /// Stop it if it runs, and leave nothing. Twice is harmless.
    Remove {
        room: String,
    },
    /// Keep a folder of a room that ended well as a package set. The first one of a name stays.
    Seal {
        room: String,
        folder: String,
        set: String,
    },
    Sets,
    /// Not while a room uses it. Twice is harmless.
    Forget {
        set: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Start {
    /// Lower-case letters, digits and `-`, at most 64. Used once.
    pub room: String,
    pub command: Vec<String>,
    /// Written into the room before it starts. Their bytes follow the line.
    #[serde(default)]
    pub files: Vec<File>,
    #[serde(default)]
    pub env: Vec<(String, String)>,
    /// A package set. Its folder appears in the room, to be read.
    #[serde(default)]
    pub packages: Option<String>,
    #[serde(default)]
    pub way_out: Option<WayOut>,
    pub limits: Limits,
    /// Files it may hand back, by name, `folder/name` too.
    #[serde(default)]
    pub results: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct File {
    pub name: String,
    pub size: u64,
}
/// A proxy that is this room's alone.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct WayOut {
    pub host: IpAddr,
    pub port: u16,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    pub cores: f32,
    pub memory_mb: u64,
    pub ms: u64,
    pub disk_mb: u64,
    pub processes: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct State {
    /// `working`, `ended` or `stopped`
    pub state: String,
    pub log: String,
    /// Where to go on reading.
    pub next: u64,
    /// When the lines that begin in `log` were printed: `(line, milliseconds since 1970)`, the lines counted from 0 over all that was printed.
    /// A line without one came with the line before it, at most a tenth of a second later.
    #[serde(default)]
    pub stamps: Vec<(u64, i64)>,
    /// More was printed than is kept.
    pub cut: bool,
    pub ended: Option<Ended>,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Ended {
    /// None when a signal ended it.
    pub code: Option<i32>,
    /// `time`, `memory`, `disk` or `processes`
    pub limit: Option<String>,
    pub ms: u64,
    pub memory_mb: u64,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Collected {
    /// Their bytes follow the line, in this order.
    pub files: Vec<File>,
    pub refused: Vec<Refused>,
}
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Refused {
    pub name: String,
    /// `room.missing`, `room.not_a_file` or `room.too_big`
    pub code: String,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Rooms {
    pub rooms: Vec<RoomLine>,
}
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct RoomLine {
    pub room: String,
    /// As in [`State`], or `building`, or `lost`: an earlier life of *hand* started it. It does not run any more.
    pub state: String,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Sealed {
    pub size_mb: u64,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Sets {
    pub sets: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Proven {
    pub holds: bool,
    pub tried: Vec<(String, bool)>,
    pub kernel: String,
    pub strength: String,
    pub gaps: Vec<String>,
}

/// A stable code and a sentence for people.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Problem {
    pub code: String,
    pub says: String,
}
pub fn problem(code: &str, says: impl Into<String>) -> Problem {
    Problem {
        code: code.into(),
        says: says.into(),
    }
}
impl From<std::io::Error> for Problem {
    fn from(e: std::io::Error) -> Self {
        problem("hand.failed", e.to_string())
    }
}
/// The line that comes back: `{"done": …}` or `{"problem": …}`.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer<T> {
    Done(T),
    Problem(Problem),
}
