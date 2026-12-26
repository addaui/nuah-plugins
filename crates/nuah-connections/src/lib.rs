// SPDX-License-Identifier: Apache-2.0
//! The services a person connected, as one list. A kind of service is a plugin that fills the point `connections.kind`: what it is called,
//! what it can do, the fields it asks for, and its operations that connect, check and disconnect. This plugin keeps the list and never a key:
//! the kind keeps that as the person's secret, under the id of the connection.
//!
//! The line is written before the service is asked, so a key that was kept always has a line that leads to it and can remove it.

#![recursion_limit = "256"]

use nuah_kernel::*;
use serde_json::{json, Value};
use std::collections::HashMap;

pub const CONNECTIONS: &str = "connections.connections";
const POINT: &str = "connections.kind";
const ME: &str = "@nuah/connections";
/// The states a kind may answer. `connecting` and `unavailable` are this plugin's own words.
const STATES: [&str; 6] = ["active", "needs_chat", "needs_key", "expired", "error", "paused"];
const CONNECTING: &str = "connecting";
/// A connect that has not finished after this long never will.
const PATIENCE: i64 = 10 * 60_000;
const MOST: usize = 100;

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

fn cut(s: &str) -> String {
    s.chars().take(300).collect()
}

struct Kind {
    plugin: String,
    data: Value,
    /// Why it cannot be used now.
    problem: Option<&'static str>,
    /// Its removal may be called, whatever else is wrong.
    can_remove: bool,
    /// What it can be asked for how a connection is now, within a query.
    state_op: Option<String>,
    /// Another plugin offers the same id, so a new connection could not tell which is meant.
    twice: bool,
}

fn kinds(tx: &mut Tx) -> Result<Vec<Kind>> {
    let calls: HashMap<String, (String, String)> = tx.callable().iter().map(|c| (text(c, "operation").into(), (text(c, "plugin").into(), text(c, "kind").into()))).collect();
    let mut out: Vec<Kind> = vec![];
    for p in tx.provided(POINT)? {
        let (plugin, data) = (text(&p, "plugin").to_string(), p["data"].clone());
        // an operation counts only when it is the plugin's own: a key given to one plugin never goes to another
        let own = |k: &str| calls.get(text(&data, k)).filter(|(owner, _)| *owner == plugin).map(|(_, kind)| kind.as_str());
        let named = |k: &str| data[k].is_string();
        let secret = data["fields"].as_array().into_iter().flatten().any(|f| f["kind"] == "secret");
        let problem = if ["connect_op", "check_op", "disconnect_op"].iter().any(|k| named(k) && own(k).is_none()) {
            Some("not_allowed")
        } else if (secret && !named("disconnect_op")) || (named("disconnect_op") && own("disconnect_op") != Some("command")) {
            Some("no_removal")
        } else {
            None
        };
        let state_op = (own("state_op") == Some("query")).then(|| text(&data, "state_op").to_string());
        out.push(Kind { state_op, can_remove: own("disconnect_op") == Some("command"), twice: false, problem, plugin, data });
    }
    for i in 0..out.len() {
        out[i].twice = (0..out.len()).any(|j| j != i && out[j].data["id"] == out[i].data["id"]);
    }
    out.sort_by_key(|k| (k.data["order"].as_i64().unwrap_or(100), text(&k.data, "id").to_string()));
    Ok(out)
}

fn kind_of<'a>(kinds: &'a [Kind], row: &Value) -> Option<&'a Kind> {
    kinds.iter().find(|k| k.data["id"] == row["kind"] && k.plugin == text(row, "plugin"))
}

/// What the kind itself knows of a connection now. It may know nothing or fail: then what was written down last counts.
fn live(tx: &mut Tx, id: &str, kind: Option<&Kind>) -> Option<(String, Value)> {
    match tx.call(kind?.state_op.as_deref()?, json!({"id": id})) {
        Ok(a) => a["status"].as_str().map(|s| (if STATES.contains(&s) { s } else { "error" }.to_string(), a["message"].as_str().filter(|m| !m.is_empty()).map(cut).into())),
        Err(e) if e.category == Category::NotFound => Some(("error".into(), json!("The service no longer has it. Remove it and connect again"))),
        Err(_) => None,
    }
}

