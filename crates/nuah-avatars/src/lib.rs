// SPDX-License-Identifier: Apache-2.0
//! Avatars (Numas ADR 0162). The engine defines the Browser point `avatars.generator`, whose providers draw inside a box a Face owns,
//! and keeps each person's saved avatars: a recipe (the generator and its settings) and stills (a small picture per state, made by
//! the client that saved it), so a client that cannot run a generator still shows the right face.
use nuah_kernel::*;
use serde_json::{json, Map, Value};

pub struct Avatars;

pub const ITEMS: &str = "avatars.items";
pub const POINT: &str = "avatars.generator";
/// What an avatar can show; a generator draws what it supports and the engine falls back to a nearer one.
pub const STATES: [&str; 10] = ["idle", "listening", "thinking", "working", "writing", "speaking", "waiting", "success", "failed", "asleep"];
const MAX_SETTINGS: usize = 200_000;
const MAX_STILL: usize = 90_000;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

/// What an avatar belongs to, as `kind:id` (for example `agent:1a2b`).
pub fn valid_ref(r: &str) -> bool {
    r.split_once(':').is_some_and(|(kind, id)| {
        !kind.is_empty() && kind.len() <= 30 && kind.chars().all(|c| c.is_ascii_lowercase()) && !id.is_empty() && id.len() <= 100 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    })
}

/// A still is a small picture carried inline.
pub fn valid_still(v: &str) -> bool {
    v.len() <= MAX_STILL
        && ["data:image/png;base64,", "data:image/webp;base64,", "data:image/jpeg;base64,"].iter().any(|p| v.strip_prefix(p).is_some_and(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_alphanumeric() || "+/=".contains(c))))
}

fn reference(v: &Value, k: &str) -> Result<String> {
    let r = s(v, k);
    if valid_ref(r) { Ok(r.to_string()) } else { Err(Error::invalid(k, "is not what an avatar can belong to, as kind:id").with_reason("avatars.bad_ref")) }
}

/// A record as a client reads it: every still, or only the one shown when nothing is happening.
fn view(body: &Value, all: bool) -> Value {
    let stills: Map<String, Value> = body["stills"].as_object().into_iter().flatten().filter(|(k, _)| all || k.as_str() == "idle").map(|(k, v)| (k.clone(), v.clone())).collect();
    json!({"generator": body["generator"], "settings": body["settings"], "stills": stills, "updated": body["updated"]})
}

