// SPDX-License-Identifier: Apache-2.0
//! What the gate understands: one line of JSON each way over a unix socket.
use serde::{Deserialize, Serialize};
use std::net::IpAddr;

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "order", rename_all = "snake_case", deny_unknown_fields)]
pub enum Order {
    /// Keep secrets of other services for one room that is about to be opened.
    Lend(Lend),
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
    /// Of what was lent for it. Used once; the addresses of its secrets are open then too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticket: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WayOut {
    pub host: IpAddr,
    pub port: u16,
    /// The certificates the room must take, as PEM: those of the web and that of this gate. Only with a ticket.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trust: Option<String>,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lend {
    pub secrets: Vec<LendOne>,
    /// Forgotten then when no room came, in milliseconds since 1970.
    pub until: u64,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LendOne {
    pub name: String,
    pub value: String,
    /// One name, without `*`.
    pub address: String,
    /// Only GET and HEAD.
    pub only_read: bool,
}
impl std::fmt::Debug for LendOne {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} for {}", self.name, self.address)
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lent {
    pub ticket: String,
    pub stand_ins: Vec<StandIn>,
}
/// What the code gets in the place of the value. Worth nothing anywhere else.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StandIn {
    pub name: String,
    pub stand_in: String,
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
    /// Names of the secrets that were put in.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub secrets: Vec<String>,
    /// `not_named`, `not_public`, `port`, `not_found`, `not_understood`, `no_answer` or `too_many`; at the address of a secret also
    /// `not_trusted` (the code does not take the certificates of its room), `certificate` (the service has a wrong one), `only_read`,
    /// `not_readable` (an answer that cannot be looked through) or `cut`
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