/// How a connection is now, and the words that go with it.
fn state(tx: &mut Tx, d: &Doc, kind: Option<&Kind>) -> (String, Value) {
    let (row, now) = (&d.body, tx.now());
    if kind.is_none_or(|k| k.problem.is_some()) {
        return ("unavailable".into(), Value::Null);
    }
    if row["status"] == CONNECTING {
        // the kind may have kept nothing yet
        return match &row["trouble"] {
            t if t.is_string() => ("error".into(), t.clone()),
            _ if now - row["added"].as_i64().unwrap_or(0) >= PATIENCE => ("error".into(), json!("Connecting did not finish. Check it, or remove it and connect again")),
            _ => (CONNECTING.into(), row["message"].clone()),
        };
    }
    let live = live(tx, &d.id, kind);
    // that the last check did not finish is told, unless the kind knows something worse
    if row["trouble"].is_string() && live.as_ref().is_none_or(|(s, _)| s == "active") {
        return ("error".into(), row["trouble"].clone());
    }
    let (status, message) = live.unwrap_or_else(|| (text(row, "status").into(), row["message"].clone()));
    if status == "active" && row["expires"].as_i64().is_some_and(|e| e <= now) {
        return ("expired".into(), message);
    }
    (status, message)
}

fn view(tx: &mut Tx, d: &Doc, kinds: &[Kind]) -> Value {
    let (b, kind) = (&d.body, kind_of(kinds, &d.body));
    let (status, message) = state(tx, d, kind);
    let of = |k: &str| kind.map(|x| x.data[k].clone()).unwrap_or(Value::Null);
    json!({"id": d.id, "kind": b["kind"], "plugin": b["plugin"], "title": if kind.is_some() { of("title") } else { b["title"].clone() }, "description": of("description"), "icon": of("icon"),
        "abilities": if kind.is_some() { of("abilities") } else { json!([]) }, "label": b["label"], "account": b["account"], "status": status, "message": message,
        "added": b["added"], "last_used": b["last_used"], "expires": b["expires"]})
}

/// The person's own connections, the newest first.
fn rows(tx: &Tx, owner: &str) -> Result<Vec<Doc>> {
    let mut all = tx.query(CONNECTIONS, &Query::new().eq("owner", owner).limit(MOST))?.items;
    all.sort_by(|a, b| (b.body["added"].as_i64(), &b.id).cmp(&(a.body["added"].as_i64(), &a.id)));
    Ok(all)
}

/// A connection of `owner`; another person's is one that does not exist.
fn row(tx: &Tx, id: &str, owner: &str) -> Result<Doc> {
    tx.get(CONNECTIONS, id)?.filter(|d| !d.deleted && d.body["owner"] == owner).ok_or_else(|| Error::not_found("connection"))
}

fn tell(tx: &mut Tx, event: &str, d: &Doc) -> Result<()> {
    let status = if d.body["trouble"].is_string() { json!("error") } else { d.body["status"].clone() };
    tx.emit(event, Audience::subject(text(&d.body, "owner")), json!({"on": {"type": "connections.connection", "id": d.id}, "kind": d.body["kind"], "status": status}))
}

/// The fields a kind asks for, as the person filled them in; what it did not ask for is left out.
fn filled(kind: &Value, given: &Value) -> Result<Value> {
    let mut out = serde_json::Map::new();
    for f in kind["fields"].as_array().into_iter().flatten() {
        let (key, long) = (text(f, "key"), f["multiline"] == true);
        let v = text(given, key).trim();
        if v.is_empty() {
            if f["required"] == true {
                return Err(Error::invalid(key, "is needed").with_reason("connections.missing_field"));
            }
            continue;
        }
        if v.len() > if long { 20_000 } else { 2_000 } || (!long && v.contains('\n')) {
            return Err(Error::invalid(key, "is too long or spans lines").with_reason("connections.bad_field"));
        }
        out.insert(key.into(), json!(v));
    }
    Ok(Value::Object(out))
}

