// SPDX-License-Identifier: Apache-2.0
//! One feed about any item, newest first: what was said on it, what happened to it, and whatever else a plugin has to tell. This plugin keeps
//! nothing and knows no item: each source answers at the point `activity.source`, and only with what the person asking may see.

use nuah_kernel::*;
use serde_json::{json, Value};

const POINT: &str = "activity.source";

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

pub struct Activity;

impl Plugin for Activity {
    fn manifest(&self) -> Manifest {
        let item = json!({"type": "object", "required": ["type", "id"], "additionalProperties": false, "properties": {"type": {"type": "string", "minLength": 3, "maxLength": 80}, "id": {"type": "string", "minLength": 1, "maxLength": 200}}});
        let line = json!({"type": "object", "required": ["at", "source", "kind", "id"], "properties": {"at": {"type": "integer"}, "source": {"type": "string"}, "kind": {"type": "string"}, "id": {"type": "string"}, "actor": {"type": "string"}}});
        serde_json::from_value(json!({
            "id": "@nuah/activity", "version": "0.1.0", "name": "Activity", "namespaces": ["activity"],
            "description": "One feed about any item: comments on it, its history, and what other plugins tell, newest first",
            "requires": {"extension_points": ["activity.source@^1"]},
            "defines": {"extension_points": {"activity.source": {"policy": "many", "version": "1.0.0",
                "description": "The newest a plugin has to tell about an item before a moment, newest first and by id within a moment. With `tie`, also what is of exactly that moment and whose id sorts after it. `source` names who tells it; the rest of a line is its own. A plugin answers only with what the person asking may see, and null for an item it knows nothing of or may not speak of. `in` is what the item belongs to, where the caller knows it",
                "input": {"type": "object", "required": ["on", "limit"], "properties": {"on": item, "in": item, "before": {"type": ["integer", "null"]}, "tie": {"type": ["string", "null"]}, "limit": {"type": "integer"}}},
                "output": {"type": ["object", "null"], "required": ["items"], "properties": {"items": {"type": "array", "items": line}}}}}},
            "permissions": {"activity.read": {"description": "Read the feed of what you can see", "default": ["admin", "member"]}},
            "operations": {
                "activity.feed": {"kind": "query", "permission": "activity.read", "description": "The newest about an item, from every plugin that has something to tell; pass `next` as `before` for older ones (a time works too). `incomplete` when one of them failed",
                    "input": {"type": "object", "required": ["on"], "additionalProperties": false, "properties": {"on": item, "in": item, "before": {"type": ["integer", "string"], "maxLength": 300}, "limit": {"type": "integer", "minimum": 1, "maximum": 100}}},
                    "output": {"type": "object", "required": ["items"], "properties": {"items": {"type": "array", "items": line}, "next": {"type": ["string", "null"]}, "incomplete": {"type": "boolean"}}}}
            }
        }))
        .expect("a valid manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("activity.feed", |tx, i| {
            let limit = i["limit"].as_u64().unwrap_or(30) as usize;
            let mut ask = json!({"on": i["on"], "limit": limit + 1});
            if i["in"].is_object() {
                ask["in"] = i["in"].clone();
            }
            if let Some(at) = i["before"].as_i64() {
                ask["before"] = json!(at);
            } else if let Some(c) = i["before"].as_str() {
                let (at, id) = c.split_once(':').and_then(|(at, id)| Some((at.parse::<i64>().ok()?, id))).ok_or_else(|| Error::invalid("before", "is not a place in this feed"))?;
                ask["before"] = json!(at);
                ask["tie"] = json!(id);
            }
            let (mut items, mut known, mut incomplete) = (Vec::<Value>::new(), false, false);
            for a in tx.extension_call(POINT, ask)?.as_array().into_iter().flatten() {
                if a["ok"] != true {
                    incomplete = true;
                } else if let Some(some) = a["output"]["items"].as_array() {
                    known = true;
                    items.extend(some.iter().cloned());
                }
            }
            if !known && !incomplete {
                return Err(Error::not_found("item"));
            }
            items.sort_by(|a, b| b["at"].as_i64().cmp(&a["at"].as_i64()).then_with(|| text(a, "id").cmp(text(b, "id"))));
            let more = items.len() > limit;
            items.truncate(limit);
            let next = items.last().filter(|_| more).map(|x| format!("{}:{}", x["at"], text(x, "id")));
            Ok(json!({"items": items, "next": next, "incomplete": incomplete}))
        });
    }
}
