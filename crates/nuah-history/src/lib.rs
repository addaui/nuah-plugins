// SPDX-License-Identifier: Apache-2.0
//! What happened to any item, by whom and when. This plugin knows no item: a plugin says at the point `history.event` which events are worth
//! remembering and what each is about. Who may not see an item (`@nuah/access`) reads nothing of its history, and since a history tells more than
//! the item does, whoever keeps it says at the point `history.item` which of the others may.
//!
//! An item may belong to a whole (a task to its project). The whole decides who reads, and can be read with everything in it.

use nuah_kernel::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub const ENTRIES: &str = "history.entries";
const EVENTS: &str = "history.event";
const ITEM: &str = "history.item";
const ID: &str = "@nuah/history";
const MINUTE: i64 = 60_000;

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

fn named(kind: &str, id: &str) -> Option<String> {
    let ok = kind.split_once('.').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty()) && !kind.contains(':') && !id.is_empty();
    ok.then(|| format!("{kind}:{id}"))
}

/// An item as it is asked for. A kind is a word, a dot and a word, and never holds what parts it from the id in a key.
fn key(item: &Value) -> Result<String> {
    named(text(item, "type"), text(item, "id")).ok_or_else(|| Error::invalid("type", "names the kind of an item as plugin.kind"))
}

fn item_of(key: &str) -> Value {
    let (kind, id) = key.split_once(':').unwrap_or_default();
    json!({"type": kind, "id": id})
}

/// The item an event names where the declaration says: an id, or an object with one and perhaps its own type.
fn found(says: &Value, data: &Value) -> Option<String> {
    item_at(says, at_path(says, data))
}

/// The same where the event names a list of them.
fn found_all(says: &Value, data: &Value) -> Vec<String> {
    at_path(says, data).as_array().into_iter().flatten().filter_map(|at| item_at(says, at)).collect()
}

fn at_path<'a>(says: &Value, data: &'a Value) -> &'a Value {
    text(says, "path").split('.').fold(data, |v, k| &v[k])
}

fn item_at(says: &Value, at: &Value) -> Option<String> {
    let kind = says["type"].as_str().or_else(|| at["type"].as_str())?;
    named(kind, at.as_str().or_else(|| at["id"].as_str())?)
}

fn short(v: &str) -> String {
    format!("{:x}", Sha256::digest(v.as_bytes()))[..8].to_string()
}

/// What an item belonged to when something last happened to it.
fn last_in(tx: &Tx, on: &str) -> Result<Option<Value>> {
    Ok(tx.query(ENTRIES, &Query::new().eq("on", on).desc("at").limit(1))?.items.first().map(|d| item_of(text(&d.body, "in"))))
}

/// Nothing for one who may not read here: a plugin that asks learns no more than that.
fn open(got: Result<Value>) -> Result<Option<Value>> {
    match got {
        Err(e) if matches!(e.category, Category::NotFound | Category::Denied) => Ok(None),
        got => got.map(Some),
    }
}

pub struct History;

