// SPDX-License-Identifier: Apache-2.0
//! Rules: when this happens, and this is true, do that. What can happen is what plugins offer at the point `triggers.event`; what can be done
//! is the list of `@nuah/actions`. This plugin knows neither.
//!
//! An Event is heard once for everybody and set down for each rule it may concern; the rule then runs as its person, under the yes they
//! gave when they saved it, and only for an Event they may see. What a rule does never starts a rule, also not through work that goes on
//! later or through other plugins, and a rule runs a limited number of times an hour.
#![recursion_limit = "256"]

use nuah_kernel::*;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

pub const RULES: &str = "triggers.rules";
/// Which rules wait for which Event, without their words.
pub const INDEX: &str = "triggers.index";
/// What happened and has still to be looked at by a rule.
pub const WAITING: &str = "triggers.waiting";
pub const MAX_RULES: usize = 50;
const MAX_ACTIVE: usize = 16;
const ID: &str = "@nuah/triggers";
const HOUR_MS: i64 = 3_600_000;
const DAY_MS: i64 = 24 * HOUR_MS;
/// What happened longer ago than this is no longer acted on.
const STALE_MS: i64 = DAY_MS;

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

/// `task.title` in the data of an Event.
fn at_path<'a>(v: &'a Value, path: &str) -> &'a Value {
    path.split('.').fold(v, |v, k| &v[k])
}

fn word(v: &Value) -> String {
    let s = match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        v => v.to_string(),
    };
    s.chars().take(500).collect()
}

/// The words of an action with what happened put in: `{title}`. Put in once, so words that came from outside are never read as a place.
pub fn fill(input: &Value, words: &Value) -> Value {
    match input {
        Value::String(s) => {
            let (mut out, mut rest) = (String::new(), s.as_str());
            while let Some(a) = rest.find('{') {
                out.push_str(&rest[..a]);
                rest = &rest[a..];
                match rest.find('}').map(|z| (&rest[1..z], &rest[z + 1..])) {
                    Some((name, after)) if words[name].is_string() => {
                        out.push_str(text(words, name));
                        rest = after;
                    }
                    _ => {
                        out.push('{');
                        rest = &rest[1..];
                    }
                }
            }
            out.push_str(rest);
            json!(out)
        }
        Value::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), fill(v, words))).collect()),
        Value::Array(a) => Value::Array(a.iter().map(|v| fill(v, words)).collect()),
        v => v.clone(),
    }
}

fn number(s: &str) -> Option<f64> {
    s.trim().parse().ok().filter(|n: &f64| n.is_finite())
}

/// Whether every condition holds; capitals make no difference, and what is no number is neither more nor less than one.
pub fn holds(only: &Value, words: &Value) -> bool {
    only.as_array().into_iter().flatten().all(|c| {
        let (have, want) = (text(words, text(c, "field")).trim().to_lowercase(), text(c, "value").trim().to_lowercase());
        match text(c, "is") {
            "contains" => have.contains(&want),
            "is" => have == want,
            "is_not" => have != want,
            "at_least" => number(&have).zip(number(&want)).is_some_and(|(have, want)| have >= want),
            "at_most" => number(&have).zip(number(&want)).is_some_and(|(have, want)| have <= want),
            _ => false,
        }
    })
}

/// What can happen, as the plugins offer it.
fn offered(tx: &mut Tx) -> Result<Vec<Value>> {
    let mut out: Vec<Value> = vec![];
    for p in tx.provided("triggers.event")? {
        for e in p["data"]["events"].as_array().into_iter().flatten() {
            if !out.iter().any(|o| o["id"] == e["id"]) {
                let mut e = e.clone();
                e["plugin"] = p["plugin"].clone();
                out.push(e);
            }
        }
    }
    Ok(out)
}

/// What a person approves by saving: that this is done when it happens, and what the work of its action goes on to do after it.
fn approve(tx: &mut Tx, what: String, later: &Value, until: Millis) -> Result<String> {
    let (mut purpose, mut operations) = (what, vec!["triggers.fire".to_string()]);
    for (n, o) in later.as_array().into_iter().flatten().enumerate() {
        let (op, said) = (text(o, "operation"), text(o, "description"));
        purpose += if n == 0 { ". Its work may go on with: " } else { "; " };
        purpose += if said.is_empty() { op } else { said };
        operations.push(op.into());
    }
    tx.delegate(NewDelegation { purpose, operations, until })
}

/// What an approval holds beside starting it.
fn later(all: &[Delegation], yes: &Value) -> Vec<String> {
    let held = all.iter().find(|d| *yes == d.id.as_str());
    held.into_iter().flat_map(|d| d.operations.clone()).filter(|op| op != "triggers.fire").collect()
}

