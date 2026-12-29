// SPDX-License-Identifier: Apache-2.0
//! `@nuah/walls`: the point where a wall is plugged in, and the closed operations that start foreign code behind it. A wall is a plugin that
//! fills `walls.wall`; the first one in the operator's order is asked. Nobody but the plugins that check limits and rights may start a room.
#![recursion_limit = "256"]
use nuah_kernel::*;
use serde_json::{json, Value};

const POINT: &str = "walls.wall";

/// What a wall may answer instead, under these names whichever wall it is.
pub const WHY: [(&str, &str); 18] = [
    ("walls.none", "No wall is installed"),
    ("walls.not_proven", "The wall did not hold when it was tried, so nothing is started"),
    ("walls.no_answer", "The program that starts rooms does not answer"),
    ("walls.failed", "The room could not be started or looked at"),
    ("walls.invalid", "The room was asked for in a way that is not possible"),
    ("walls.full", "No room is free"),
    ("walls.no_disk", "There is not enough free disk for another room"),
    ("walls.room_exists", "A room of this name exists; each name is used once"),
    ("walls.room_missing", "There is no such room"),
    ("walls.room_building", "The room is being built"),
    ("walls.room_lost", "The room was started before its program began again, and does not run any more"),
    ("walls.room_working", "The room still runs"),
    ("walls.room_failed", "The room did not end well"),
    ("walls.set_missing", "There is no such package set"),
    ("walls.set_in_use", "A room uses this package set"),
    ("walls.set_nothing", "The room left no packages"),
    ("walls.set_not_clean", "The packages hold something that is not a plain file"),
    ("walls.too_big", "A result is too big"),
];
/// The error for whoever asked, from the last part of its name in [`WHY`].
pub fn refusal(why: &str, says: &str) -> Error {
    let name = WHY.iter().map(|w| w.0).find(|w| w.trim_start_matches("walls.") == why).unwrap_or("walls.failed");
    let category = match why {
        "invalid" => Category::Invalid,
        "room_exists" | "room_building" | "room_working" | "room_failed" | "set_in_use" => Category::Conflict,
        "room_missing" | "room_lost" | "set_missing" => Category::NotFound,
        _ => Category::Unsupported,
    };
    Error::reason(category, name, says)
}

fn obj(p: Value, r: &[&str]) -> Value {
    json!({"type": "object", "additionalProperties": false, "properties": p, "required": r})
}
fn chosen(tx: &mut Tx) -> Result<Value> {
    let first = tx.provided(POINT)?.into_iter().next().ok_or_else(|| refusal("none", "No wall is installed, so nothing is started"))?;
    let mut d = first["data"].clone();
    d["plugin"] = first["plugin"].clone();
    Ok(d)
}
fn ask(cx: &Outbound, order: &str, mut i: Value) -> Result<Value> {
    let wall = cx.call_as_self("walls.chosen", json!({}))?;
    i["order"] = json!(order);
    cx.call_as_self(wall["op"].as_str().unwrap_or(""), i).map_err(|e| {
        let why = e.reason.as_deref().and_then(|r| r.rsplit('.').next()).unwrap_or("failed");
        // what broke inside is for the log, not for whoever asked
        let says = if e.category == Category::Internal { "The room could not be started or looked at" } else { &e.message };
        refusal(why, says)
    })
}