impl Plugin for History {
    fn manifest(&self) -> Manifest {
        let item = json!({"type": "object", "required": ["type", "id"], "additionalProperties": false, "properties": {"type": {"type": "string", "minLength": 3, "maxLength": 80}, "id": {"type": "string", "minLength": 1, "maxLength": 200}}});
        let place = json!({"type": "object", "required": ["path"], "additionalProperties": false, "properties": {"type": {"type": "string"}, "path": {"type": "string"}}});
        let entry = json!({"type": "object", "required": ["id", "in", "on", "kind", "actor", "at"], "properties": {"id": {"type": "string"}, "in": item, "on": item, "kind": {"type": "string"}, "actor": {"type": "string"}, "at": {"type": "integer"}, "data": {"type": "object"}}});
        serde_json::from_value(json!({
            "id": ID, "version": "0.2.0", "name": "History", "namespaces": ["history"],
            "description": "What happened to any item, by whom and when. Whoever keeps the item says who may read it",
            "requires": {"plugins": [nuah_access::ID], "capabilities": ["call:@nuah/access:access.may"], "extension_points": ["history.item@^1"]},
            "defines": {"extension_points": {
                "history.event": {"policy": "many", "version": "1.1.0",
                    "description": "Events worth remembering. For each `kind`: `on`, where the event names the item it happened to (a `path` into what it says, and the item's `type` unless the event tells it), and `in`, the same for the whole the item belongs to. An event that names neither is not kept. With `merge`, what one person does to one item within so many minutes is one entry; with `forget`, the event ends the item, and its history with everything in it goes; `also` names a list of others that end with it. `keep` names the fields of what the event says that are kept, `[]` none: without it all are. With `elsewhere`, another plugin tells it in a feed of the item (a comment), so the history leaves it out there. An event marked `cascade` is part of another one and is not kept",
                    "input": {"type": "object"}, "data": {"type": "object", "required": ["events"], "properties": {"events": {"type": "array", "items": {"type": "object", "required": ["kind", "on"], "additionalProperties": false, "properties": {
                        "kind": {"type": "string"}, "on": place, "in": place, "merge": {"type": "integer", "minimum": 1, "maximum": 1440}, "forget": {"type": "boolean"}, "also": place, "keep": {"type": "array", "maxItems": 50, "items": {"type": "string"}}, "elsewhere": {"type": "boolean"}}}}}}},
                "history.item": {"policy": "first", "version": "1.0.0",
                    "description": "Whether the person asking, who may see the item, may also read its history and that of everything in it. It tells more than the item does: who did what, and what is gone. A plugin answers `{}` for an item it keeps when they may, and null for any other and when they may not. It can only take away: whoever may not see the item (`access.item`) is refused before this is asked",
                    "input": {"type": "object", "required": ["on"], "properties": {"on": item}}, "output": {"type": ["object", "null"]}}}},
            "provides": [{"extension_point": "activity.source", "optional": true}, {"extension_point": "exports.part", "optional": true, "data": {"parts": ["history"]}}],
            "permissions": {
                "history.read": {"description": "Read the history of what you look after", "default": ["admin", "member"]},
                "history.import": {"description": "Bring in history written elsewhere: whoever holds this can say anyone did anything", "default": []}},
            "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/history.json")).expect("the schema file is JSON")},
            "listeners": [{"id": "history.record", "on": ["*"], "handler": "history.record", "optional": true}],
            "operations": {
                "history.list": {"kind": "query", "permission": "history.read", "description": "What happened to an item and to everything in it, newest first; with `on`, only what happened to that one of them. Go on with `next` as `before`, or pass over the newest `skip`",
                    "input": {"type": "object", "required": ["in"], "additionalProperties": false, "properties": {"in": item, "on": item, "without": {"type": "array", "maxItems": 200, "items": {"type": "string"}, "description": "Kinds to leave out; `name.*` for all that begin so"},
                        "before": {"type": ["integer", "string"], "maxLength": 300, "description": "A time, or `next` of the page before"}, "skip": {"type": "integer", "minimum": 0}, "limit": {"type": "integer", "minimum": 1, "maximum": 1000}}},
                    "output": {"type": "object", "required": ["entries"], "properties": {"entries": {"type": "array", "items": entry}, "next": {"type": ["string", "null"]}}}},
                "history.import": {"kind": "command", "permission": "history.import", "description": "Bring in entries written elsewhere as they are. One that is already here is left alone, so it is safe to repeat",
                    "input": {"type": "object", "required": ["entries"], "additionalProperties": false, "properties": {"entries": {"type": "array", "maxItems": 2000, "items": entry}}},
                    "output": {"type": "object", "required": ["imported"], "properties": {"imported": {"type": "integer"}}}}
            }
        }))
        .expect("a valid manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("history.list", |tx, i| {
            let whole = key(&i["in"])?;
            if nuah_access::may(tx, &i["in"])?.is_none() || tx.extension_call(ITEM, json!({"on": i["in"]}))?.is_null() {
                return Err(Error::not_found("item"));
            }
            let mut q = Query::new().eq("in", whole.as_str());
            if i["on"].is_object() {
                q = q.eq("on", key(&i["on"])?.as_str());
            }
            let out: Vec<&str> = i["without"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).collect();
            let wanted = |d: &Doc| !out.iter().any(|w| w.strip_suffix('*').map_or(text(&d.body, "kind") == *w, |p| text(&d.body, "kind").starts_with(p)));
            let limit = i["limit"].as_u64().unwrap_or(100) as usize;
            let mut rows: Vec<Doc> = vec![];
            let mut older = q.clone();
            if let Some(at) = i["before"].as_i64() {
                older = q.lt("at", at);
            } else if let Some(c) = i["before"].as_str() {
                let (at, id) = c.split_once(':').and_then(|(at, id)| Some((at.parse::<i64>().ok()?, id))).ok_or_else(|| Error::invalid("before", "is not a place in this list"))?;
                // the rest of the moment the page before stopped in
                let mut from = Some(0);
                while let Some(n) = from {
                    let page = tx.query(ENTRIES, &q.clone().eq("at", at).limit(1000).offset(n))?;
                    rows.extend(page.items.into_iter().filter(|d| d.id.as_str() > id && wanted(d)));
                    from = page.next;
                }
                rows.sort_by(|a, b| a.id.cmp(&b.id));
                older = q.lt("at", at);
            }
            let mut from = Some(i["skip"].as_u64().unwrap_or(0) as usize);
            while let Some(n) = from.filter(|_| rows.len() <= limit) {
                let page = tx.query(ENTRIES, &older.clone().desc("at").limit((limit + 1).min(1000)).offset(n))?;
                rows.extend(page.items.into_iter().filter(|d| wanted(d)));
                from = page.next;
            }
            let next = if rows.len() > limit { json!(format!("{}:{}", rows[limit - 1].body["at"], rows[limit - 1].id)) } else { Value::Null };
            rows.truncate(limit);
            Ok(json!({"next": next, "entries": rows.iter().map(|d| {
                let b = &d.body;
                json!({"id": d.id, "in": item_of(text(b, "in")), "on": item_of(text(b, "on")), "kind": b["kind"], "actor": b["actor"], "at": b["at"], "data": if b["data"].is_object() { b["data"].clone() } else { json!({}) }})
            }).collect::<Vec<_>>()}))
        });
        // What happened to an item, for a feed about it. It is read through the whole it belongs to: the one the caller names, or where it was last.
        b.provide("activity.source", |tx, i| {
            let on = key(&i["on"])?;
            let whole = if i["in"].is_object() { Some(i["in"].clone()) } else { last_in(tx, &on)? };
            let Some(whole) = whole else { return Ok(Value::Null) };
            let mut without = vec![];
            for p in tx.provided(EVENTS)? {
                without.extend(p["data"]["events"].as_array().into_iter().flatten().filter(|e| e["elsewhere"] == true).map(|e| e["kind"].clone()));
            }
            let mut ask = json!({"in": whole, "on": i["on"], "without": without, "limit": i["limit"]});
            if let Some(at) = i["before"].as_i64() {
                ask["before"] = i["tie"].as_str().map_or(json!(at), |id| json!(format!("{at}:{id}")));
            }
            Ok(open(tx.call("history.list", ask))?.map_or(Value::Null, |got| json!({"items": got["entries"].as_array().into_iter().flatten().map(|e| {
                let mut e = e.clone();
                e["source"] = json!("history");
                e
            }).collect::<Vec<_>>()})))
        });
        // The history of items, each newest first, to be taken out of the product: of a whole with everything in it, of anything else its own.
        // What is taken out with the whole it belongs to was told there.
        b.provide("exports.part", |tx, i| {
            if i["of"].as_str().is_some_and(|p| p != ID) {
                return Ok(Value::Null);
            }
            // where the page before stopped: at which of the items, and how far into its history
            let (from, mut after) = match i["after"].as_str() {
                Some(c) => c.split_once('|').and_then(|(n, c)| Some((n.parse::<usize>().ok()?, Some(c.to_string()).filter(|c| !c.is_empty())))).ok_or_else(|| Error::invalid("after", "is not a place in this list"))?,
                None => (0, None),
            };
            let limit = i["limit"].as_u64().unwrap_or(500).clamp(1, 1000) as usize;
            let (mut items, mut known, mut told_empty) = (vec![], i["after"].is_string(), false);
            for (n, on) in i["on"].as_array().into_iter().flatten().enumerate().skip(from) {
                let page = |items: Vec<Value>, c: &str| Ok(json!({"name": "history", "items": items, "next": format!("{n}|{c}")}));
                if items.len() == limit {
                    return page(items, "");
                }
                let whole = last_in(tx, &key(on)?)?;
                if whole.as_ref().is_some_and(|w| i["in"].as_array().is_some_and(|told| told.contains(w))) {
                    continue;
                }
                // of items with nothing kept, one is enough to know whether there is a history to speak of: a thousand would be as many questions
                if whole.is_none() && tx.query(ENTRIES, &Query::new().eq("in", key(on)?.as_str()).limit(1))?.items.is_empty() && std::mem::replace(&mut told_empty, true) {
                    continue;
                }
                let mut ask = json!({"in": on, "limit": limit - items.len()});
                if let Some(c) = after.take() {
                    ask["before"] = json!(c);
                }
                let mut got = open(tx.call("history.list", ask.clone()))?;
                if let (None, Some(whole)) = (&got, whole.filter(|w| w != on)) {
                    ask["in"] = whole;
                    ask["on"] = on.clone();
                    got = open(tx.call("history.list", ask))?;
                }
                let Some(got) = got else { continue };
                known = true;
                items.extend(got["entries"].as_array().into_iter().flatten().cloned());
                if let Some(c) = got["next"].as_str() {
                    return page(items, c);
                }
            }
            Ok(if known { json!({"name": "history", "items": items}) } else { Value::Null })
        });
        b.op("history.import", |tx, i| {
            let mut n = 0;
            for e in i["entries"].as_array().into_iter().flatten() {
                let body = json!({"in": key(&e["in"])?, "on": key(&e["on"])?, "kind": e["kind"], "actor": e["actor"], "at": e["at"], "data": if e["data"].is_object() { e["data"].clone() } else { json!({}) }});
                if tx.get(ENTRIES, text(e, "id"))?.is_none() {
                    tx.put(ENTRIES, text(e, "id"), body, Expect::Any)?;
                    n += 1;
                }
            }
            Ok(json!({"imported": n}))
        });
        // Safe to repeat: the entry's id comes from what was recorded, so a second delivery overwrites itself.
        b.listener("history.record", |tx, d| {
            let (kind, data) = (d.event.kind.as_str(), &d.event.data);
            if data["cascade"] == true {
                return Ok(());
            }
            let mut said = None;
            for p in tx.provided(EVENTS)? {
                for e in p["data"]["events"].as_array().into_iter().flatten().filter(|e| e["kind"] == kind) {
                    let Some(on) = found(&e["on"], data) else { continue };
                    let whole = if e["in"].is_object() { found(&e["in"], data) } else { Some(on.clone()) };
                    if said.is_none() {
                        said = whole.map(|w| (on, w, e.clone()));
                    }
                }
            }
            let Some((on, whole, how)) = said else { return Ok(()) };
            if how["forget"] == true {
                for gone in found_all(&how["also"], data).iter().chain([&on]) {
                    for field in ["in", "on"] {
                        loop {
                            let page = tx.query(ENTRIES, &Query::new().eq(field, gone.as_str()).limit(200))?;
                            if page.items.is_empty() {
                                break;
                            }
                            for e in page.items {
                                tx.delete(ENTRIES, &e.id)?;
                            }
                        }
                    }
                }
                return Ok(());
            }
            // a second delivery finds its entry by all that was told, also what is not kept of it
            let told = short(&data.to_string());
            let mut data = data.clone();
            if let (Some(keep), Some(of)) = (how["keep"].as_array(), data.as_object_mut()) {
                of.retain(|k, _| keep.iter().any(|x| x == k));
            }
            let id = match how["merge"].as_i64() {
                Some(minutes) => {
                    let id = format!("{:012}-{kind}-{}-{}", d.at / (minutes * MINUTE), on.split_once(':').unwrap_or_default().1, short(&d.actor));
                    if let Some(old) = tx.get(ENTRIES, &id)? {
                        let mut all = old.body["data"]["changes"].as_object().cloned().unwrap_or_default();
                        all.extend(data["changes"].as_object().cloned().unwrap_or_default());
                        if !all.is_empty() {
                            data["changes"] = Value::Object(all);
                        }
                    }
                    id
                }
                None => format!("{:012}-{kind}-{told}", d.seq),
            };
            tx.put(ENTRIES, &id, json!({"in": whole, "on": on, "kind": kind, "actor": d.actor, "at": d.at, "data": data}), Expect::Any)?;
            Ok(())
        });
    }
}
