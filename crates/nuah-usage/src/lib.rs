// SPDX-License-Identifier: Apache-2.0
//! Usage: what was used, by whom and what it cost, for anything that is counted (pages printed, minutes, tokens). A source and its units
//! are free words; this plugin knows none of them. What was asked and answered is never kept.
//!
//! [`Budgets`] is a second plugin: a limit on what is spent. It leans on Usage; Usage knows nothing of it.
#![recursion_limit = "256"]

mod budgets;
mod day;
pub use budgets::Budgets;

use nuah_kernel::*;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub const RECORDS: &str = "usage.records";
pub const DAYS: &str = "usage.days";
/// The same sums for one kind of use, and for one item.
pub const PARTS: &str = "usage.parts";
const PAGE: usize = 500;
/// Money is kept in billionths, as whole numbers.
const PART: f64 = 1e9;
const MOST_MONEY: f64 = 1e6;

pub(crate) fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

/// Whose work this is, and the plugin when it asks as itself. Both come from the Core, never from the input.
pub(crate) fn on_behalf(who: &Identity) -> (String, Option<String>) {
    // only the Core gives this role, so nobody who signs in can name another person here
    if who.has_role(&format!("plugin:{}", who.subject)) {
        return (who.acting_for.clone().unwrap_or_else(|| who.subject.clone()), Some(who.subject.clone()));
    }
    (who.subject.clone(), None)
}

/// A name in one line, as it is kept.
pub(crate) fn word(i: &Value, k: &str) -> Result<String> {
    let w = text(i, k).trim();
    if w.is_empty() || w.chars().any(char::is_control) {
        return Err(Error::invalid(k, "is a name in one line"));
    }
    Ok(w.into())
}

pub(crate) fn currency(i: &Value) -> Result<String> {
    let c = text(i, "currency").trim().to_uppercase();
    if c.is_empty() || !c.chars().all(|x| x.is_ascii_alphanumeric()) {
        return Err(Error::invalid("currency", "is a code such as USD"));
    }
    Ok(c)
}

/// Zero means free, so the smallest amount that is something stays something.
pub(crate) fn parts(amount: f64) -> i64 {
    let n = (amount * PART).round() as i64;
    if n == 0 && amount > 0.0 { 1 } else { n }
}
pub(crate) fn money(parts: i64) -> f64 {
    parts as f64 / PART
}

pub(crate) fn key(of: &[&str]) -> String {
    format!("{:x}", Sha256::digest(json!(of).to_string().as_bytes()))[..32].to_string()
}

pub(crate) fn item_of(i: &Value) -> Result<Value> {
    Ok(json!({"type": word(&i["item"], "type")?, "id": word(&i["item"], "id")?}))
}
/// An item as the sums name it: nothing of the item can be read from it.
pub(crate) fn part(item: &Value) -> String {
    if item.is_object() { key(&[text(item, "type"), text(item, "id")]) } else { String::new() }
}

/// Every document a query finds, page by page.
pub(crate) fn all(tx: &Tx, collection: &str, q: &Query) -> Result<Vec<Doc>> {
    let (mut out, mut from) = (vec![], Some(0));
    while let Some(n) = from {
        let page = tx.query(collection, &q.clone().limit(PAGE).offset(n))?;
        out.extend(page.items);
        from = page.next;
    }
    Ok(out)
}

/// The queries that together find what this person may see: their own, and what others used of something shared when they look after it.
fn seen(tx: &Tx, i: &Value) -> Result<Vec<Query>> {
    let me = on_behalf(tx.who()).0;
    let mut out = vec![Query::new().eq("person", me.as_str())];
    if tx.holds("usage.all")? {
        out.push(Query::new().ne("person", me.as_str()).eq("shared", true));
    }
    for q in &mut out {
        *q = q.clone().gte("at", i["from"].clone()).lt("at", i["to"].clone());
        for k in ["source", "what", "person"] {
            if let Some(v) = i["filter"][k].as_str() {
                *q = q.clone().eq(k, v);
            }
        }
    }
    Ok(out)
}

/// What somebody used something on is theirs to know: a file or a chat of theirs is not named to who looks after the costs.
fn only_own_items(tx: &Tx, docs: &mut [Doc]) {
    let me = on_behalf(tx.who()).0;
    for d in docs.iter_mut().filter(|d| d.body["person"] != me.as_str()) {
        d.body["item"] = Value::Null;
    }
}

