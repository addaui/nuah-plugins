// SPDX-License-Identifier: Apache-2.0
//! `@nuah/egress`: who may go where. It decides nothing by itself: a plugin that has checked a person's wish names the addresses, and the
//! gate holds the room to them.
use nuah_kernel::*;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

pub const SOCKET: &str = "/run/gate/gate.sock";
const WHY: [(&str, &str); 8] = [
    ("egress.address", "Something named is not an address like api.example.com or *.example.org"),
    ("egress.name", "A room is named with letters, digits and -"),
    ("egress.exists", "This room had its way out already"),
    ("egress.full", "No port is free"),
    ("egress.unknown", "The gate knows no such room"),
    ("egress.ticket", "The secrets for this room are not at the gate any more"),
    ("egress.no_gate", "The gate does not answer"),
    ("egress.failed", "The gate did not do it"),
];

fn talk(socket: &str, order: &Value) -> std::io::Result<Value> {
    let s = UnixStream::connect(socket)?;
    s.set_read_timeout(Some(Duration::from_secs(20)))?;
    s.set_write_timeout(Some(Duration::from_secs(20)))?;
    writeln!(&s, "{order}")?;
    let mut line = String::new();
    BufReader::new(&s).read_line(&mut line)?;
    Ok(serde_json::from_str(&line)?)
}

/// Give secrets to the gate, for whoever keeps them. They go straight there, and no operation carries them. None when it does not answer.
pub fn lend(socket: Option<&str>, l: &crate::Lend) -> Option<std::result::Result<crate::Lent, crate::Problem>> {
    let mut order = serde_json::to_value(l).ok()?;
    order["order"] = json!("lend");
    match serde_json::from_value(talk(socket.unwrap_or(SOCKET), &order).ok()?).ok()? {
        crate::Answer::Done(l) => Some(Ok(l)),
        crate::Answer::Problem(p) => Some(Err(p)),
    }
}

fn ask(cx: &Outbound, order: Value) -> Result<Value> {
    let settings = cx.settings();
    let socket = settings["socket"].as_str().unwrap_or(SOCKET);
    let mut said = talk(socket, &order).map_err(|e| {
        cx.log(Level::Warn, "egress.no_gate", json!({"why": e.to_string()}));
        Error::reason(Category::Unsupported, "egress.no_gate", "The gate does not answer, so there is no way out")
    })?;
    if said["problem"].is_object() {
        let (code, says) = (said["problem"]["code"].as_str().unwrap_or(""), said["problem"]["says"].as_str().unwrap_or(""));
        let reason = code.replace("gate.", "egress.");
        let reason = WHY.iter().map(|w| w.0).find(|w| *w == reason).unwrap_or("egress.failed");
        let category = match reason {
            "egress.address" | "egress.name" => Category::Invalid,
            "egress.exists" => Category::Conflict,
            "egress.unknown" => Category::NotFound,
            _ => Category::Unsupported,
        };
        return Err(Error::reason(category, reason, says));
    }
    Ok(said["done"].take())
}

pub struct Egress;
impl Plugin for Egress {
    fn manifest(&self) -> Manifest {
        let room = json!({"type": "string", "minLength": 1, "maxLength": 64});
        let int = json!({"type": "integer", "minimum": 0, "maximum": 9_007_199_254_740_991u64});
        let obj = |p: Value, r: &[&str]| json!({"type": "object", "additionalProperties": false, "properties": p, "required": r});
        let reasons = |of: &[&str]| -> Value { WHY.iter().filter(|w| of.contains(&w.0.trim_start_matches("egress."))).map(|w| (w.0.to_string(), json!(w.1))).collect::<serde_json::Map<_, _>>().into() };
        serde_json::from_value(json!({
            "manifest": 2, "id": "@nuah/egress", "publisher": "nuah", "version": "0.2.0", "name": "Ways out", "namespaces": ["egress"],
            "description": "Says which addresses foreign code may reach, and shows which it did. The program `nuah-gate` lets it out and is reached over a socket",
            "settings_schema": obj(json!({"socket": {"type": "string", "default": SOCKET, "title": "Socket of the gate", "x-tier": "operator", "x-apply": "live"}}), &[]),
            "permissions": {
                "egress.give": {"description": "Open a way out for a room (only plugins that have checked whose wish it is)", "default": ["plugin:@nuah/code-runs", "plugin:@nuah/package-store"]},
                "egress.see": {"description": "See which addresses a room called", "default": ["admin", "plugin:@nuah/code-runs", "plugin:@nuah/package-store"]}},
            "operations": {
                "egress.open": {"kind": "outbound", "permission": "egress.give", "description": "Give a room a port of its own that leads to the addresses in `reach` and nowhere else, until a time in milliseconds since 1970. With the `ticket` of secrets that were lent to the gate, those are used at their addresses, and `trust` holds the certificates the room has to take (PEM)",
                    "input": obj(json!({"for": room, "reach": {"type": "array", "maxItems": 100, "items": {"type": "string", "maxLength": 260}}, "until": int, "ticket": {"type": "string", "maxLength": 100}}), &["for", "reach", "until"]),
                    "output": obj(json!({"host": {"type": "string"}, "port": int, "trust": {"type": "string"}}), &["host", "port"]),
                    "effects": {"changes": "Opens a port at the gate", "external": "Nothing yet; the room may then call the addresses named", "recovery": "reversible", "undo": "egress.close", "retry": "unsafe", "cancel": "finishes"},
                    "reasons": reasons(&["address", "name", "exists", "full", "ticket", "no_gate", "failed"])},
                "egress.close": {"kind": "outbound", "permission": "egress.give", "description": "Close a room's way out and cut what is open. Twice is harmless",
                    "input": obj(json!({"for": room}), &["for"]), "output": obj(json!({}), &[]),
                    "effects": {"changes": "Closes the port", "external": "Cuts the connections of this room", "recovery": "irreversible", "retry": "safe", "cancel": "finishes"},
                    "reasons": reasons(&["no_gate", "failed"])},
                "egress.seen": {"kind": "outbound", "permission": "egress.see", "description": "Where a room went, up to a minute after it was closed: address, time and how much. Never what was sent",
                    "input": obj(json!({"for": room}), &["for"]),
                    "output": obj(json!({"more": int, "connections": {"type": "array", "items": obj(json!({"address": {"type": "string"}, "at": int, "sent": int, "received": int, "secrets": {"type": "array", "items": {"type": "string"}, "description": "Names of the secrets that were used"},
                        "refused": {"type": "string", "description": "Why it was not let through: not_named, not_public, port, not_found, not_understood, no_answer or too_many; at the address of a secret also not_trusted, certificate, only_read, not_readable or cut"}}), &["address", "at", "sent", "received"])}}), &["connections", "more"]),
                    "effects": {"changes": "Nothing", "external": "Asks the gate", "recovery": "irreversible", "retry": "safe", "cancel": "finishes"},
                    "reasons": reasons(&["unknown", "no_gate", "failed"])}
            }
        }))
        .expect("a valid manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.outbound("egress.open", |cx, i| ask(cx, json!({"order": "open", "room": i["for"], "reach": i["reach"], "until": i["until"], "ticket": i["ticket"]})));
        b.outbound("egress.close", |cx, i| ask(cx, json!({"order": "close", "room": i["for"]})));
        b.outbound("egress.seen", |cx, i| ask(cx, json!({"order": "seen", "room": i["for"]})));
    }
}
