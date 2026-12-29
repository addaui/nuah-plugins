// SPDX-License-Identifier: Apache-2.0
//! `@nuah/channels` ([ADR 0145]): the connections a person has to be reached outside an app, and one operation, `channels.notify`,
//! for a product to tell the person something. Each kind of channel (Telegram, WhatsApp, Slack, Discord, SMS, a web address, the
//! app's own inbox) is a plugin of its own that fills the point `channels.kind`; a custom kind is any plugin that does the same.
//! A product lists what it can tell a person about by filling `channels.topic`.
//!
//! [ADR 0145]: https://madar.addaui.com/#/p/c732d1c1f2a8405da02ddc3cf964557c?tab=knowledge&page=019c1e2dc7714c8f969d13686678351a

#![recursion_limit = "256"]

use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::Arc;

mod inbox;
mod kinds;
pub use inbox::Inbox;
pub use kinds::{Field, Kind, Msg, Req, Spec, SPECS};

pub const ROUTES: &str = "channels.routes";
pub const HISTORY: &str = "channels.history";
/// The most deliveries a person's history keeps, and the most a person is sent in an hour (a runaway loop must not become spam).
const KEEP: usize = 100;
const PER_HOUR: usize = 60;

pub(crate) fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}
pub(crate) fn manifest(v: Value) -> Manifest {
    serde_json::from_value(v).expect("an embedded manifest is valid")
}

/// Every kind of channel this crate ships, as plugins: the five services and the inbox.
pub fn kind_plugins() -> Vec<Arc<dyn Plugin>> {
    let mut v: Vec<Arc<dyn Plugin>> = SPECS.iter().map(|s| Arc::new(Kind(s)) as Arc<dyn Plugin>).collect();
    v.push(Arc::new(Inbox));
    v
}

#[derive(Default)]
pub struct Channels;

/// The answers of everything that fills a point, from the plugins that answered well.
fn answers(tx: &mut Tx, point: &str, key: &str) -> Vec<Value> {
    let Ok(all) = tx.extension_call(point, json!({})) else { return vec![] };
    let mut out = vec![];
    for a in all.as_array().into_iter().flatten().filter(|a| a["ok"] == true) {
        match a["output"].get(key) {
            Some(Value::Array(list)) => out.extend(list.iter().cloned()),
            Some(v) if v.is_object() || v.is_string() => out.push(v.clone()),
            _ => {
                if a["output"].is_object() && key == "kind" {
                    out.push(a["output"].clone());
                }
            }
        }
    }
    out
}

fn kinds_of(tx: &mut Tx) -> Vec<Value> {
    // a kind answers itself, as an object
    let Ok(all) = tx.extension_call("channels.kind", json!({})) else { return vec![] };
    all.as_array().into_iter().flatten().filter(|a| a["ok"] == true && a["output"]["kind"].is_string()).map(|a| a["output"].clone()).collect()
}