fn group_of(b: &Value, by: &str) -> String {
    match by {
        "day" => day::name(day::of(b["at"].as_i64().unwrap_or(0))),
        "item" if b["item"].is_object() => format!("{}:{}", text(&b["item"], "type"), text(&b["item"], "id")),
        "item" => String::new(),
        _ => text(b, by).into(),
    }
}

fn plus(a: &Value, b: &Value) -> Value {
    match (a.as_i64(), b.as_i64()) {
        (Some(x), Some(y)) => x.checked_add(y).map_or(json!(x as f64 + y as f64), |s| json!(s)),
        _ => json!(a.as_f64().unwrap_or(0.0) + b.as_f64().unwrap_or(0.0)),
    }
}

#[derive(Default)]
struct Row {
    count: i64,
    failed: i64,
    cost: i64,
    units: Map<String, Value>,
}

/// One row for each group and currency. Two currencies are never added, and what had no price has a row of its own.
fn rows(docs: &[Doc], by: &str) -> Vec<Value> {
    let mut rows: BTreeMap<(String, Option<String>), Row> = BTreeMap::new();
    for d in docs {
        let b = &d.body;
        let r = rows.entry((group_of(b, by), b["currency"].as_str().map(String::from))).or_default();
        // a correction is no second use
        if b["corrects"].is_null() {
            r.count += 1;
            r.failed += i64::from(b["ok"] == false);
        }
        r.cost = r.cost.saturating_add(b["cost"].as_i64().unwrap_or(0));
        for (k, n) in b["units"].as_object().into_iter().flatten() {
            let sum = plus(r.units.get(k).unwrap_or(&json!(0)), n);
            r.units.insert(k.clone(), sum);
        }
    }
    rows.into_iter()
        .map(|((k, c), r)| json!({"key": k, "cost": c.as_ref().map(|_| money(r.cost)), "currency": c, "count": r.count, "failed": r.failed, "units": r.units}))
        .collect()
}

fn view(d: &Doc) -> Value {
    let b = &d.body;
    let mut v = json!({"id": d.id});
    for k in ["at", "person", "by", "source", "what", "detail", "units", "item", "ok", "shared", "estimated", "corrects", "written"] {
        if !b[k].is_null() {
            v[k] = b[k].clone();
        }
    }
    if let Some(c) = b["cost"].as_i64() {
        v["cost"] = json!({"amount": money(c), "currency": b["currency"]});
    }
    v
}

/// Whether a plugin asks as itself, which takes the operator's grant for this very Operation, or somebody who holds the permission.
pub(crate) fn admit(tx: &Tx, permission: &str) -> Result<()> {
    if on_behalf(tx.who()).1.is_some() || tx.holds(permission)? {
        return Ok(());
    }
    Err(Error::denied(permission))
}

/// Add to a sum. It is written in the transaction of the record, so it is never behind.
fn add(tx: &mut Tx, collection: &str, id: &[&str], mut row: Value, cost: i64) -> Result<()> {
    let id = key(id);
    let before = tx.get(collection, &id)?.and_then(|d| d.body["cost"].as_i64()).unwrap_or(0);
    row["cost"] = json!(before.saturating_add(cost));
    tx.put(collection, &id, row, Expect::Any)?;
    Ok(())
}

/// Write one entry and add its cost to every sum it belongs to.
fn write(tx: &mut Tx, id: &str, mut body: Value) -> Result<()> {
    let at = body["at"].as_i64().unwrap_or(0);
    body["order"] = json!(format!("{at:015}-{id}"));
    if let Some(cost) = body["cost"].as_i64() {
        let (person, source, what, c, item) = (text(&body, "person"), text(&body, "source"), text(&body, "what"), text(&body, "currency"), part(&body["item"]));
        let n = day::of(at);
        let day = n.to_string();
        let row = json!({"day": n, "person": person, "source": source, "currency": c});
        add(tx, DAYS, &[&day, person, source, c], row.clone(), cost)?;
        let mut of = |item: &str| {
            let mut row = row.clone();
            (row["what"], row["item"]) = (json!(what), json!(item));
            add(tx, PARTS, &[&day, person, source, c, what, item], row, cost)
        };
        of("")?;
        if !item.is_empty() {
            of(&item)?;
        }
    }
    tx.put(RECORDS, id, body, Expect::Absent)?;
    Ok(())
}

