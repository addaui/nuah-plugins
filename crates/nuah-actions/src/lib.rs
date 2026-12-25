// SPDX-License-Identifier: Apache-2.0
//! One list of things that can be done: "add a task", "send me a message". Any plugin adds its own at the point `actions.action`, and
//! whatever starts work for a person (a schedule, a rule, a button) offers the whole list without knowing who is in it. Doing one runs the
//! provider's own Operation as the person, with the rights they have then, and is written down for them.
//!
//! This plugin starts nothing by itself: when to do something is the job of whoever asks.

#![recursion_limit = "256"]

use nuah_kernel::*;
use serde_json::{json, Value};

pub const LOG: &str = "actions.log";
/// How many entries of the history a person keeps.
pub const KEEP: usize = 200;
/// An entry still running after this long lost its end: the instance stopped in the middle.
const LOST_MS: i64 = 60 * 60 * 1000;

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

fn short(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// What this person may have done, in the order the plugins offer it. An action of a plugin that does not hand over the Operation, or that
/// the operator did not grant, or that the person may not use, is not in the list. The same holds for each Operation its work needs later:
/// that one may be of another plugin, so its owner must hand it over here itself, and it is named in its owner's words.
fn offered(tx: &mut Tx) -> Result<Vec<Value>> {
    let may = tx.callable();
    let mut out: Vec<Value> = vec![];
    for p in tx.provided("actions.action")? {
        for a in p["data"]["actions"].as_array().into_iter().flatten() {
            let mine = may.iter().any(|o| p["plugin"] == o["plugin"] && a["operation"] == o["operation"]);
            let later = a["later"].as_array().into_iter().flatten();
            let later: Option<Vec<Value>> = later.map(|op| may.iter().find(|o| o["operation"] == *op).map(|o| json!({"operation": op, "plugin": o["plugin"], "description": text(o, "description")}))).collect();
            let Some(later) = later.filter(|_| mine) else { continue };
            if !out.iter().any(|o| o["id"] == a["id"]) {
                let mut a = a.clone();
                a["plugin"] = p["plugin"].clone();
                a["later"] = json!(later);
                out.push(a);
            }
        }
    }
    Ok(out)
}

/// The action and what its Operation is given: the words asked for, all that are needed, and the ones the provider fixed.
fn ready(tx: &mut Tx, i: &Value) -> Result<(Value, Value)> {
    let id = text(i, "action");
    let Some(a) = offered(tx)?.into_iter().find(|a| a["id"] == id) else {
        return Err(Error::not_found("action").with_reason("actions.gone"));
    };
    let mut words = i["input"].as_object().cloned().unwrap_or_default();
    let fields: Vec<&Value> = a["fields"].as_array().into_iter().flatten().collect();
    if let Some(k) = words.keys().find(|k| !fields.iter().any(|f| f["name"] == k.as_str())) {
        return Err(Error::invalid(k, "is not something this action asks for").with_reason("actions.unknown_field"));
    }
    words.retain(|_, v| !v.is_null() && v.as_str().is_none_or(|s| !s.trim().is_empty()));
    if let Some(f) = fields.iter().find(|f| f["required"] == true && !words.contains_key(text(f, "name"))) {
        return Err(Error::invalid(text(f, "name"), "is needed").with_reason("actions.missing"));
    }
    if let Some(fixed) = a["fixed"].as_object() {
        words.extend(fixed.clone());
    }
    Ok((a, Value::Object(words)))
}

fn view(d: &Doc, now: Millis) -> Value {
    let b = &d.body;
    let mut v = json!({"id": d.id, "action": b["action"], "title": b["title"], "from": b["from"], "from_id": b["from_id"], "from_name": b["from_name"], "status": b["status"], "why": b["why"], "at": b["at"], "finished": b["finished"]});
    if b["status"] == "running" && now - b["at"].as_i64().unwrap_or(now) > LOST_MS {
        v["status"] = json!("unknown");
    }
    v
}

/// Write one entry down and let the oldest go.
fn note(tx: &mut Tx, i: &Value, title: &str) -> Result<String> {
    let mut body = json!({"action": text(i, "action"), "title": short(title, 200), "status": i["status"], "at": tx.now()});
    for (k, n) in [("key", 200), ("from", 60), ("from_id", 100), ("from_name", 200), ("why", 300)] {
        if !text(i, k).is_empty() {
            body[k] = json!(short(text(i, k), n));
        }
    }
    let id = tx.create(LOG, body)?.id;
    let old = tx.query(LOG, &Query::new().desc("at").offset(KEEP).limit(50))?;
    for d in old.items {
        tx.delete(LOG, &d.id)?;
    }
    Ok(id)
}

pub struct Actions;

impl Plugin for Actions {
    fn manifest(&self) -> Manifest {
        let from = json!({"type": "string", "maxLength": 200});
        serde_json::from_value(json!({
            "id": "@nuah/actions", "version": "0.1.0", "name": "Actions", "namespaces": ["actions"],
            "description": "One list of things that can be done for you, filled by any plugin, and what was done",
            "requires": {"capabilities": ["call:actions.action"], "extension_points": ["actions.action@^1"]},
            "defines": {"extension_points": {"actions.action": {"policy": "many", "version": "1.0.0", "input": {"type": "object"},
                "description": "Things a plugin can do for a person, declared without code. `operation` is the plugin's own and stands under `operations` of the entry too; it runs only when the operator granted it. It is given the words of `fields` the person filled in, and `fixed`. A field of type `choice` gets its choices from a query: {operation, at, value, title}. `later` names the Operations that work it starts goes on with after it has answered: whoever does the action at a time or by a rule shows them to the person and has them approved with it. Each stands under `operations` in an entry of the plugin that owns it",
                "data": {"type": "object", "required": ["actions"], "properties": {"actions": {"type": "array", "maxItems": 50, "items": {"type": "object", "required": ["id", "operation", "title"], "additionalProperties": false, "properties": {
                    "id": {"type": "string", "minLength": 3, "maxLength": 120}, "operation": {"type": "string"}, "title": {"type": "string", "maxLength": 100}, "description": {"type": "string", "maxLength": 300}, "icon": {"type": "string", "maxLength": 40},
                    "fixed": {"type": "object"}, "later": {"type": "array", "maxItems": 10, "items": {"type": "string"}},
                    "fields": {"type": "array", "maxItems": 20, "items": {"type": "object", "required": ["name", "title", "type"], "additionalProperties": false, "properties": {
                        "name": {"type": "string"}, "title": {"type": "string", "maxLength": 100}, "type": {"type": "string", "enum": ["text", "long", "choice"]}, "required": {"type": "boolean"},
                        "choices": {"type": "object", "required": ["operation", "at", "value", "title"], "additionalProperties": false, "properties": {"operation": {"type": "string"}, "at": {"type": "string"}, "value": {"type": "string"}, "title": {"type": "string"}}}}}}}}}}}}}},
            "permissions": {"actions.use": {"description": "Have things done for you, and see what was done", "default": ["admin", "member"]}},
            "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/actions.json")).expect("the schema file is JSON")},
            "operations": {
                "actions.list": {"kind": "query", "permission": "actions.use", "description": "What can be done for you, with the words each needs, and what its work goes on to do `later`", "output": {"type": "object", "required": ["actions"], "properties": {"actions": {"type": "array", "items": {"type": "object", "required": ["id", "title", "plugin", "later"], "properties": {"later": {"type": "array", "items": {"type": "object", "required": ["operation", "plugin", "description"], "properties": {"operation": {"type": "string"}, "plugin": {"type": "string"}, "description": {"type": "string"}}}}, "id": {"type": "string"}, "plugin": {"type": "string"}, "operation": {"type": "string"}, "title": {"type": "string"}, "description": {"type": "string"}, "icon": {"type": "string"}, "fields": {"type": "array", "items": {"type": "object", "required": ["name", "title", "type"], "properties": {"name": {"type": "string"}, "title": {"type": "string"}, "type": {"type": "string", "enum": ["text", "long", "choice"]}, "required": {"type": "boolean"}, "choices": {"type": "object", "required": ["operation", "at", "value", "title"], "properties": {"operation": {"type": "string"}, "at": {"type": "string"}, "value": {"type": "string"}, "title": {"type": "string"}}}}}}}}}}}},
                "actions.check": {"kind": "query", "output": {"type": "object", "required": ["title", "later"], "properties": {"title": {"type": "string"}, "later": {"type": "array", "items": {"type": "object", "required": ["operation", "plugin", "description"], "properties": {"operation": {"type": "string"}, "plugin": {"type": "string"}, "description": {"type": "string"}}}}}}, "permission": "actions.use", "description": "Whether an action can be done with these words, without doing it, and what its work goes on to do `later`",
                    "input": {"type": "object", "required": ["action"], "properties": {"action": {"type": "string"}, "input": {"type": "object"}}, "additionalProperties": false},
                    "reasons": {"actions.gone": "Nothing here does that any more, or you may not use it", "actions.missing": "A word this action needs is empty", "actions.unknown_field": "This action does not ask for that"}},
                "actions.run": {"kind": "outbound", "output": {"type": "object", "required": ["status"], "properties": {"status": {"type": "string", "enum": ["done", "failed", "repeated"]}, "why": {"type": "string"}}}, "permission": "actions.use", "description": "Do it now, as you, and write it down. The same `key` is done once. Answers {status: done | failed | repeated, why}",
                    "input": {"type": "object", "required": ["action"], "properties": {"action": {"type": "string"}, "input": {"type": "object"}, "key": from, "from": from, "from_id": from, "from_name": from}, "additionalProperties": false}},
                "actions.note": {"kind": "command", "output": {"type": "object"}, "permission": "actions.use", "description": "Write down in your own history that something was started, finished or left out (used by actions.run, and by what decides not to do something)",
                    "input": {"type": "object", "required": ["status"], "properties": {"id": {"type": "string"}, "action": {"type": "string"}, "input": {"type": "object"}, "status": {"type": "string", "enum": ["running", "done", "failed", "skipped"]}, "why": {"type": "string"}, "key": from, "from": from, "from_id": from, "from_name": from}, "additionalProperties": false}},
                "actions.history": {"kind": "query", "permission": "actions.use", "description": "What was done for you, newest first; `from_id` for one schedule or rule",
                    "input": {"type": "object", "properties": {"from_id": {"type": "string"}, "limit": {"type": "integer", "minimum": 1, "maximum": 500}}, "additionalProperties": false}, "output": {"type": "object", "required": ["done"], "properties": {"done": {"type": "array", "items": {"type": "object", "required": ["id", "status", "at"], "properties": {"id": {"type": "string"}, "status": {"type": "string", "enum": ["running", "done", "failed", "skipped", "unknown"]}, "at": {"type": "integer"}, "action": {"type": ["string", "null"]}, "title": {"type": ["string", "null"]}, "why": {"type": ["string", "null"]}, "from": {"type": ["string", "null"]}, "from_id": {"type": ["string", "null"]}, "from_name": {"type": ["string", "null"]}}}}}}}
            }
        }))
        .expect("a valid manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("actions.list", |tx, _| Ok(json!({"actions": offered(tx)?})));
        b.op("actions.check", |tx, i| {
            let (a, _) = ready(tx, &i)?;
            Ok(json!({"title": a["title"], "later": a["later"]}))
        });
        b.op("actions.note", |tx, i| {
            // the end of one that was started
            if let Some(id) = i.get("id").and_then(|x| x.as_str()) {
                let mut d = tx.get(LOG, id)?.ok_or_else(|| Error::not_found("entry"))?;
                d.body["status"] = i["status"].clone();
                d.body["finished"] = json!(tx.now());
                if !text(&i, "why").is_empty() {
                    d.body["why"] = json!(short(text(&i, "why"), 300));
                }
                tx.put(LOG, id, d.body, Expect::Any)?;
                return Ok(json!({"id": id}));
            }
            if i["status"] != "running" {
                let title = offered(tx)?.into_iter().find(|a| a["id"] == i["action"]).map(|a| text(&a, "title").to_string()).unwrap_or_default();
                return Ok(json!({"id": note(tx, &i, &title)?}));
            }
            // looked up and written in one transaction, so one key starts once
            let (a, input) = ready(tx, &i)?;
            let key = text(&i, "key");
            if !key.is_empty() && !tx.query(LOG, &Query::new().eq("key", key).limit(1))?.items.is_empty() {
                return Ok(json!({"repeated": true}));
            }
            let id = note(tx, &i, text(&a, "title"))?;
            Ok(json!({"id": id, "operation": a["operation"], "input": input}))
        });
        b.outbound("actions.run", |cx, i| {
            let mut start = i.clone();
            start["status"] = json!("running");
            let s = cx.call("actions.note", start)?;
            if s["repeated"] == true {
                return Ok(json!({"status": "repeated"}));
            }
            let (status, why) = match cx.call(text(&s, "operation"), s["input"].clone()) {
                Ok(_) => ("done", String::new()),
                Err(e) => ("failed", e.message),
            };
            cx.call("actions.note", json!({"id": s["id"], "status": status, "why": why}))?;
            Ok(json!({"status": status, "why": why}))
        });
        b.op("actions.history", |tx, i| {
            let mut q = Query::new().desc("at").limit(i["limit"].as_u64().unwrap_or(50) as usize);
            if let Some(f) = i.get("from_id").and_then(|f| f.as_str()) {
                q = q.eq("from_id", f);
            }
            let now = tx.now();
            Ok(json!({"done": tx.query(LOG, &q)?.items.iter().map(|d| view(d, now)).collect::<Vec<_>>()}))
        });
    }
}
