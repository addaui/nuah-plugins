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

pub(crate) fn parts(amount: f64) -> i64 {
    (amount * PART).round() as i64
}
pub(crate) fn money(parts: i64) -> f64 {
    parts as f64 / PART
}

pub(crate) fn key(of: &[&str]) -> String {
    format!("{:x}", Sha256::digest(json!(of).to_string().as_bytes()))[..32].to_string()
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
        r.count += 1;
        r.failed += i64::from(b["ok"] == false);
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
    for k in ["at", "person", "by", "source", "what", "units", "item", "ok", "shared"] {
        if !b[k].is_null() {
            v[k] = b[k].clone();
        }
    }
    if let Some(c) = b["cost"].as_i64() {
        v["cost"] = json!({"amount": money(c), "currency": b["currency"]});
    }
    v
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
        let record = json!({"type": "object", "required": ["id", "at", "person", "source", "what", "units", "ok", "shared"], "properties": {"id": {"type": "string"}, "at": {"type": "integer"}, "person": {"type": "string"}, "by": {"type": "string"}, "source": {"type": "string"}, "what": {"type": "string"}, "units": units, "cost": cost, "item": item, "ok": {"type": "boolean"}, "shared": {"type": "boolean"}}});
        serde_json::from_value(json!({
            "id": "@nuah/usage", "version": "0.1.0", "name": "Usage", "namespaces": ["usage"],
            "description": "What was used, by whom, and what it cost: for anything that is counted. What was asked or answered is never kept",
            "requires": {"capabilities": ["emit"]},
            "permissions": {
                "usage.record": {"description": "Write down your own use. Give it only to the plugins that write (`plugin:<id>`) when nobody may write by hand", "default": ["admin", "member"]},
                "usage.read": {"description": "See what you used", "default": ["admin", "member"]},
                "usage.all": {"description": "See what everybody used of what is shared", "default": ["admin"]}},
            "events": {"usage.recorded": {"description": "Something was used", "data": {"type": "object", "additionalProperties": false, "required": ["id", "person", "source", "currency"], "properties": {"id": {"type": "string"}, "person": {"type": "string"}, "source": {"type": "string"}, "currency": {"type": ["string", "null"]}}}}},
            "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/usage.json")).expect("the schema file is JSON")},
            "operations": {
                "usage.record": {"kind": "command", "permission": "usage.record",
                    "description": "Write down one use. `source` is who counts (use the plugin's namespace), `what` the kind of thing, never words of a person. Whose it is comes from the call. With `shared` the source is paid for together, and who looks after that sees it too. Without `cost` the price is not known, which is not the same as free",
                    "input": {"type": "object", "required": ["source", "what", "units"], "additionalProperties": false, "properties": {"source": name(80), "what": name(120), "units": units, "cost": cost, "item": item, "ok": {"type": "boolean"}, "shared": {"type": "boolean"}}},
                    "output": {"type": "object", "required": ["id"], "properties": {"id": {"type": "string"}}}},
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
        b.op("usage.record", |tx, i| {
            let (person, by) = on_behalf(tx.who());
            let (now, id) = (tx.now(), tx.new_id());
            let source = word(&i, "source")?;
            if let Some(k) = i["units"].as_object().into_iter().flatten().map(|(k, _)| k).find(|k| k.is_empty() || k.chars().count() > 40 || k.chars().any(char::is_control)) {
                return Err(Error::invalid("units", &format!("names a unit in a few words, not {} characters", k.chars().count())));
            }
            let mut body = json!({"order": format!("{now:015}-{id}"), "at": now, "person": person, "source": source, "what": word(&i, "what")?, "units": i["units"], "ok": i["ok"] != false, "shared": i["shared"] == true});
            if let Some(by) = by {
                body["by"] = json!(by);
            }
            if i["item"].is_object() {
                body["item"] = json!({"type": word(&i["item"], "type")?, "id": word(&i["item"], "id")?});
            }
            let mut paid = Value::Null;
            if i["cost"].is_object() {
                let (c, cost, day) = (currency(&i["cost"])?, parts(i["cost"]["amount"].as_f64().unwrap_or(0.0)), day::of(now));
                body["cost"] = json!(cost);
                body["currency"] = json!(c);
                let tally = key(&[&day.to_string(), &person, &source, &c]);
                let before = tx.get(DAYS, &tally)?.and_then(|d| d.body["cost"].as_i64()).unwrap_or(0);
                tx.put(DAYS, &tally, json!({"day": day, "person": person, "source": source, "currency": c, "cost": before.saturating_add(cost)}), Expect::Any)?;
                paid = json!(c);
            }
            tx.put(RECORDS, &id, body, Expect::Absent)?;
            tx.emit("usage.recorded", Audience::subject(&person), json!({"id": id, "person": person, "source": source, "currency": paid}))?;
            Ok(json!({"id": id}))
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