/// What an entry says of the use itself. Whose it is and when it was are not read here: they are never taken from an ordinary caller.
fn entry(i: &Value) -> Result<Value> {
    if let Some(k) = i["units"].as_object().into_iter().flatten().map(|(k, _)| k).find(|k| k.is_empty() || k.chars().count() > 40 || k.chars().any(char::is_control)) {
        return Err(Error::invalid("units", &format!("names a unit in a few words, not {} characters", k.chars().count())));
    }
    let mut body = json!({"source": word(i, "source")?, "what": word(i, "what")?, "units": i["units"], "ok": i["ok"] != false, "shared": i["shared"] == true});
    if i["detail"].is_string() {
        body["detail"] = json!(word(i, "detail")?);
    }
    if i["item"].is_object() {
        body["item"] = item_of(i)?;
    }
    if i["cost"].is_object() {
        body["cost"] = json!(parts(i["cost"]["amount"].as_f64().unwrap_or(0.0)));
        body["currency"] = json!(currency(&i["cost"])?);
        if i["estimated"] == true {
            body["estimated"] = json!(true);
        }
    }
    Ok(body)
}

fn announce(tx: &mut Tx, id: &str, body: &Value) -> Result<()> {
    let person = text(body, "person");
    tx.emit("usage.recorded", Audience::subject(person), json!({"id": id, "person": person, "source": body["source"], "currency": body["currency"]}))
}

/// `usage.record`. Public for tests that put something in its way.
#[doc(hidden)]
pub fn record(tx: &mut Tx, i: &Value) -> Result<Value> {
    admit(tx, "usage.record")?;
    let (person, by) = on_behalf(tx.who());
    let (id, mut body) = (tx.new_id(), entry(i)?);
    (body["at"], body["person"]) = (json!(tx.now()), json!(person));
    if let Some(at) = i["at"].as_i64().filter(|at| *at != tx.now()) {
        // a person who names another day would get round the limit of today
        if by.is_none() || at > tx.now() {
            return Err(Error::invalid("at", "is a time that has been, and only a plugin that writes as itself may name it"));
        }
        (body["at"], body["written"]) = (json!(at), json!(tx.now()));
    }
    if let Some(by) = by {
        body["by"] = json!(by);
    }
    write(tx, &id, body.clone())?;
    announce(tx, &id, &body)?;
    Ok(json!({"id": id}))
}

pub struct Usage;

