// SPDX-License-Identifier: Apache-2.0
//! What the gate understands: one line of JSON each way over a unix socket.
use serde::{Deserialize, Serialize};
use std::net::IpAddr;

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "order", rename_all = "snake_case", deny_unknown_fields)]
pub enum Order {
    Open(Open),
    /// Twice is harmless.
    Close {
        room: String,
    },
    Seen {
        room: String,
    },
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Open {
    /// Used once.
    pub room: String,
    /// `api.example.com` or `*.example.org`
    pub reach: Vec<String>,
    /// Closes by itself then, in milliseconds since 1970.
    pub until: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WayOut {
    pub host: IpAddr,
    pub port: u16,
}
/// Where a room went. Never what was sent, nor the path.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Seen {
    pub connections: Vec<Connection>,
    /// How many more there were than are kept.
    pub more: u64,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Connection {
    /// `name:port`, or `?` when it was no name.
    pub address: String,
    pub at: u64,
    pub sent: u64,
    pub received: u64,
    /// `not_named`, `not_public`, `port`, `not_found`, `not_understood`, `no_answer` or `too_many`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
}

/// A stable code and a sentence for people.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Problem {
    pub code: String,
    pub says: String,
}
pub fn problem(code: &str, says: impl Into<String>) -> Problem {
    Problem { code: code.into(), says: says.into() }
}
/// The line that comes back: `{"done": …}` or `{"problem": …}`.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer<T> {
    Done(T),
    Problem(Problem),
}