impl Plugin for Avatars {
    fn manifest(&self) -> Manifest {
        let by_ref = json!({"type": "object", "required": ["for"], "properties": {"for": {"type": "string", "maxLength": 140}}, "additionalProperties": false});
        serde_json::from_value(json!({
            "id": "@nuah/avatars", "version": "0.1.0", "name": "Avatars", "namespaces": ["avatars"],
            "description": "Avatars that react to what is happening, drawn by generator plugins, saved so every client can show them",
            "defines": {"extension_points": {"avatars.generator": {"policy": "many", "version": "1.0.0", "browser": true, "input": {"type": "object"}, "data": {"type": "object"},
                "description": "A generator of avatars (ADR 0162). Its Browser module exports `generators(host)`, answering [{id, title, description, states, initial(seed), random?(seed), builder?(el, props), prepare?(settings), draw?(g, frame) | mount?(el, frame) with still(frame, px)}], and may export `manage(el, host, changed)` for what an administrator installs"}}},
            "data": {"schema": {"version": 1, "collections": {"avatars.items": {"type": "object", "per_subject": true, "required": ["generator", "settings"], "properties": {
                "generator": {"type": "string", "maxLength": 100}, "settings": {"type": "object"}, "stills": {"type": "object"}, "updated": {"type": "integer"}}}}}},
            "permissions": {"avatars.use": {"description": "Keep your avatars", "default": ["admin", "member"]}},
            "operations": {
                "avatars.save": {"kind": "command", "permission": "avatars.use", "description": "Keep the avatar of one thing of yours: its recipe and stills",
                    "input": {"type": "object", "required": ["for", "generator", "settings"], "properties": {"for": {"type": "string", "maxLength": 140}, "generator": {"type": "string", "minLength": 1, "maxLength": 100}, "settings": {"type": "object"}, "stills": {"type": "object"}}, "additionalProperties": false},
                    "reasons": {"avatars.bad_ref": "An avatar belongs to a kind and an id", "avatars.too_big": "The avatar's settings or pictures are too large", "avatars.bad_still": "A still is a small PNG, WebP or JPEG picture for a known state"}},
                "avatars.many": {"kind": "query", "permission": "avatars.use", "description": "Your avatars of these things; with `stills`, every still and not only the resting one",
                    "input": {"type": "object", "required": ["for"], "properties": {"for": {"type": "array", "maxItems": 200, "items": {"type": "string", "maxLength": 140}}, "stills": {"type": "boolean"}}, "additionalProperties": false}},
                "avatars.copy": {"kind": "command", "permission": "avatars.use", "description": "Give another thing of yours the same avatar; nothing happens when the first has none",
                    "input": {"type": "object", "required": ["from", "to"], "properties": {"from": {"type": "string"}, "to": {"type": "string"}}, "additionalProperties": false}, "reasons": {"avatars.bad_ref": "An avatar belongs to a kind and an id"}},
                "avatars.remove": {"kind": "command", "permission": "avatars.use", "input": by_ref}
            }
        }))
        .expect("the avatars manifest")
    }
    fn bind(&self, b: &mut Bindings) {
        b.op("avatars.save", |tx, i| {
            let r = reference(&i, "for")?;
            if i["settings"].to_string().len() > MAX_SETTINGS {
                return Err(Error::invalid("settings", "are too large").with_reason("avatars.too_big"));
            }
            let stills = i["stills"].as_object().cloned().unwrap_or_default();
            if !stills.iter().all(|(k, v)| STATES.contains(&k.as_str()) && v.as_str().is_some_and(valid_still)) {
                return Err(Error::invalid("stills", "are small PNG, WebP or JPEG pictures, one for a known state").with_reason("avatars.bad_still"));
            }
            let body = json!({"generator": i["generator"], "settings": i["settings"], "stills": stills, "updated": tx.now()});
            let d = tx.put(ITEMS, &r, body, Expect::Any)?;
            Ok(view(&d.body, true))
        });
        b.op("avatars.many", |tx, i| {
            let mut out = Map::new();
            for r in i["for"].as_array().into_iter().flatten().filter_map(|v| v.as_str()).filter(|r| valid_ref(r)) {
                if let Some(d) = tx.get(ITEMS, r)? {
                    out.insert(r.to_string(), view(&d.body, i["stills"] == true));
                }
            }
            Ok(json!({"avatars": out}))
        });
        b.op("avatars.copy", |tx, i| {
            let (from, to) = (reference(&i, "from")?, reference(&i, "to")?);
            let Some(d) = tx.get(ITEMS, &from)? else { return Ok(json!({"copied": false})) };
            tx.put(ITEMS, &to, d.body, Expect::Any)?;
            Ok(json!({"copied": true}))
        });
        b.op("avatars.remove", |tx, i| {
            let r = reference(&i, "for")?;
            Ok(json!({"removed": tx.delete(ITEMS, &r)?}))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_an_avatar_belongs_to_and_its_stills_are_checked() {
        assert!(valid_ref("agent:ab12-_") && !valid_ref("agent") && !valid_ref("Agent:1") && !valid_ref("agent:../x") && !valid_ref("agent:"));
        assert!(valid_still("data:image/webp;base64,AAAA"));
        for bad in ["data:image/svg+xml;base64,AAAA", "https://example.com/a.png", "data:image/png;base64,", "data:image/png;base64,<x>"] {
            assert!(!valid_still(bad), "{bad}");
        }
        assert!(!valid_still(&format!("data:image/png;base64,{}", "A".repeat(MAX_STILL))));
    }
}