fn view(tx: &Tx, d: &Doc, approved: &[Delegation]) -> Result<Value> {
    let b = &d.body;
    let waits = tx.get(INDEX, &d.id)?;
    let live = waits.is_some() && b["until"].as_i64().unwrap_or(0) > tx.now();
    let state = if b["enabled"] == false { "off" } else if live { "on" } else { "ended" };
    Ok(json!({"id": d.id, "name": b["name"], "event": b["event"], "only": b["only"], "action": b["action"], "input": b["input"], "state": state, "last": b["last"], "until": b["until"],
        "later": waits.map(|x| later(approved, &x.body["delegation"])).unwrap_or_default()}))
}

/// Take back the yes given for a rule, and stop listening for it.
fn withdraw(tx: &mut Tx, id: &str) -> Result<()> {
    if let Some(x) = tx.get(INDEX, id)? {
        tx.revoke_delegation(text(&x.body, "delegation"))?;
        tx.delete(INDEX, id)?;
    }
    Ok(())
}

fn over(e: &Error) -> bool {
    e.key.starts_with("kernel.delegation_") || e.category == Category::Unauthenticated
}

/// Let the rules look at what waits, each on a thread of its own, so a slow one holds up no other.
fn tick(core: &Core, busy: &Arc<Mutex<BTreeSet<String>>>) {
    let Ok(all) = core.call_as_self("triggers.pending", json!({})) else { return };
    for w in all["waiting"].as_array().into_iter().flatten() {
        let id = text(w, "id").to_string();
        {
            let mut b = busy.lock().unwrap();
            if b.len() >= MAX_ACTIVE || !b.insert(id.clone()) {
                continue;
            }
        }
        let (core, mine, w, key) = (core.clone(), busy.clone(), w.clone(), id.clone());
        let started = std::thread::Builder::new().name("nuah-triggers-one".into()).spawn(move || {
            let r = core.call_delegated(text(&w, "delegation"), "triggers.fire", json!({"id": key}));
            // done or not, it was this rule's one look at what happened
            let ended = r.as_ref().err().is_some_and(over);
            let _ = core.call_as_self("triggers.drop", json!({"id": key, "rule": if ended { w["rule"].clone() } else { Value::Null }, "delegation": w["delegation"]}));
            mine.lock().unwrap().remove(&key);
        });
        if started.is_err() {
            busy.lock().unwrap().remove(&id);
        }
    }
}

