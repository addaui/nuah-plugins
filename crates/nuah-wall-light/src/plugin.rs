// SPDX-License-Identifier: Apache-2.0
//! `@nuah/wall-light`: passes the orders of `@nuah/walls` on to *hand* and says what came back.
use crate::orders::{Collected, Problem, Proven};
use base64::{engine::general_purpose::STANDARD, Engine};
use nuah_kernel::*;
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

const SOCKET: &str = "/run/hand/hand.sock";
const OP: &str = "wall-light.order";

fn refusal(why: &str, says: &str) -> Error {
    let category = if why == "invalid" { Category::Invalid } else { Category::Unsupported };
    Error::reason(category, &format!("wall-light.{why}"), says)
}
fn invalid(says: &str) -> Error {
    refusal("invalid", says)
}
/// What *hand* says, under the names every wall uses.
fn told(p: Problem) -> Error {
    let why = match p.code.as_str() {
        "wall.not_proven" => "not_proven",
        "hand.invalid" => "invalid",
        "hand.full" => "full",
        "room.no_disk" => "no_disk",
        "room.exists" => "room_exists",
        "room.missing" => "room_missing",
        "room.building" => "room_building",
        "room.lost" => "room_lost",
        "room.working" => "room_working",
        "room.failed" => "room_failed",
        "set.missing" => "set_missing",
        "set.in_use" => "set_in_use",
        "set.nothing" => "set_nothing",
        "set.not_clean" => "set_not_clean",
        _ => "failed",
    };
    refusal(why, &p.says)
}

fn order(cx: &Outbound, mut i: Value) -> Result<Value> {
    let mut bytes = vec![];
    if let Some(files) = i.get_mut("files").and_then(Value::as_array_mut) {
        for f in files {
            let data = STANDARD.decode(f["data"].as_str().unwrap_or("")).map_err(|_| invalid("A file is not in base64"))?;
            *f = json!({"name": f["name"], "size": data.len()});
            bytes.extend(data);
        }
    }
    let settings = cx.settings();
    let socket = settings["socket"].as_str().unwrap_or(SOCKET);
    // keeping a set waits until all of it is on the disk
    let patience = Duration::from_millis(i["wait_ms"].as_u64().unwrap_or(0)) + Duration::from_secs(120);
    let talk = || -> std::io::Result<(Value, Vec<String>)> {
        let s = UnixStream::connect(socket)?;
        s.set_read_timeout(Some(patience))?;
        s.set_write_timeout(Some(patience))?;
        let mut line = i.to_string().into_bytes();
        line.push(b'\n');
        line.extend(&bytes);
        (&s).write_all(&line)?;
        let mut from = BufReader::new(&s);
        let mut line = String::new();
        from.read_line(&mut line)?;
        let said: Value = serde_json::from_str(&line)?;
        let mut data = vec![];
        if i["order"] == "collect" && said["done"].is_object() {
            for f in Collected::deserialize(&said["done"])?.files {
                let mut b = vec![];
                (&mut from).take(f.size).read_to_end(&mut b)?;
                if b.len() as u64 != f.size {
                    return Err(std::io::ErrorKind::UnexpectedEof.into());
                }
                data.push(STANDARD.encode(b));
            }
        }
        Ok((said, data))
    };
    let (mut said, data) = talk().map_err(|e| {
        cx.log(Level::Warn, "wall-light.no_answer", json!({"why": e.to_string()}));
        refusal("no_answer", "The program that starts rooms does not answer")
    })?;
    if said["problem"].is_object() {
        return Err(serde_json::from_value(said["problem"].take()).map_or_else(|e| Error::internal(e.to_string()), told));
    }
    let mut done = said["done"].take();
    match i["order"].as_str() {
        Some("collect") => {
            for (f, d) in done["files"].as_array_mut().into_iter().flatten().zip(data) {
                *f = json!({"name": f["name"], "data": d});
            }
        }
        Some("prove") => {
            let p: Proven = serde_json::from_value(done).map_err(|e| Error::internal(e.to_string()))?;
            let tried: Vec<Value> = p.tried.iter().map(|(what, held)| json!({"what": what, "held": held})).collect();
            done = json!({"holds": p.holds, "tried": tried, "kernel": p.kernel});
        }
        _ if done.is_null() => done = json!({}),
        _ => {}
    }
    Ok(done)
}

pub struct WallLight;
impl Plugin for WallLight {
    fn manifest(&self) -> Manifest {
        #[cfg(target_os = "linux")]
        let (strength, gaps) = (nuah_wall::strength(), nuah_wall::gaps());
        #[cfg(not(target_os = "linux"))]
        let (strength, gaps) = ("shared kernel", vec!["it works on Linux only"]);
        let reasons: serde_json::Map<String, Value> = nuah_walls::WHY.iter().map(|w| (w.0.replace("walls.", "wall-light."), json!(w.1))).collect();
        serde_json::from_value(json!({
            "manifest": 2, "id": "@nuah/wall-light", "publisher": "nuah", "version": "0.1.0", "name": "Light wall", "namespaces": ["wall-light"],
            "description": "Keeps foreign code apart with what Linux itself offers. The program `nuah-hand` does it and is reached over a socket. For people you trust: all rooms share one Linux",
            "requires": {"extension_points": ["walls.wall@^1"]},
            "provides": [{"extension_point": "walls.wall", "operations": [OP], "data": {"strength": strength, "gaps": gaps, "op": OP}}],
            "settings_schema": {"type": "object", "additionalProperties": false, "properties": {"socket": {"type": "string", "default": SOCKET, "title": "Socket of the program that starts rooms", "x-tier": "operator", "x-apply": "live"}}},
            "operations": {OP: {"kind": "outbound", "permission": "walls.provide", "description": "Pass an order on to the program that starts rooms (used by the walls)",
                "input": {"type": "object", "additionalProperties": true, "required": ["order"], "properties": {"order": {"type": "string"}}}, "output": {"type": "object", "additionalProperties": true},
                "effects": {"changes": "What the order says", "external": "Asks the program that starts rooms", "recovery": "irreversible", "retry": "unsafe", "cancel": "finishes"}, "reasons": reasons}}
        }))
        .expect("a valid manifest")
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("walls.wall", |_, _| Ok(json!({})));
        b.outbound(OP, |cx, i| order(cx, i));
    }
}