pub struct Walls;
impl Plugin for Walls {
    fn manifest(&self) -> Manifest {
        let (text, int) = (json!({"type": "string"}), json!({"type": "integer", "minimum": 0, "maximum": 9_007_199_254_740_991u64}));
        let name = json!({"type": "string", "minLength": 1, "maxLength": 64});
        let texts = json!({"type": "array", "items": text});
        let files = json!({"type": "array", "items": obj(json!({"name": text, "data": {"type": "string", "description": "Its bytes in base64"}}), &["name", "data"])});
        let limits = obj(json!({"cores": {"type": "number"}, "memory_mb": int, "ms": int, "disk_mb": int, "processes": int}), &["cores", "memory_mb", "ms", "disk_mb", "processes"]);
        let ended = json!({"type": ["object", "null"], "additionalProperties": false, "required": ["code", "limit", "ms", "memory_mb"], "properties": {"code": {"type": ["integer", "null"], "minimum": 0, "maximum": 255, "description": "Null when a signal ended it"},
            "limit": {"type": ["string", "null"], "description": "time, memory, disk or processes"}, "ms": int, "memory_mb": int}});
        let stamps = json!({"type": "array", "description": "When the lines that begin in `log` were printed: pairs of the line, counted from 0 over all that was printed, and milliseconds since 1970. A line without one came with the line before it, at most a tenth of a second later", "items": {"type": "array", "items": int}});
        let state = obj(json!({"state": text, "log": text, "stamps": stamps, "next": int, "cut": {"type": "boolean"}, "ended": ended}), &["state", "log", "next", "cut", "ended"]);
        let room = obj(json!({"room": name}), &["room"]);
        let strength = json!({"type": "string", "enum": ["shared kernel", "own kernel"]});
        let tried = json!({"type": "array", "items": obj(json!({"what": text, "held": {"type": "boolean"}}), &["what", "held"])});
        let reasons: serde_json::Map<String, Value> = WHY.iter().map(|w| (w.0.to_string(), json!(w.1))).collect();
        let op = |about: &str, input: &Value, output: Value, changes: &str, undo: Option<&str>, retry: &str| {
            let mut effects = json!({"changes": changes, "external": "Asks the program that starts rooms", "recovery": if undo.is_some() { "reversible" } else { "irreversible" }, "retry": retry, "cancel": "finishes"});
            if let Some(u) = undo {
                effects["undo"] = json!(u);
            }
            json!({"kind": "outbound", "permission": "walls.start", "description": about, "input": input, "output": output, "effects": effects, "reasons": reasons})
        };
        let none = obj(json!({}), &[]);
        let mut about = op("Which wall is used, how strong it is, what it does not stop, and what it proved when it started", &none,
            obj(json!({"plugin": text, "strength": strength, "gaps": texts, "holds": {"type": "boolean"}, "tried": tried, "kernel": text}), &["plugin", "strength", "gaps", "holds", "tried", "kernel"]), "Nothing", None, "safe");
        about["permission"] = json!("walls.see");
        serde_json::from_value(json!({
            "manifest": 2, "id": "@nuah/walls", "publisher": "nuah", "version": "0.2.0", "name": "Walls", "namespaces": ["walls"],
            "description": "Starts foreign code behind the wall an operator chose, for the plugins that have checked whose it is",
            "requires": {"capabilities": ["call:walls.wall"], "extension_points": ["walls.wall@^1"]},
            "defines": {"extension_points": {"walls.wall": {"policy": "first", "version": "1.0.0", "input": none, "output": none,
                "description": "A way to keep foreign code apart; one for each plugin, the one with the highest priority is used. `op` (outbound, with the permission `walls.provide`) takes the input of `walls.start`, `follow`, `stop`, `collect`, `remove`, `rooms`, `seal`, `sets` or `forget` with that word as `order`, and `prove`; it answers with that operation's output, and refuses with the last part of its reasons (`<wall>.not_proven`)",
                "data": obj(json!({"strength": strength, "gaps": texts, "op": {"type": "string", "maxLength": 120}}), &["strength", "gaps", "op"])}}},
            "permissions": {
                "walls.start": {"description": "Start foreign code in a room, and look after it (only plugins that have checked limits and rights)", "default": ["plugin:@nuah/code-runs", "plugin:@nuah/package-store"]},
                "walls.see": {"description": "See which wall is used and what it proved", "default": ["admin"]},
                "walls.provide": {"description": "Ask a wall itself (only this plugin)", "default": ["plugin:@nuah/walls"]}},
            "operations": {
                "walls.chosen": {"kind": "query", "permission": "walls.provide", "description": "The wall that is used", "input": none, "output": {"type": "object", "additionalProperties": true}, "reasons": {"walls.none": "No wall is installed"}},
                "walls.about": about,
                "walls.start": op("Build a room, put the files into it and start the command. A name is used once", &obj(json!({"room": name, "command": texts, "files": files, "env": {"type": "array", "items": texts, "description": "Pairs of name and value"},
                    "packages": name, "way_out": obj(json!({"host": text, "port": int}), &["host", "port"]), "limits": limits, "results": texts}), &["room", "command", "limits"]), state.clone(), "Starts a room", Some("walls.remove"), "unsafe"),
                "walls.follow": op("What a room printed after `from`, or its end; waits for either at most `wait_ms`", &obj(json!({"room": name, "from": int, "wait_ms": {"type": "integer", "minimum": 0, "maximum": 50000}}), &["room"]), state.clone(), "Nothing", None, "safe"),
                "walls.stop": op("End everything in a room", &room, state, "Ends the room's programs", None, "safe"),
                "walls.collect": op("The files the room was to hand back. One that is a link, a pipe or too big is named in `refused` and not read", &room,
                    obj(json!({"files": files, "refused": {"type": "array", "items": obj(json!({"name": text, "code": text}), &["name", "code"])}}), &["files", "refused"]), "Nothing", None, "safe"),
                "walls.remove": op("End a room and leave nothing of it. Twice is harmless", &room, none.clone(), "Deletes the room and its files", None, "safe"),
                "walls.rooms": op("Every room there is, those of an earlier start too", &none, obj(json!({"rooms": {"type": "array", "items": obj(json!({"room": text, "state": text}), &["room", "state"])}}), &["rooms"]), "Nothing", None, "safe"),
                "walls.seal": op("Keep one folder of a room that ended well as a package set, which rooms can then only read. The first one of a name stays", &obj(json!({"room": name, "folder": name, "set": name}), &["room", "folder", "set"]), obj(json!({"size_mb": int}), &["size_mb"]), "Keeps a package set", Some("walls.forget"), "safe"),
                "walls.sets": op("The names of the package sets that are kept", &none, obj(json!({"sets": texts}), &["sets"]), "Nothing", None, "safe"),
                "walls.forget": op("Delete a package set that no room uses. Twice is harmless", &obj(json!({"set": name}), &["set"]), none.clone(), "Deletes a package set", None, "safe")
            }
        }))
        .expect("a valid manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("walls.chosen", |tx, _| chosen(tx));
        for order in ["start", "follow", "stop", "collect", "remove", "rooms", "seal", "sets", "forget"] {
            b.outbound(&format!("walls.{order}"), move |cx, i| ask(cx, order, i));
        }
        b.outbound("walls.about", |cx, _| {
            let wall = cx.call_as_self("walls.chosen", json!({}))?;
            let p = ask(cx, "prove", json!({}))?;
            Ok(json!({"plugin": wall["plugin"], "strength": wall["strength"], "gaps": wall["gaps"], "holds": p["holds"], "tried": p["tried"], "kernel": p["kernel"]}))
        });
    }
}