struct Watch {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
    busy: Arc<Mutex<BTreeSet<String>>>,
}
impl Service for Watch {
    fn stop(mut self: Box<Self>) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        let started = std::time::Instant::now();
        while !self.busy.lock().unwrap().is_empty() && started.elapsed() < std::time::Duration::from_secs(2) {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

pub struct Triggers;

impl Plugin for Triggers {
    fn manifest(&self) -> Manifest {
        let rule = json!({"type": "object", "required": ["id", "name", "event", "only", "action", "input", "state", "last", "until", "later"], "properties": {"later": {"type": "array", "items": {"type": "string"}}, "id": {"type": "string"}, "name": {"type": "string"}, "event": {"type": "string"}, "only": {"type": "array", "items": {"type": "object", "required": ["field", "is", "value"], "properties": {"field": {"type": "string"}, "is": {"type": "string", "enum": ["contains", "is", "is_not", "at_least", "at_most"]}, "value": {"type": "string"}}}}, "action": {"type": "string"}, "input": {"type": "object"}, "state": {"type": "string", "enum": ["on", "off", "ended"]}, "last": {"type": ["integer", "null"]}, "until": {"type": "integer"}}});
        let by_id = json!({"type": "object", "required": ["id"], "properties": {"id": {"type": "string"}}, "additionalProperties": false});
        serde_json::from_value(json!({
            "id": ID, "version": "0.1.0", "name": "Rules", "namespaces": ["triggers"],
            "description": "Your own rules: when this happens, and this is true, do that",
            "requires": {"plugins": ["@nuah/actions"], "extension_points": ["triggers.event@^1"],
                "capabilities": ["serve", "delegate", "call:@nuah/actions:actions.check", "call:@nuah/actions:actions.run", "call:@nuah/actions:actions.note"]},
            "defines": {"extension_points": {"triggers.event": {"policy": "many", "version": "1.0.0", "input": {"type": "object"},
                "description": "What can happen in a plugin that a person may have a rule for, declared without code. `kind` is an Event the plugin announces, which the operator lets this plugin hear. `to` is where the Event's data names the one person it is about: only their rules look at it. A field's `path` is where its words stand in the data",
                "data": {"type": "object", "required": ["events"], "properties": {"events": {"type": "array", "maxItems": 50, "items": {"type": "object", "required": ["id", "kind", "title"], "additionalProperties": false, "properties": {
                    "id": {"type": "string", "minLength": 3, "maxLength": 120}, "kind": {"type": "string"}, "title": {"type": "string", "maxLength": 100}, "icon": {"type": "string", "maxLength": 40}, "to": {"type": "string"},
                    "fields": {"type": "array", "maxItems": 20, "items": {"type": "object", "required": ["name", "title", "path"], "additionalProperties": false, "properties": {"name": {"type": "string"}, "title": {"type": "string", "maxLength": 100}, "path": {"type": "string"}}}}}}}}}}}},
            "listeners": [{"id": "triggers.hear", "on": ["*"], "handler": "triggers.hear", "optional": true}],
            "permissions": {
                "triggers.use": {"description": "Have rules of your own", "default": ["admin", "member"]},
                "triggers.watch": {"description": "See which rules have something to look at, without their words (the service of the instance)", "default": ["plugin:@nuah/triggers"]}},
            "settings_schema": {"type": "object", "additionalProperties": false, "properties": {
                "yes_days": {"type": "integer", "minimum": 1, "maximum": 730, "default": 180, "title": "Days until a person is asked again", "x-tier": "owner", "x-apply": "live"},
                "per_hour": {"type": "integer", "minimum": 1, "maximum": 1000, "default": 30, "title": "Times one rule may run in an hour", "x-tier": "owner", "x-apply": "live"}}},
            "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/triggers.json")).expect("the schema file is JSON")},
            "operations": {
                "triggers.events": {"kind": "query", "permission": "triggers.use", "description": "What can happen that a rule may wait for, and the words each brings", "output": {"type": "object", "required": ["events"], "properties": {"events": {"type": "array", "items": {"type": "object", "required": ["id", "title", "plugin"], "properties": {"id": {"type": "string"}, "plugin": {"type": "string"}, "kind": {"type": "string"}, "title": {"type": "string"}, "icon": {"type": "string"}, "to": {"type": "string"}, "fields": {"type": "array", "items": {"type": "object", "required": ["name", "title"], "properties": {"name": {"type": "string"}, "title": {"type": "string"}, "path": {"type": "string"}}}}}}}}}},
                "triggers.list": {"kind": "query", "permission": "triggers.use", "description": "Your rules. `state` is on, off, or ended: it needs your yes again. `later` is what you approved its work to go on with", "output": {"type": "object", "required": ["rules"], "properties": {"rules": {"type": "array", "items": rule}}}},
                "triggers.save": {"kind": "command", "output": rule, "permission": "triggers.use", "description": "Add a rule, or change the one with this id. Saving is your yes to it and to what its work goes on with `later`, for as long as `until` says. Words of the action may hold `{field}` of what happened. `at_least` and `at_most` compare numbers",
                    "input": {"type": "object", "required": ["name", "event", "action"], "additionalProperties": false, "properties": {
                        "id": {"type": "string"}, "name": {"type": "string", "minLength": 1, "maxLength": 100}, "event": {"type": "string"}, "action": {"type": "string"}, "input": {"type": "object"}, "enabled": {"type": "boolean"},
                        "only": {"type": "array", "maxItems": 5, "items": {"type": "object", "required": ["field", "is", "value"], "additionalProperties": false, "properties": {"field": {"type": "string"}, "is": {"type": "string", "enum": ["contains", "is", "is_not", "at_least", "at_most"]}, "value": {"type": "string", "minLength": 1, "maxLength": 200}}}}}},
                    "reasons": {"triggers.no_event": "Nothing here announces that", "triggers.no_field": "What happens there has no such word", "triggers.no_number": "That compares numbers, and this is none", "triggers.too_many": "You have as many rules as one person may have"}},
                "triggers.delete": {"kind": "command", "output": {"type": "object"}, "permission": "triggers.use", "description": "Remove a rule and take back your yes", "input": by_id},
                "triggers.take": {"kind": "command", "output": {"type": "object"}, "permission": "triggers.use", "description": "Look at something that happened for one of your rules and answer what to do about it (used by triggers.fire)", "input": by_id},
                "triggers.fire": {"kind": "outbound", "output": {"type": "object", "required": ["status"], "properties": {"status": {"type": "string"}, "why": {"type": "string"}}}, "permission": "triggers.use", "description": "Do what a rule says about something that happened (the service calls it, with your yes)", "input": by_id},
                "triggers.pending": {"kind": "query", "output": {"type": "object"}, "permission": "triggers.watch", "description": "Which rules have something to look at"},
                "triggers.drop": {"kind": "command", "output": {"type": "object"}, "permission": "triggers.watch", "description": "Forget something that was looked at, and a rule whose yes has ended",
                    "input": {"type": "object", "required": ["id"], "properties": {"id": {"type": "string"}, "rule": {"type": ["string", "null"]}, "delegation": {"type": "string"}}, "additionalProperties": false}}
            }
        }))
        .expect("a valid manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.listener("triggers.hear", |tx, d| {
            // what a rule did starts no rule, however many steps ago: every approval given to this plugin is a rule's
            if d.event.causes.iter().any(|c| c.plugin == ID) {
                return Ok(());
            }
            let mut q = Query::new().eq("kind", d.event.kind.as_str()).limit(200);
            let mut found = vec![];
            loop {
                let page = tx.query(INDEX, &q)?;
                found.extend(page.items);
                match page.next {
                    Some(n) => q = q.offset(n),
                    None => break,
                }
            }
            if found.is_empty() {
                return Ok(());
            }
            let events = offered(tx)?;
            for x in found {
                let Some(e) = events.iter().find(|e| e["id"] == x.body["event"] && e["kind"] == d.event.kind.as_str()) else { continue };
                let words: serde_json::Map<String, Value> = e["fields"].as_array().into_iter().flatten().map(|f| (text(f, "name").to_string(), json!(word(at_path(&d.event.data, text(f, "path")))))).collect();
                let to = e["to"].as_str().map(|p| json!(word(at_path(&d.event.data, p)))).unwrap_or(Value::Null);
                tx.create(WAITING, json!({"rule": x.id, "delegation": x.body["delegation"], "seq": d.seq, "at": d.at, "words": words, "to": to, "audience": d.event.audience}))?;
            }
            Ok(())
        });
        b.op("triggers.events", |tx, _| Ok(json!({"events": offered(tx)?})));
        b.op("triggers.list", |tx, _| {
            let docs = tx.query(RULES, &Query::new().asc("created").limit(500))?.items;
            let approved = tx.delegations()?;
            Ok(json!({"rules": docs.iter().map(|d| view(tx, d, &approved)).collect::<Result<Vec<_>>>()?}))
        });
        b.op("triggers.save", |tx, i| {
            let old = match i.get("id").and_then(|x| x.as_str()) {
                Some(id) => Some(tx.get(RULES, id)?.ok_or_else(|| Error::not_found("rule"))?),
                None => None,
            };
            if old.is_none() && tx.query(RULES, &Query::new().limit(MAX_RULES))?.items.len() >= MAX_RULES {
                return Err(Error::invalid("name", "is one too many").with_reason("triggers.too_many"));
            }
            let name = text(&i, "name").trim().to_string();
            if name.is_empty() {
                return Err(Error::invalid("name", "is empty"));
            }
            let event = offered(tx)?.into_iter().find(|e| e["id"] == i["event"]).ok_or_else(|| Error::invalid("event", "is announced by nothing here").with_reason("triggers.no_event"))?;
            let only = i.get("only").cloned().unwrap_or(json!([]));
            for c in only.as_array().into_iter().flatten() {
                if !event["fields"].as_array().into_iter().flatten().any(|f| f["name"] == c["field"]) {
                    return Err(Error::invalid("only", "names a word this does not bring").with_reason("triggers.no_field"));
                }
                if text(c, "is").starts_with("at_") && number(text(c, "value")).is_none() {
                    return Err(Error::invalid("only", "compares with something that is no number").with_reason("triggers.no_number"));
                }
            }
            let input = i.get("input").cloned().unwrap_or(json!({}));
            let action = tx.call("actions.check", json!({"action": i["action"], "input": input}))?;
            let now = tx.now();
            let enabled = i["enabled"] != false;
            let until = now + tx.settings()["yes_days"].as_i64().unwrap_or(180) * DAY_MS;
            let mut body = json!({"name": name, "event": i["event"], "only": only, "action": i["action"], "input": input, "enabled": enabled, "until": until,
                "created": old.as_ref().and_then(|o| o.body["created"].as_i64()).unwrap_or(now)});
            for k in ["last", "hour", "in_hour"] {
                if let Some(v) = old.as_ref().map(|o| &o.body[k]).filter(|v| v.is_i64()) {
                    body[k] = v.clone();
                }
            }
            let d = match &old {
                Some(o) => tx.put(RULES, &o.id, body, Expect::Any)?,
                None => tx.create(RULES, body)?,
            };
            withdraw(tx, &d.id)?;
            if enabled {
                let yes = approve(tx, format!("Rule: {name}"), &action["later"], until)?;
                tx.put(INDEX, &d.id, json!({"kind": event["kind"], "event": event["id"], "delegation": yes}), Expect::Any)?;
            }
            view(tx, &d, &tx.delegations()?)
        });
        b.op("triggers.delete", |tx, i| {
            let id = text(&i, "id");
            tx.get(RULES, id)?.ok_or_else(|| Error::not_found("rule"))?;
            withdraw(tx, id)?;
            tx.delete(RULES, id)?;
            Ok(json!({"deleted": true}))
        });
        b.op("triggers.pending", |tx, _| {
            let q = tx.query(WAITING, &Query::new().asc("seq").limit(200))?;
            Ok(json!({"waiting": q.items.iter().map(|d| json!({"id": d.id, "rule": d.body["rule"], "delegation": d.body["delegation"]})).collect::<Vec<_>>()}))
        });
        b.op("triggers.drop", |tx, i| {
            tx.delete(WAITING, text(&i, "id"))?;
            // saved again in between: that is a new yes
            if let Some(rule) = i["rule"].as_str() {
                if tx.get(INDEX, rule)?.is_some_and(|x| x.body["delegation"] == i["delegation"]) {
                    tx.delete(INDEX, rule)?;
                }
            }
            Ok(json!({}))
        });
        b.op("triggers.take", |tx, i| {
            let id = text(&i, "id");
            let Some(w) = tx.get(WAITING, id)? else { return Ok(json!({})) };
            // a rule of someone else is not there, and what waits for it stays
            let Some(mut r) = tx.get(RULES, text(&w.body, "rule"))? else { return Ok(json!({})) };
            tx.delete(WAITING, id)?;
            let (b, now) = (&w.body, tx.now());
            let seen = serde_json::from_value::<Audience>(b["audience"].clone()).ok().map(|a| tx.may_see(&a)).transpose()?.unwrap_or(false);
            let mine = b["to"].is_null() || b["to"] == tx.who().subject.as_str();
            let fresh = now - b["at"].as_i64().unwrap_or(0) < STALE_MS;
            if r.body["enabled"] == false || !seen || !mine || !fresh || !holds(&r.body["only"], &b["words"]) {
                return Ok(json!({}));
            }
            let hour = now.div_euclid(HOUR_MS);
            let n = if r.body["hour"] == hour { r.body["in_hour"].as_i64().unwrap_or(0) } else { 0 } + 1;
            r.body["hour"] = json!(hour);
            r.body["in_hour"] = json!(n);
            let max = tx.settings()["per_hour"].as_i64().unwrap_or(30);
            if n <= max {
                r.body["last"] = json!(now);
            }
            tx.put(RULES, &r.id, r.body.clone(), Expect::Any)?;
            let mut job = json!({"action": r.body["action"], "from": "rule", "from_id": r.id, "from_name": r.body["name"]});
            if n > max {
                // said once an hour, not for each one left out
                job["status"] = json!("skipped");
                job["why"] = json!(format!("more than {max} times in an hour"));
                return Ok(if n == max + 1 { json!({"left_out": job}) } else { json!({}) });
            }
            job["input"] = fill(&r.body["input"], &b["words"]);
            job["key"] = json!(format!("rule:{}:{id}", r.id));
            Ok(json!({"job": job}))
        });
        b.outbound("triggers.fire", |cx, i| {
            let t = cx.call("triggers.take", i)?;
            if t["left_out"].is_object() {
                cx.call("actions.note", t["left_out"].clone())?;
            }
            if t["job"].is_null() {
                return Ok(json!({"status": "nothing to do"}));
            }
            cx.call("actions.run", t["job"].clone())
        });
    }

    fn serve(&self, ctx: ServiceContext) -> Result<Option<Box<dyn Service>>> {
        let (stop, busy) = (Arc::new(AtomicBool::new(false)), Arc::<Mutex<BTreeSet<String>>>::default());
        let (flag, held, core) = (stop.clone(), busy.clone(), ctx.core);
        let handle = std::thread::Builder::new()
            .name("nuah-triggers".into())
            .spawn(move || {
                while !flag.load(Ordering::SeqCst) {
                    tick(&core, &held);
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
            })
            .map_err(|e| Error::internal(format!("cannot start the service of rules: {e}")))?;
        Ok(Some(Box::new(Watch { stop, handle: Some(handle), busy })))
    }
}