fn hide(v: &mut Value, secrets: &[String]) {
    match v {
        Value::String(s) => *s = secrets.iter().fold(std::mem::take(s), |s, x| s.replace(x.as_str(), "[secret]")),
        Value::Array(a) => a.iter_mut().for_each(|x| hide(x, secrets)),
        Value::Object(o) => o.values_mut().for_each(|x| hide(x, secrets)),
        _ => {}
    }
}

fn unavailable() -> Error {
    Error::reason(Category::Unsupported, "connections.unavailable", "This service is switched off or not allowed here now")
}

/// Take back whatever a kind kept for this id: with its line, or alone when the line is gone already.
fn undo(cx: &Outbound, kind: &Value, id: &str) {
    if cx.call("connections.disconnect", json!({"id": id})).is_err() {
        if let Some(op) = kind["ops"]["disconnect"].as_str() {
            let _ = cx.call(op, json!({"id": id}));
        }
    }
}

fn found(cx: &Outbound, is: impl Fn(&Value) -> bool) -> Result<Vec<Value>> {
    let all = cx.call("connections.kinds", json!({}))?;
    Ok(all["kinds"].as_array().into_iter().flatten().filter(|k| is(k)).cloned().collect())
}

pub struct Connections;

impl Plugin for Connections {
    fn manifest(&self) -> Manifest {
        let id = json!({"type": "string", "minLength": 1, "maxLength": 200});
        let name = json!({"type": "string", "minLength": 1, "maxLength": 100});
        let words = json!({"type": "object", "required": ["en"], "properties": {"en": {"type": "string"}, "ar": {"type": "string"}}});
        let label = json!({"type": "string", "maxLength": 100, "description": "The person's own name for it"});
        let maybe = |t: &str| json!({"type": [t, "null"]});
        let one = json!({"type": "object", "required": ["id", "kind", "title", "abilities", "status", "added"], "properties": {"id": id, "kind": name, "plugin": {"type": "string"}, "title": words, "description": maybe("object"), "icon": maybe("string"),
            "abilities": {"type": "array", "items": {"type": "string"}}, "label": maybe("string"), "account": maybe("string"),
            "status": {"type": "string", "enum": ["active", "needs_chat", "needs_key", "expired", "error", "paused", "connecting", "unavailable"], "description": "`unavailable` while the plugin of its kind is off or not allowed; it comes back with it"},
            "message": maybe("string"), "added": {"type": "integer"}, "last_used": maybe("integer"), "expires": maybe("integer")}});
        let answer = json!({"type": "object", "required": ["connection"], "properties": {"connection": one}});
        let by_id = json!({"type": "object", "required": ["id"], "additionalProperties": false, "properties": {"id": id}});
        let field = json!({"type": "object", "required": ["key", "title", "kind"], "properties": {"key": name, "title": words, "kind": {"type": "string", "enum": ["secret", "text"]}, "required": {"type": "boolean"}, "multiline": {"type": "boolean"}, "hint": words}});
        let off = "The service is switched off or not allowed here now";
        serde_json::from_value(json!({
            "id": ME, "version": "0.1.0", "name": "Connections", "namespaces": ["connections"],
            "description": "The services a person connected, as one list: how each is, until when, and what it can do. A kind of service is a plugin, and keeps the key itself",
            "requires": {"capabilities": ["emit", "call:connections.kind"], "optional": ["call:connections.kind"], "extension_points": ["connections.kind@^1"]},
            "defines": {"extension_points": {"connections.kind": {"policy": "many", "version": "1.1.0", "input": {"type": "object"},
                "description": "A kind of service a person may connect, told as data. The plugin lists the operations it names under `operations`, and they must be its own. `connect_op` takes {id, fields} and answers {account?, expires?, status?, message?}; it keeps the key as the person's secret under that id. `check_op` takes {id} and answers the same; without a status the state stays as it was. `account` is who the key belongs to, as the person knows it. When the key has ended and the service no longer says who, leave it out: the last one known stays, so the person sees whose key to renew. `disconnect_op` takes {id} and forgets the key: it is a command, a kind with a secret field must have one, and it may be asked for an id it never kept. After the service refuses a key in ordinary use, call `connections.check`. `state_op` may be left out: a query that takes {id} and answers {status?, message?} from what the plugin already knows, without asking the service. The list then shows that, so it needs no check to follow; an id it does not have is not found. States: active, needs_chat, needs_key, expired, error, paused",
                "data": {"type": "object", "required": ["id", "title", "abilities", "fields", "connect_op"], "properties": {"id": name, "title": words, "description": words, "icon": {"type": "string"},
                    "abilities": {"type": "array", "items": {"type": "string"}, "description": "Plain words any plugin may read"}, "fields": {"type": "array", "items": field},
                    "connect_op": {"type": "string"}, "check_op": {"type": "string"}, "disconnect_op": {"type": "string"}, "state_op": {"type": "string"}, "order": {"type": "integer"}, "docs": {"type": "object"}}}}}},
            "permissions": {
                "connections.use": {"description": "Connect the services you use, and see your own connections", "default": ["admin", "member"]},
                "connections.keep": {"description": "Write down what a service answered: for this plugin itself, so nobody can claim an account by hand", "default": [format!("plugin:{ME}")]}},
            "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/connections.json")).expect("the schema file is JSON")},
            "events": {"connections.connected": {}, "connections.changed": {}, "connections.disconnected": {}},
            "operations": {
                "connections.kinds": {"kind": "query", "permission": "connections.use", "description": "The kinds of service that can be connected, with the fields each asks for. `available` is false when the operator has to do something first; `problem` says what",
                    "input": {"type": "object", "additionalProperties": false},
                    "output": {"type": "object", "required": ["kinds"], "properties": {"kinds": {"type": "array", "items": {"type": "object", "required": ["id", "title", "fields", "available"], "properties": {"id": name, "plugin": {"type": "string"}, "title": words, "description": maybe("object"), "icon": maybe("string"),
                        "abilities": {"type": "array", "items": {"type": "string"}}, "fields": {"type": "array", "items": field}, "docs": maybe("object"), "available": {"type": "boolean"},
                        "problem": {"type": ["string", "null"], "enum": ["not_allowed", "no_removal", "offered_twice", null]}, "ops": {"type": "object"}}}}}}},
                "connections.list": {"kind": "query", "permission": "connections.use", "description": "Your connections: those that work first, then the newest",
                    "input": {"type": "object", "additionalProperties": false}, "output": {"type": "object", "required": ["connections"], "properties": {"connections": {"type": "array", "items": one}}}},
                "connections.get": {"kind": "query", "permission": "connections.use", "description": "One of your connections", "input": by_id, "output": answer},
                "connections.for": {"kind": "query", "permission": "connections.use", "description": "Your working connection of a kind, the newest when there are several, or null: what a plugin asks before it uses the service",
                    "input": {"type": "object", "required": ["kind"], "additionalProperties": false, "properties": {"kind": name}},
                    "output": {"type": "object", "required": ["connection"], "properties": {"connection": {"type": ["object", "null"], "required": ["id", "account", "status"], "properties": {"id": id, "account": maybe("string"), "status": {"type": "string"}}}}}},
                "connections.connect": {"kind": "outbound", "permission": "connections.use", "description": "Connect a service with the fields its kind asks for. The key goes to the kind's plugin and is never shown again",
                    "reasons": {"connections.missing_field": "A field the service needs was left empty", "connections.bad_field": "A field is too long or spans lines", "connections.unavailable": off, "connections.too_many": "You have as many connections as one person may have"},
                    "input": {"type": "object", "required": ["kind"], "additionalProperties": false, "properties": {"kind": name, "fields": {"type": "object", "x-secret": true}, "label": label}}, "output": answer},
                "connections.check": {"kind": "outbound", "permission": "connections.use", "description": "Ask the service how a connection is now. When it does not answer, the connection stays and says so",
                    "reasons": {"connections.unavailable": off, "connections.busy": "It is still being connected"}, "input": by_id, "output": answer},
                "connections.rename": {"kind": "command", "permission": "connections.use", "description": "Give a connection a name of your own; an empty one takes it away",
                    "input": {"type": "object", "required": ["id", "label"], "additionalProperties": false, "properties": {"id": id, "label": label}}, "output": answer},
                "connections.touch": {"kind": "command", "permission": "connections.use", "description": "Note that a connection was just used", "input": by_id,
                    "output": {"type": "object", "required": ["noted"], "properties": {"noted": {"type": "boolean"}}}},
                "connections.disconnect": {"kind": "command", "permission": "connections.use", "description": "Remove a connection together with its key. When the plugin that keeps the key is off or fails, nothing is removed, unless `forget` says to drop the line and leave the key where it is",
                    "reasons": {"connections.unavailable": "The plugin that keeps the key is off, so the key cannot be removed", "connections.not_removed": "The plugin that keeps the key could not remove it"},
                    "input": {"type": "object", "required": ["id"], "additionalProperties": false, "properties": {"id": id, "forget": {"type": "boolean"}}},
                    "output": {"type": "object", "required": ["removed", "key_left"], "properties": {"removed": {"type": "boolean"}, "key_left": {"type": "boolean", "description": "The kind's plugin was not able to forget the key"}}}},
                "connections.begin": {"kind": "command", "permission": "connections.keep", "description": "Write the line of a connection before its service is asked (used by connections.connect)",
                    "reasons": {"connections.too_many": "You have as many connections as one person may have"},
                    "input": {"type": "object", "required": ["id", "owner", "kind", "plugin", "title"], "additionalProperties": false, "properties": {"id": id, "owner": id, "kind": name, "plugin": {"type": "string"}, "title": words, "label": maybe("string")}},
                    "output": {"type": "object"}},
                "connections.settle": {"kind": "command", "permission": "connections.keep", "description": "Write down what the service answered, or that it did not (used by connections.connect and connections.check)",
                    "input": {"type": "object", "required": ["id", "owner"], "additionalProperties": false, "properties": {"id": id, "owner": id, "answer": {"type": "object"}, "failed": {"type": "string"}}},
                    "output": {"type": "object"}}
            }
        }))
        .expect("a valid manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("connections.kinds", |tx, _| {
            let all: Vec<Value> = kinds(tx)?
                .iter()
                .map(|k| {
                    let (d, problem) = (&k.data, k.problem.or(k.twice.then_some("offered_twice")));
                    json!({"id": d["id"], "plugin": k.plugin, "title": d["title"], "description": d["description"], "icon": d["icon"], "abilities": d["abilities"], "fields": d["fields"], "docs": d["docs"],
                        "available": problem.is_none(), "problem": problem, "ops": {"connect": d["connect_op"], "check": d["check_op"], "disconnect": d["disconnect_op"]}})
                })
                .collect();
            Ok(json!({"kinds": all}))
        });
        b.op("connections.list", |tx, _| {
            let kinds = kinds(tx)?;
            let mut all: Vec<Value> = rows(tx, &tx.who().subject)?.iter().map(|d| view(tx, d, &kinds)).collect();
            all.sort_by_key(|c| c["status"] != "active");
            Ok(json!({"connections": all}))
        });
        b.op("connections.get", |tx, i| {
            let d = row(tx, text(&i, "id"), &tx.who().subject)?;
            let kinds = kinds(tx)?;
            Ok(json!({"connection": view(tx, &d, &kinds)}))
        });
        b.op("connections.for", |tx, i| {
            let kinds = kinds(tx)?;
            let mine = rows(tx, &tx.who().subject)?;
            let works = mine.iter().find(|d| d.body["kind"] == i["kind"] && state(tx, d, kind_of(&kinds, &d.body)).0 == "active");
            Ok(json!({"connection": works.map(|d| json!({"id": d.id, "account": d.body["account"], "status": "active"}))}))
        });
        b.outbound("connections.connect", |cx, i| {
            let kinds = found(cx, |k| k["id"] == i["kind"])?;
            let kind = kinds.first().ok_or_else(|| Error::not_found("kind of service"))?;
            if kind["available"] != true {
                return Err(unavailable());
            }
            let fields = filled(kind, &i["fields"])?;
            let secrets: Vec<String> = kind["fields"].as_array().into_iter().flatten().filter(|f| f["kind"] == "secret").filter_map(|f| fields[text(f, "key")].as_str().map(String::from)).collect();
            let (id, owner) = (cx.new_id(), cx.who().subject.clone());
            let label = text(&i, "label").trim();
            cx.call_as_self("connections.begin", json!({"id": id, "owner": owner, "kind": kind["id"], "plugin": kind["plugin"], "title": kind["title"], "label": if label.is_empty() { Value::Null } else { json!(label) }}))?;
            let done = cx
                .call(text(&kind["ops"], "connect"), json!({"id": id, "fields": fields}))
                .map_err(|mut e| {
                    let mut said = json!([e.message, e.params]);
                    hide(&mut said, &secrets);
                    e.message = text(&json!({"m": said[0]}), "m").into();
                    e.params = said[1].take();
                    e
                })
                .and_then(|mut answer| {
                    hide(&mut answer, &secrets);
                    cx.call_as_self("connections.settle", json!({"id": id, "owner": owner, "answer": if answer.is_object() { answer } else { json!({}) }}))
                });
            if let Err(e) = done {
                undo(cx, kind, &id);
                return Err(e);
            }
            cx.call("connections.get", json!({"id": id}))
        });
        b.outbound("connections.check", |cx, i| {
            let now = cx.call("connections.get", json!({"id": i["id"]}))?;
            let c = &now["connection"];
            let kinds = found(cx, |k| k["id"] == c["kind"] && k["plugin"] == c["plugin"])?;
            let kind = kinds.first().filter(|_| c["status"] != "unavailable").ok_or_else(unavailable)?;
            if c["status"] == CONNECTING {
                return Err(Error::reason(Category::Conflict, "connections.busy", "It is still being connected"));
            }
            let Some(op) = kind["ops"]["check"].as_str() else { return Ok(now) };
            let (id, owner) = (text(&i, "id"), cx.who().subject.clone());
            let said = match cx.call(op, json!({"id": id})) {
                Ok(a) => json!({"id": id, "owner": owner, "answer": if a.is_object() { a } else { json!({}) }}),
                // the person's own sign-in ended: that says nothing of the service
                Err(e) if e.category == Category::Unauthenticated => return Err(e),
                Err(e) if e.category == Category::Internal => json!({"id": id, "owner": owner, "failed": "The check did not finish"}),
                Err(e) => json!({"id": id, "owner": owner, "failed": cut(&e.message)}),
            };
            if let Err(e) = cx.call_as_self("connections.settle", said) {
                if e.category == Category::NotFound {
                    // removed while the service was asked: a key the kind renewed meanwhile goes too
                    undo(cx, kind, id);
                }
                return Err(e);
            }
            cx.call("connections.get", json!({"id": id}))
        });
        b.op("connections.rename", |tx, i| {
            let mut d = row(tx, text(&i, "id"), &tx.who().subject)?;
            let label = text(&i, "label").trim();
            d.body["label"] = if label.is_empty() { Value::Null } else { json!(label) };
            let d = tx.put(CONNECTIONS, &d.id, d.body, Expect::Rev(d.rev))?;
            tell(tx, "connections.changed", &d)?;
            let kinds = kinds(tx)?;
            Ok(json!({"connection": view(tx, &d, &kinds)}))
        });
        b.op("connections.touch", |tx, i| {
            let Ok(mut d) = row(tx, text(&i, "id"), &tx.who().subject) else { return Ok(json!({"noted": false})) };
            d.body["last_used"] = json!(tx.now());
            tx.put(CONNECTIONS, &d.id, d.body, Expect::Rev(d.rev))?;
            Ok(json!({"noted": true}))
        });
        b.op("connections.disconnect", |tx, i| {
            let d = row(tx, text(&i, "id"), &tx.who().subject)?;
            let all = kinds(tx)?;
            let gone = match kind_of(&all, &d.body) {
                Some(k) if k.can_remove => match tx.call(text(&k.data, "disconnect_op"), json!({"id": d.id})) {
                    // the key and its line go in one transaction; a kind that kept nothing has nothing to forget
                    Ok(_) => Ok(()),
                    Err(e) if e.category == Category::NotFound => Ok(()),
                    Err(_) => Err(Error::reason(Category::Conflict, "connections.not_removed", "The plugin that keeps the key could not remove it")),
                },
                Some(k) if !k.data["disconnect_op"].is_string() && k.problem.is_none() => Ok(()),
                _ => Err(Error::reason(Category::Unsupported, "connections.unavailable", "The plugin that keeps the key is off, so the key cannot be removed")),
            };
            let key_left = gone.is_err();
            if i["forget"] != true {
                gone?;
            }
            tx.delete(CONNECTIONS, &d.id)?;
            // one that never got as far as connected was never told of
            if d.body["status"] != CONNECTING {
                tell(tx, "connections.disconnected", &d)?;
            }
            Ok(json!({"removed": true, "key_left": key_left}))
        });
        b.op("connections.begin", |tx, i| {
            if tx.count(CONNECTIONS, &Query::new().eq("owner", text(&i, "owner")).conds)? >= MOST as u64 {
                return Err(Error::reason(Category::Conflict, "connections.too_many", "You have as many connections as one person may have"));
            }
            let body = json!({"owner": i["owner"], "kind": i["kind"], "plugin": i["plugin"], "title": i["title"], "label": i["label"], "status": CONNECTING, "added": tx.now()});
            tx.put(CONNECTIONS, text(&i, "id"), body, Expect::Absent)?;
            Ok(json!({}))
        });
        b.op("connections.settle", |tx, i| {
            let d = row(tx, text(&i, "id"), text(&i, "owner"))?;
            let (mut body, a) = (d.body.clone(), &i["answer"]);
            let first = body["status"] == CONNECTING;
            if let Some(why) = i["failed"].as_str() {
                body["trouble"] = json!(why);
            } else {
                body["trouble"] = Value::Null;
                match a["status"].as_str() {
                    Some(s) if STATES.contains(&s) => body["status"] = json!(s),
                    // a word nobody here knows is not taken for good news
                    Some(_) => body["status"] = json!("error"),
                    None if first => body["status"] = json!("active"),
                    None => {}
                }
                if a["status"].is_string() || a["message"].is_string() {
                    body["message"] = a["message"].as_str().map(cut).into();
                }
                if let Some(who) = a["account"].as_str().filter(|w| !w.trim().is_empty()) {
                    body["account"] = json!(cut(who));
                }
                if a["expires"].is_i64() {
                    body["expires"] = a["expires"].clone();
                }
            }
            if body != d.body {
                let d = tx.put(CONNECTIONS, &d.id, body, Expect::Rev(d.rev))?;
                let now_first = first && d.body["status"] != CONNECTING;
                tell(tx, if now_first { "connections.connected" } else { "connections.changed" }, &d)?;
            }
            Ok(json!({}))
        });
    }
}