impl Plugin for Channels {
    fn manifest(&self) -> Manifest {
        let kind_in = json!({"type": "object", "required": ["kind", "id"], "properties": {"kind": {"type": "string"}, "id": {"type": "string"}}, "additionalProperties": false});
        manifest(json!({
            "id": "@nuah/channels", "version": "0.4.0", "name": "Channels", "namespaces": ["channels"],
            "description": "The ways a person is reached outside the app (a bot, a messenger, a web address, the app's own inbox) and one operation for a product to tell them something",
            "requires": {"capabilities": ["call:channels.kind", "call:channels.inbound", "call:channels.later"], "extension_points": ["channels.kind@^1", "channels.topic@^1", "channels.inbound@^1", "channels.later@^1"]},
            "provides": [{"extension_point": "actions.action", "optional": true, "operations": ["channels.message"], "data": {"actions": [
                {"id": "channels.message", "operation": "channels.message", "title": "Send me a message", "icon": "send", "fields": [
                    {"name": "text", "title": "Message", "type": "long", "required": true}, {"name": "title", "title": "Title", "type": "text"}]}]}}],
            "defines": {"extension_points": {
                "channels.kind": {"policy": "many", "version": "1.1.0", "input": {"type": "object"},
                    "description": "A kind of channel. Input {}; each provider answers {kind, title, description, fields: [{name, label, secret, required, help}], ops: {add, update, remove, send}, connections: [{id, label, enabled}]}. A kind and a field may add `words`, the same words by language: {title: {en, ar?}, description: {en, ar?}} and {label: {en, ar?}, help: {en, ar?}}. Its send operation takes {id, title, text, link} and sends to that connection; the provider lists it under `operations`, and it runs only when the operator granted it"},
                "channels.inbound": {"policy": "many", "version": "1.2.0", "input": {"type": "object"},
                    "description": "What a product does with words a person wrote on one of their connections (ADR 0148). Input {}; each provider answers {op}, an operation taking {kind, id, label, text} and answering {handled, reply}. The provider lists it under `operations`, and it runs only when the operator granted it. The first that says handled wins and its reply goes back on the same connection. One that also answers `more: true` is told of the topic, the pressed button and its message ({topic, press, message}); and, with `forwarded: true`, that the person passed on what somebody else wrote; the others never hear of either, and get the first 1000 characters. A provider whose work goes on after it answered (a run it starts) names those operations in `later`; whoever reads for the person asks their yes to them too, and the operator grants each to this plugin."},
                "channels.later": {"policy": "many", "version": "1.0.0", "input": {"type": "object"},
                    "description": "Hands over, under `operations`, what the work of a `channels.inbound` provider may go on with. Input {}; the answer is not read. Only what a provider names in `later`, its owner hands over here and the operator granted is put to the person"},
                "channels.topic": {"policy": "many", "version": "1.1.0", "input": {"type": "object"},
                    "description": "What a product can tell a person about. Input {}; each provider answers {topics: [{topic, title, description, default, words?}]}; `words` says the same by language: {title: {en, ar?}, description: {en, ar?}}"}}},
            "permissions": {"channels.use": {"description": "Manage your own channels and be notified through them", "default": ["admin", "member"]}},
            "data": {"schema": {"version": 1, "collections": {
                "channels.routes": {"type": "object", "per_subject": true, "properties": {"enabled": {"type": "boolean"}, "connections": {"type": "array", "items": {"type": "string"}, "maxItems": 50}}},
                "channels.history": {"type": "object", "per_subject": true, "required": ["topic", "ok"], "properties": {
                    "topic": {"type": "string"}, "kind": {"type": "string"}, "label": {"type": "string"}, "ok": {"type": "boolean"}, "error": {"type": "string", "maxLength": 300}, "title": {"type": "string", "maxLength": 200}, "at": {"type": "integer", "index": true}}}}}},
            "operations": {
                "channels.kinds": {"kind": "query", "permission": "channels.use", "description": "The kinds of channel installed, with their fields and your connections"},
                "channels.topics": {"kind": "query", "permission": "channels.use", "description": "What you can be told about, and whether and where each goes"},
                "channels.route.set": {"kind": "command", "permission": "channels.use", "description": "Switch a topic on or off, or choose the connections it goes to (none chosen means all)",
                    "input": {"type": "object", "required": ["topic"], "properties": {"topic": {"type": "string", "maxLength": 80}, "enabled": {"type": "boolean"}, "connections": {"type": "array", "items": {"type": "string"}, "maxItems": 50}}, "additionalProperties": false}},
                "channels.history": {"kind": "query", "permission": "channels.use", "description": "Your latest deliveries, newest first"},
                "channels.plan": {"kind": "query", "permission": "channels.use", "description": "Where a topic goes now (used by channels.notify)",
                    "input": {"type": "object", "required": ["topic"], "properties": {"topic": {"type": "string"}}, "additionalProperties": false}},
                "channels.record": {"kind": "command", "permission": "channels.use", "description": "Note a delivery (used by channels.notify)",
                    "input": {"type": "object", "required": ["topic", "ok"], "properties": {"topic": {"type": "string"}, "kind": {"type": "string"}, "label": {"type": "string"}, "ok": {"type": "boolean"}, "error": {"type": "string"}, "title": {"type": "string"}}, "additionalProperties": false}},
                "channels.notify": {"kind": "outbound", "permission": "channels.use", "description": "Tell the person something on the channels they chose for the topic; a failing channel never fails the caller",
                    "input": {"type": "object", "required": ["topic", "text"], "properties": {"topic": {"type": "string", "maxLength": 80}, "title": {"type": "string", "maxLength": 200}, "text": {"type": "string", "maxLength": 3000}, "link": {"type": "string", "maxLength": 500}, "reply_hint": {"type": "string", "maxLength": 300},
                        "buttons": {"type": "array", "maxItems": 8, "description": "Answers to press, on a kind that says `buttons: true`; the hint is left out there", "items": {"type": "object", "required": ["title", "press"], "properties": {"title": {"type": "string", "maxLength": 100}, "press": {"type": "string", "maxLength": 64}, "style": {"type": "string", "enum": ["primary", "success", "danger"]}}, "additionalProperties": false}}}, "additionalProperties": false}},
                "channels.message": {"kind": "outbound", "permission": "channels.use", "description": "Send yourself a message on the channels you chose for the topic `message`, or on all of them; refused when it reached none",
                    "input": {"type": "object", "required": ["text"], "properties": {"text": {"type": "string", "minLength": 1, "maxLength": 3000}, "title": {"type": "string", "maxLength": 200}}, "additionalProperties": false},
                    "output": {"type": "object", "required": ["sent", "failed"], "properties": {"sent": {"type": "integer"}, "failed": {"type": "integer"}}},
                    "reasons": {"channels.nowhere": "You have no channel that is on for this", "channels.limited": "You were sent as many messages as one hour may bring", "channels.not_sent": "None of your channels took the message"}},
                "channels.handlers": {"kind": "query", "permission": "channels.use", "description": "The operations that handle what a person writes, and in `later` what their work goes on with: who reads for a person asks their yes to it"},
                "channels.receive": {"kind": "outbound", "permission": "channels.use", "description": "Words a person wrote on one of their connections: a product's handler decides what they mean and the reply goes back on that connection",
                    "input": {"type": "object", "required": ["kind", "id", "text"], "properties": {"kind": {"type": "string"}, "id": {"type": "string"}, "text": {"type": "string", "maxLength": 4096},
                        "topic": {"type": "string", "maxLength": 100, "description": "The part of the chat it was written in"}, "press": {"type": "string", "maxLength": 64, "description": "What a pressed button stands for; there are no words then"}, "message": {"type": "string", "maxLength": 100, "description": "The message the button is on"},
                        "forwarded": {"type": "boolean", "description": "The person passed on what somebody else wrote: it is not their word"},
                        "files": {"type": "array", "maxItems": 10, "description": "What was sent along; there may be no words then. The plugin of the connection fetches one by its id", "items": {"type": "object", "required": ["id", "kind", "name", "mime", "size"], "additionalProperties": false,
                            "properties": {"id": {"type": "string", "maxLength": 400}, "kind": {"type": "string", "enum": ["photo", "voice", "audio", "video", "file"]}, "name": {"type": "string", "maxLength": 400}, "mime": {"type": "string", "maxLength": 200}, "size": {"type": "integer", "minimum": 0}}}}}, "additionalProperties": false}},
                "channels.test": {"kind": "outbound", "permission": "channels.use", "description": "Send a test message to one of your connections",
                    "input": kind_in}
            }
        }))
    }
    fn bind(&self, b: &mut Bindings) {
        b.op("channels.kinds", |tx, _| Ok(json!({"kinds": kinds_of(tx)})));
        b.op("channels.topics", |tx, _| {
            let mut out = vec![];
            for mut t in answers(tx, "channels.topic", "topics") {
                let route = tx.get(ROUTES, text(&t, "topic"))?.map(|d| d.body);
                let default = t["default"] != false;
                let mut told = json!({"topic": t["topic"], "title": t["title"], "description": t["description"],
                    "enabled": route.as_ref().and_then(|r| r["enabled"].as_bool()).unwrap_or(default), "connections": route.as_ref().map(|r| r["connections"].clone()).unwrap_or(json!([]))});
                if t["words"].is_object() {
                    told["words"] = t["words"].take();
                }
                out.push(told);
            }
            Ok(json!({"topics": out}))
        });
        b.op("channels.route.set", |tx, i| {
            let topic = text(&i, "topic").to_string();
            let mut body = tx.get(ROUTES, &topic)?.map(|d| d.body).unwrap_or(json!({}));
            if let Some(e) = i.get("enabled").and_then(|e| e.as_bool()) {
                body["enabled"] = json!(e);
            }
            if let Some(c) = i.get("connections").filter(|c| c.is_array()) {
                body["connections"] = c.clone();
            }
            tx.put(ROUTES, &topic, body.clone(), Expect::Any)?;
            Ok(body)
        });
        b.op("channels.history", |tx, _| {
            let mut items = tx.query(HISTORY, &Query::new().limit(500))?.items;
            items.sort_by_key(|d| std::cmp::Reverse(d.body["at"].as_i64().unwrap_or(0)));
            Ok(json!({"history": items.iter().map(|d| d.body.clone()).collect::<Vec<_>>()}))
        });
        b.op("channels.plan", |tx, i| {
            let topic = text(&i, "topic").to_string();
            let default = answers(tx, "channels.topic", "topics").iter().find(|t| t["topic"] == topic.as_str()).map(|t| t["default"] != false).unwrap_or(true);
            let route = tx.get(ROUTES, &topic)?.map(|d| d.body).unwrap_or(json!({}));
            if !route["enabled"].as_bool().unwrap_or(default) {
                return Ok(json!({"targets": []}));
            }
            let since = tx.now() - 3_600_000;
            if tx.query(HISTORY, &Query::new().limit(500))?.items.iter().filter(|d| d.body["at"].as_i64().unwrap_or(0) >= since).count() >= PER_HOUR {
                return Ok(json!({"targets": [], "limited": true}));
            }
            let chosen: Option<Vec<String>> = route["connections"].as_array().filter(|c| !c.is_empty()).map(|c| c.iter().filter_map(|x| x.as_str().map(String::from)).collect());
            let mut targets = vec![];
            for k in kinds_of(tx) {
                for c in k["connections"].as_array().into_iter().flatten().filter(|c| c["enabled"] != false) {
                    if chosen.as_ref().is_none_or(|ch| ch.iter().any(|x| x == text(c, "id"))) {
                        targets.push(json!({"kind": k["kind"], "id": c["id"], "label": c["label"], "send_op": k["ops"]["send"], "inbound": k["inbound"] == true, "buttons": k["buttons"] == true}));
                    }
                }
            }
            Ok(json!({"targets": targets}))
        });
        b.op("channels.record", |tx, i| {
            let mut body = i.clone();
            body["at"] = json!(tx.now());
            tx.create(HISTORY, body)?;
            let mut all = tx.query(HISTORY, &Query::new().limit(1000))?.items;
            if all.len() > KEEP {
                all.sort_by_key(|d| d.body["at"].as_i64().unwrap_or(0));
                for old in all.iter().take(all.len() - KEEP) {
                    tx.delete(HISTORY, &old.id)?;
                }
            }
            Ok(json!({"ok": true}))
        });
        b.outbound("channels.notify", |cx, i| {
            let topic = text(&i, "topic").to_string();
            let plan = cx.call("channels.plan", json!({"topic": topic}))?;
            let (mut sent, mut failed) = (0, 0);
            for t in plan["targets"].as_array().into_iter().flatten() {
                // a hint on how to answer goes only where an answer can come back
                let press = t["buttons"] == true && i["buttons"].as_array().is_some_and(|b| !b.is_empty());
                let said = match text(&i, "reply_hint") {
                    _ if press => text(&i, "text").to_string(),
                    h if t["inbound"] == true && !h.is_empty() => format!("{}\n{h}", text(&i, "text")),
                    _ => text(&i, "text").to_string(),
                };
                let mut message = json!({"id": t["id"], "title": i["title"], "text": said, "link": i["link"]});
                if press {
                    message["buttons"] = json!([i["buttons"]]);
                }
                let r = cx.call(text(t, "send_op"), message);
                let (ok, error) = match &r {
                    Ok(_) => (true, String::new()),
                    Err(e) => (false, e.message.chars().take(300).collect()),
                };
                if ok { sent += 1 } else { failed += 1 }
                let _ = cx.call("channels.record", json!({"topic": topic, "kind": text(t, "kind"), "label": text(t, "label"), "ok": ok, "error": error, "title": text(&i, "title")}));
            }
            Ok(json!({"sent": sent, "failed": failed, "limited": plan["limited"] == true}))
        });
        b.provide("actions.action", |_, _| Ok(json!({})));
        b.outbound("channels.message", |cx, i| {
            let r = cx.call("channels.notify", json!({"topic": "message", "title": text(&i, "title"), "text": i["text"]}))?;
            // here the message is the whole work, so one that reached nobody is not done
            let why = |reason: &str, said: &str| Err(Error::new(Category::Conflict, reason, said).with_reason(reason));
            match (r["sent"].as_i64().unwrap_or(0), r["failed"].as_i64().unwrap_or(0)) {
                (0, _) if r["limited"] == true => why("channels.limited", "you were sent as many messages as one hour may bring"),
                (0, 0) => why("channels.nowhere", "you have no channel that is on for this"),
                (0, _) => why("channels.not_sent", "none of your channels took the message"),
                (sent, failed) => Ok(json!({"sent": sent, "failed": failed})),
            }
        });
        b.op("channels.handlers", |tx, _| {
            let all = tx.extension_call("channels.inbound", json!({})).unwrap_or_default();
            // what a handler's work goes on with counts only when the operator granted it to this plugin, in the words of whose it is
            let may = tx.callable();
            let (mut ops, mut more, mut later) = (vec![], vec![], vec![]);
            for out in all.as_array().into_iter().flatten().filter(|a| a["ok"] == true).map(|a| &a["output"]) {
                // one operation, or a list of them
                let named: Vec<Value> = out["op"].as_array().cloned().unwrap_or_else(|| vec![out["op"].clone()]).into_iter().filter(|o| o.is_string()).collect();
                if out["more"] == true {
                    more.extend(named.iter().cloned());
                }
                ops.extend(named);
                for op in out["later"].as_array().into_iter().flatten() {
                    if let Some(o) = may.iter().find(|o| o["operation"] == *op).filter(|_| !later.iter().any(|l: &Value| l["operation"] == *op)) {
                        later.push(json!({"operation": op, "description": text(o, "description")}));
                    }
                }
            }
            Ok(json!({"ops": ops, "more": more, "later": later}))
        });
        b.outbound("channels.receive", |cx, i| {
            let kinds = cx.call("channels.kinds", json!({}))?;
            let k = kinds["kinds"].as_array().into_iter().flatten().find(|k| k["kind"] == i["kind"]).ok_or_else(|| Error::not_found("channel kind"))?;
            let label = k["connections"].as_array().and_then(|c| c.iter().find(|c| c["id"] == i["id"])).map(|c| text(c, "label").to_string()).ok_or_else(|| Error::not_found("connection"))?;
            let handlers = cx.call("channels.handlers", json!({}))?;
            for op in handlers["ops"].as_array().into_iter().flatten().filter_map(|o| o.as_str()) {
                // a handler that fails is passed over, so one broken product plugin cannot silence the others
                let more = handlers["more"].as_array().is_some_and(|m| m.iter().any(|o| o == op));
                // one that knows words only is handed nothing without any
                if !more && (!text(&i, "press").is_empty() || text(&i, "text").is_empty() || i["forwarded"] == true) {
                    continue;
                }
                let words = if more { text(&i, "text").to_string() } else { text(&i, "text").chars().take(1000).collect() };
                let mut said = json!({"kind": i["kind"], "id": i["id"], "label": label, "text": words});
                for k in ["topic", "press", "message", "files", "forwarded"].into_iter().filter(|k| more && !i[*k].is_null()) {
                    said[k] = i[k].clone();
                }
                let Ok(r) = cx.call(op, said) else { continue };
                if r["handled"] != true {
                    continue;
                }
                let reply = text(&r, "reply");
                let mut back = json!({"id": i["id"], "text": reply});
                if !text(&i, "topic").is_empty() {
                    back["topic"] = i["topic"].clone();
                }
                let replied = !reply.is_empty() && cx.call(text(&k["ops"], "send"), back).is_ok();
                return Ok(json!({"handled": true, "replied": replied}));
            }
            Ok(json!({"handled": false, "replied": false}))
        });
        b.outbound("channels.test", |cx, i| {
            let kinds = cx.call("channels.kinds", json!({}))?;
            let k = kinds["kinds"].as_array().into_iter().flatten().find(|k| k["kind"] == i["kind"]).ok_or_else(|| Error::not_found("channel kind"))?;
            if !k["connections"].as_array().is_some_and(|c| c.iter().any(|c| c["id"] == i["id"])) {
                return Err(Error::not_found("connection"));
            }
            let r = cx.call(text(&k["ops"], "send"), json!({"id": i["id"], "title": "Test", "text": "This is a test message. If you can read it, this channel works."}));
            let (ok, error) = match &r {
                Ok(_) => (true, String::new()),
                Err(e) => (false, e.message.chars().take(300).collect()),
            };
            let _ = cx.call("channels.record", json!({"topic": "test", "kind": i["kind"], "label": k["connections"].as_array().and_then(|c| c.iter().find(|c| c["id"] == i["id"])).map(|c| text(c, "label")).unwrap_or(""), "ok": ok, "error": error, "title": "Test"}));
            r.map(|_| json!({"ok": true}))
        });
    }
}