impl Plugin for Usage {
    fn manifest(&self) -> Manifest {
        let name = |n: u64| json!({"type": "string", "minLength": 1, "maxLength": n});
        let units = json!({"type": "object", "maxProperties": 20, "additionalProperties": {"type": "number", "minimum": 0}});
        let cost = json!({"type": "object", "required": ["amount", "currency"], "additionalProperties": false, "properties": {"amount": {"type": "number", "minimum": 0, "maximum": MOST_MONEY}, "currency": name(12)}});
        let item = json!({"type": "object", "required": ["type", "id"], "additionalProperties": false, "properties": {"type": name(80), "id": name(200)}});
        let filter = json!({"type": "object", "additionalProperties": false, "properties": {"source": name(80), "what": name(120), "person": name(200)}});
        let row = json!({"type": "object", "required": ["key", "currency", "cost", "count", "failed", "units"], "properties": {"key": {"type": "string"}, "currency": {"type": ["string", "null"]}, "cost": {"type": ["number", "null"]}, "count": {"type": "integer"}, "failed": {"type": "integer"}, "units": units}});
        let record = json!({"type": "object", "required": ["id", "at", "person", "source", "what", "units", "ok", "shared"], "properties": {"id": {"type": "string"}, "at": {"type": "integer"}, "person": {"type": "string"}, "by": {"type": "string"}, "source": {"type": "string"}, "what": {"type": "string"}, "detail": {"type": "string"}, "units": units, "cost": {"type": "object", "required": ["amount", "currency"], "properties": {"amount": {"type": "number"}, "currency": {"type": "string"}}}, "item": item, "ok": {"type": "boolean"}, "shared": {"type": "boolean"}, "estimated": {"type": "boolean"}, "corrects": {"type": "string"}, "written": {"type": "integer"}}});
        let mut detail = name(300);
        detail["description"] = json!("A closer name within `what`, such as the model. Shown, and no sum is kept of it");
        let one = json!({"source": name(80), "what": name(120), "detail": detail, "units": units, "cost": cost, "estimated": {"type": "boolean"}, "item": item, "ok": {"type": "boolean"}, "shared": {"type": "boolean"}, "at": {"type": "integer", "minimum": 0}});
        let mut old = one.clone();
        (old["key"], old["person"]) = (name(200), name(200));
        serde_json::from_value(json!({
            "id": "@nuah/usage", "version": "0.1.0", "name": "Usage", "namespaces": ["usage"],
            "description": "What was used, by whom, and what it cost: for anything that is counted. What was asked or answered is never kept",
            "requires": {"capabilities": ["emit"]},
            "permissions": {
                "usage.record": {"description": "Write down your own use. Take it from people when nobody may write by hand; a plugin that writes as itself needs only its grant to call usage.record", "default": ["admin", "member"]},
                "usage.correct": {"description": "Correct what an entry cost, where you may see it. A plugin that writes as itself corrects its own entries without this", "default": ["admin"]},
                "usage.import": {"description": "Bring in the entries of an older book, for any person and time. Only for the plugin that moves them (`plugin:<id>`), for as long as the move takes: a person who holds it still may not", "default": []},
                "usage.read": {"description": "See what you used", "default": ["admin", "member"]},
                "usage.all": {"description": "See what everybody used of what is shared", "default": ["admin"]}},
            "events": {"usage.recorded": {"description": "Something was used", "data": {"type": "object", "additionalProperties": false, "required": ["id", "person", "source", "currency"], "properties": {"id": {"type": "string"}, "person": {"type": "string"}, "source": {"type": "string"}, "currency": {"type": ["string", "null"]}}}}},
            "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/usage.json")).expect("the schema file is JSON")},
            "operations": {
                "usage.record": {"kind": "command", "signed_in": true,
                    "description": "Write down one use. `source` is who counts (use the plugin's namespace), `what` the kind of thing, never words of a person. Whose it is comes from the call. With `shared` the source is paid for together, and who looks after that sees it too. Without `cost` the price is not known, which is not the same as free: never send zero for it. `estimated` says that the cost was worked out and not told by the service. A plugin that writes as itself and only learns later how work ended names its time in `at`",
                    "input": {"type": "object", "required": ["source", "what", "units"], "additionalProperties": false, "properties": one},
                    "output": {"type": "object", "required": ["id"], "properties": {"id": {"type": "string"}}}},
                "usage.correct": {"kind": "command", "signed_in": true,
                    "description": "Say what an entry really cost, all in all. The entry stays as it is; a second one takes the difference, on the day of the first. Saying the same again writes nothing, and then there is no `id`. For the plugin that wrote the entry as itself, or who holds usage.correct and may see it",
                    "input": {"type": "object", "required": ["id", "cost"], "additionalProperties": false, "properties": {"id": name(100), "cost": cost}},
                    "output": {"type": "object", "required": ["corrected"], "properties": {"corrected": {"type": "boolean"}, "id": {"type": "string"}}}},
                "usage.import": {"kind": "command", "permission": "usage.import",
                    "description": "Bring in entries another plugin kept, with their time and person. Only for a plugin that holds the permission and calls as itself. `key` is the entry's old id: one that is here already is left as it is, so a move can be repeated. All of a call is written or nothing. Leave `cost` out where it was not known, also when the old book said zero for that. Nobody is told of old entries, but limits count them",
                    "input": {"type": "object", "required": ["entries"], "additionalProperties": false, "properties": {"entries": {"type": "array", "minItems": 1, "maxItems": 200, "items": {"type": "object", "required": ["key", "at", "person", "source", "what", "units"], "additionalProperties": false, "properties": old}}}},
                    "output": {"type": "object", "required": ["written", "present"], "properties": {"written": {"type": "integer"}, "present": {"type": "integer"}}}},
                "usage.summary": {"kind": "query", "permission": "usage.read",
                    "description": "What was used from `from` until `to`, a row for each group and currency; a day is one in UTC. Your own, and what is shared when you may see everybody's",
                    "input": {"type": "object", "required": ["from", "to", "by"], "additionalProperties": false, "properties": {"from": {"type": "integer"}, "to": {"type": "integer"}, "by": {"type": "string", "enum": ["day", "source", "what", "person", "item"]}, "filter": filter}},
                    "output": {"type": "object", "required": ["rows", "totals"], "properties": {"rows": {"type": "array", "items": row}, "totals": {"type": "array", "items": row}}}},
                "usage.list": {"kind": "query", "permission": "usage.read", "description": "Each use, newest first. Go on with `next` as `before`",
                    "input": {"type": "object", "required": ["from", "to"], "additionalProperties": false, "properties": {"from": {"type": "integer"}, "to": {"type": "integer"}, "before": {"type": "string", "maxLength": 200}, "limit": {"type": "integer", "minimum": 1, "maximum": 200}, "filter": filter}},
                    "output": {"type": "object", "required": ["records", "next"], "properties": {"records": {"type": "array", "items": record}, "next": {"type": ["string", "null"]}}}}
            }
        }))
        .expect("a valid manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("usage.record", |tx, i| record(tx, &i));
        b.op("usage.correct", |tx, i| {
            let (me, plugin) = on_behalf(tx.who());
            let looks_after = plugin.is_none() && tx.holds("usage.correct")?;
            // one that may not be corrected answers like one that is not there
            let first = tx.get(RECORDS, text(&i, "id"))?.filter(|d| match &plugin {
                Some(p) => d.body["by"] == p.as_str(),
                None => looks_after && (d.body["shared"] == true || d.body["person"] == me.as_str()),
            });
            let first = first.filter(|d| d.body["corrects"].is_null()).ok_or_else(|| Error::not_found("entry"))?;
            let (c, real) = (currency(&i["cost"])?, parts(i["cost"]["amount"].as_f64().unwrap_or(0.0)));
            let mut known = vec![first.clone()];
            known.extend(all(tx, RECORDS, &Query::new().eq("corrects", first.id.as_str()))?);
            if known.iter().any(|d| d.body["currency"].as_str().is_some_and(|x| x != c)) {
                return Err(Error::invalid("currency", "is not the one of the entry"));
            }
            let priced = known.iter().any(|d| d.body["cost"].is_i64());
            let more = real.saturating_sub(known.iter().fold(0, |n, d| d.body["cost"].as_i64().unwrap_or(0).saturating_add(n)));
            if more == 0 && priced {
                return Ok(json!({"corrected": false}));
            }
            let (id, f) = (tx.new_id(), &first.body);
            let mut body = json!({"at": f["at"], "written": tx.now(), "corrects": first.id, "person": f["person"], "by": tx.who().subject, "source": f["source"], "what": f["what"], "units": {}, "cost": more, "currency": c, "ok": f["ok"], "shared": f["shared"]});
            for k in ["item", "detail"] {
                if !f[k].is_null() {
                    body[k] = f[k].clone();
                }
            }
            write(tx, &id, body.clone())?;
            announce(tx, &id, &body)?;
            Ok(json!({"corrected": true, "id": id}))
        });
        b.op("usage.import", |tx, i| {
            let mover = on_behalf(tx.who()).1.ok_or_else(|| Error::denied("usage.import"))?;
            let (mut written, mut present) = (0, 0);
            for e in i["entries"].as_array().into_iter().flatten() {
                let id = key(&["import", &mover, text(e, "key")]);
                if tx.get(RECORDS, &id)?.is_some() {
                    present += 1;
                    continue;
                }
                if e["at"].as_i64().is_none_or(|at| at > tx.now()) {
                    return Err(Error::invalid("at", "is a time that has been"));
                }
                let mut body = entry(e)?;
                (body["at"], body["person"], body["by"]) = (e["at"].clone(), json!(word(e, "person")?), json!(mover));
                write(tx, &id, body)?;
                written += 1;
            }
            Ok(json!({"written": written, "present": present}))
        });
        b.op("usage.summary", |tx, i| {
            let mut docs = vec![];
            for q in seen(tx, &i)? {
                docs.extend(all(tx, RECORDS, &q)?);
            }
            only_own_items(tx, &mut docs);
            Ok(json!({"rows": rows(&docs, text(&i, "by")), "totals": rows(&docs, "")}))
        });
        b.op("usage.list", |tx, i| {
            let limit = i["limit"].as_u64().unwrap_or(50) as usize;
            let mut docs = vec![];
            for mut q in seen(tx, &i)? {
                if let Some(b) = i["before"].as_str() {
                    q = q.lt("order", b);
                }
                docs.extend(tx.query(RECORDS, &q.desc("order").limit(limit + 1))?.items);
            }
            only_own_items(tx, &mut docs);
            docs.sort_by(|a, b| text(&b.body, "order").cmp(text(&a.body, "order")));
            let more = docs.len() > limit;
            docs.truncate(limit);
            let next = docs.last().filter(|_| more).map(|d| d.body["order"].clone());
            Ok(json!({"records": docs.iter().map(view).collect::<Vec<_>>(), "next": next}))
        });
    }
}
