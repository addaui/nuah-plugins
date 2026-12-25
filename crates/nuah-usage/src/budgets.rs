// SPDX-License-Identifier: Apache-2.0
//! Budgets: a limit on what is spent in a day or a month, for one person or everybody, for one source or all of them.
//!
//! Three ways to ask, from weak to strong:
//! - `budgets.check` answers whether a limit is used up now. Two calls that ask at once may both be let through.
//! - The guard asks the same before any Operation the operator puts under it, so no caller can forget to. It cannot keep money aside
//!   either: the Core prepares an outbound Operation in a read.
//! - `budgets.reserve` keeps the money aside in the same transaction that counts it, so two calls never take the same last piece.
//!
//! A limit that cannot be counted is an error, never a yes.

use crate::{all, currency, day, key, money, on_behalf, parts, text, word, DAYS, MOST_MONEY};
use nuah_kernel::*;
use serde_json::{json, Value};

const LIMITS: &str = "budgets.limits";
const HOLDS: &str = "budgets.holds";
const MANAGE: &str = "budgets.manage";
/// Where people are told, in percent.
const STEPS: [i64; 2] = [100, 80];

fn limits(tx: &Tx) -> Result<Vec<Doc>> {
    let mut out = all(tx, LIMITS, &Query::new())?;
    // a limit of the person says more than one for everybody
    out.sort_by_key(|d| (d.body["person"].is_null(), d.id.clone()));
    Ok(out)
}

fn covers(b: &Value, person: &str, source: &str) -> bool {
    b["person"].as_str().is_none_or(|p| p == person) && b["source"].as_str().is_none_or(|s| s == source)
}

/// What was spent in this period, and what is kept aside.
fn used(tx: &Tx, b: &Value) -> Result<(i64, i64)> {
    let mine = |mut q: Query| {
        for k in ["person", "source", "currency"] {
            if let Some(v) = b[k].as_str() {
                q = q.eq(k, v);
            }
        }
        q
    };
    let sum = |docs: Vec<Doc>| docs.iter().fold(0i64, |n, d| n.saturating_add(d.body["cost"].as_i64().unwrap_or(0)));
    let (from, _) = day::period(text(b, "period"), day::of(tx.now()));
    Ok((sum(all(tx, DAYS, &mine(Query::new().gte("day", from)))?), sum(all(tx, HOLDS, &mine(Query::new().gt("until", tx.now())))?)))
}

fn lifted(tx: &Tx, b: &Value) -> bool {
    b["lifted"].as_i64() == Some(day::period(text(b, "period"), day::of(tx.now())).0)
}

/// What is about to be spent, as far as it is known.
#[derive(Default)]
struct Cost {
    amount: Option<i64>,
    currency: Option<String>,
}
fn cost_of(i: &Value) -> Result<Cost> {
    if !i["cost"].is_object() {
        return Ok(Cost::default());
    }
    Ok(Cost { amount: i["cost"]["amount"].as_f64().map(parts), currency: Some(currency(&i["cost"])?) })
}

/// Why this may not be spent, if it may not. `exact` weighs the amount against what is left of a limit for everybody too; without it
/// asking with one amount after another would tell a person what the others spent.
fn refused(tx: &Tx, person: &str, source: &[&str], cost: &Cost, exact: bool) -> Result<Option<String>> {
    if cost.amount == Some(0) {
        return Ok(None);
    }
    for d in limits(tx)? {
        let b = &d.body;
        let other_money = cost.currency.as_ref().is_some_and(|c| b["currency"] != c.as_str());
        if b["stop"] != true || other_money || !source.iter().any(|s| covers(b, person, s)) || lifted(tx, b) {
            continue;
        }
        let (amount, own) = (b["amount"].as_i64().unwrap_or(0), b["person"].is_string());
        let (spent, held) = used(tx, b)?;
        let gone = spent.saturating_add(held);
        let whole = format!("{} limit of {:.2} {} a {}", if own { "Your" } else { "The shared" }, money(amount), text(b, "currency"), text(b, "period"));
        if gone >= amount {
            return Ok(Some(format!("{whole} is used up")));
        }
        if (exact || own) && gone.saturating_add(cost.amount.unwrap_or(0)) > amount {
            return Ok(Some(format!("{whole} does not leave enough for this")));
        }
    }
    Ok(None)
}

/// A limit as it is shown. What a limit for everybody has used is only for who looks after limits: less your own, it is the others'.
fn view(tx: &Tx, d: &Doc, manages: bool) -> Result<Value> {
    let b = &d.body;
    let (spent, held) = used(tx, b)?;
    let (amount, off) = (b["amount"].as_i64().unwrap_or(0), lifted(tx, b));
    let (from, until) = day::period(text(b, "period"), day::of(tx.now()));
    let mut v = json!({"id": d.id, "person": b["person"], "source": b["source"], "period": b["period"], "amount": money(amount), "currency": b["currency"], "stop": b["stop"], "lifted": off,
        "stopped": b["stop"] == true && !off && spent.saturating_add(held) >= amount, "from": from * 86_400_000, "until": until * 86_400_000});
    if manages || b["person"].is_string() {
        v["spent"] = json!(money(spent));
        v["held"] = json!(money(held));
    }
    if manages && b["note"].is_string() {
        v["note"] = b["note"].clone();
    }
    Ok(v)
}

fn limit(tx: &Tx, i: &Value) -> Result<Doc> {
    tx.get(LIMITS, text(i, "id"))?.ok_or_else(|| Error::not_found("limit"))
}

pub struct Budgets;

impl Plugin for Budgets {
    fn manifest(&self) -> Manifest {
        let name = |n: u64| json!({"type": "string", "minLength": 1, "maxLength": n});
        let maybe = json!({"type": ["string", "null"]});
        let cost = |required: Value| json!({"type": "object", "required": required, "additionalProperties": false, "properties": {"amount": {"type": "number", "minimum": 0, "maximum": MOST_MONEY}, "currency": name(12)}});
        let one = json!({"type": "object", "required": ["id", "person", "source", "period", "amount", "currency", "stop", "stopped", "lifted", "from", "until"], "properties": {"id": {"type": "string"}, "person": maybe, "source": maybe, "period": {"type": "string"}, "amount": {"type": "number"}, "currency": {"type": "string"}, "stop": {"type": "boolean"}, "stopped": {"type": "boolean"}, "lifted": {"type": "boolean"}, "from": {"type": "integer"}, "until": {"type": "integer"}, "spent": {"type": "number"}, "held": {"type": "number"}, "note": {"type": "string"}}});
        let some = json!({"type": "object", "required": ["budgets"], "properties": {"budgets": {"type": "array", "items": one}}});
        let by_id = json!({"type": "object", "required": ["id"], "additionalProperties": false, "properties": {"id": name(100)}});
        let period = json!({"type": "string", "enum": ["day", "month"]});
        let answer = json!({"type": "object", "required": ["allowed"], "properties": {"allowed": {"type": "boolean"}, "reason": {"type": "string"}, "id": {"type": "string"}, "until": {"type": "integer"}}});
        serde_json::from_value(json!({
            "id": "@nuah/budgets", "version": "0.1.0", "name": "Budgets", "namespaces": ["budgets"],
            "description": "Limits on what is spent in a day or a month: a warning on the way, and a stop when it is used up",
            "requires": {"plugins": ["@nuah/usage"], "capabilities": ["emit"]},
            "provides": [{"extension_point": "triggers.event", "optional": true, "data": {"events": [{"id": "budgets.reached", "kind": "budgets.reached", "title": "A spending limit is nearly or fully used", "icon": "gauge", "to": "to", "fields": [
                {"name": "percent", "title": "Percent", "path": "percent"}, {"name": "amount", "title": "Limit", "path": "amount"}, {"name": "currency", "title": "Currency", "path": "currency"}, {"name": "period", "title": "Period", "path": "period"}, {"name": "source", "title": "Source", "path": "source"}]}]}}],
            "permissions": {
                "budgets.manage": {"description": "Set, lift and remove limits, and see what each has used", "default": ["admin"]},
                "budgets.use": {"description": "Ask whether something may be spent, and see the limits you are under", "default": ["admin", "member"]},
                "budgets.reserve": {"description": "Keep money aside for work that starts. For the plugins that spend (`plugin:<id>`): a person who holds it can take what is left for everybody, and learn how much that is", "default": []}},
            "settings_schema": {"type": "object", "additionalProperties": false, "properties": {
                "hold_minutes": {"type": "integer", "minimum": 1, "maximum": 1440, "default": 15, "title": "Minutes money is kept aside for work that never says how it ended", "x-tier": "operator", "x-apply": "live"}}},
            "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/budgets.json")).expect("the schema file is JSON"), "reads": {"usage.days": ["day", "person", "source", "currency", "cost"]}},
            "events": {"budgets.reached": {"description": "A limit reached 80 or 100 percent, once in a period. `to` is who set it, or the person it is for", "data": {"type": "object", "additionalProperties": false, "required": ["id", "to", "percent", "period", "amount", "currency", "source"], "properties": {"id": {"type": "string"}, "to": {"type": "string"}, "percent": {"type": "integer"}, "period": {"type": "string"}, "amount": {"type": "number"}, "currency": {"type": "string"}, "source": maybe}}}},
            "listeners": [{"id": "budgets.watch", "on": ["usage.recorded"], "handler": "budgets.watch"}],
            "hooks": [{"stage": "before", "on": "*", "handler": "budgets.guard", "optional": true, "access": {"veto": true}, "reasons": {"budgets.used_up": "A spending limit is used up"}}],
            "operations": {
                "budgets.list": {"kind": "query", "permission": MANAGE, "description": "Every limit, with what it has used", "output": some},
                "budgets.status": {"kind": "query", "permission": "budgets.use", "description": "The limits you are under. Of one for everybody you see whether it stops you, not what it has used", "output": some},
                "budgets.set": {"kind": "command", "permission": MANAGE, "description": "Set a limit: for a `person` or everybody, for a `source` or all of them. There is one for each of these, period and currency; setting it again changes it. Without `stop` it only warns. Days and months are those of UTC",
                    "input": {"type": "object", "required": ["period", "amount", "currency"], "additionalProperties": false, "properties": {"person": name(200), "source": name(80), "period": period, "amount": {"type": "number", "minimum": 0.01, "maximum": 1e9}, "currency": name(12), "stop": {"type": "boolean"}, "note": {"type": "string", "maxLength": 200}}}, "output": one},
                "budgets.remove": {"kind": "command", "permission": MANAGE, "description": "Remove a limit", "input": by_id, "output": {"type": "object", "required": ["removed"], "properties": {"removed": {"type": "boolean"}}}},
                "budgets.lift": {"kind": "command", "permission": MANAGE, "description": "Let everything through until the period ends", "input": by_id, "output": one},
                "budgets.check": {"kind": "query", "permission": "budgets.use", "description": "Whether something may be spent now. It keeps nothing aside, so calls that ask at once may all be let through. Without an amount only a limit that is used up says no. An amount is weighed against your own limits; against one for everybody only by budgets.reserve",
                    "input": {"type": "object", "required": ["source"], "additionalProperties": false, "properties": {"source": name(80), "cost": cost(json!(["currency"]))}}, "output": answer},
                "budgets.reserve": {"kind": "command", "permission": "budgets.reserve", "description": "Keep the most this can cost aside, or say no. Then do the work, write it down with usage.record, and only then call budgets.settle. When it is not known how the work ended, leave it: it is given back at `until`",
                    "input": {"type": "object", "required": ["source", "cost"], "additionalProperties": false, "properties": {"source": name(80), "cost": cost(json!(["amount", "currency"]))}}, "output": answer},
                "budgets.settle": {"kind": "command", "permission": "budgets.reserve", "description": "Give back what you kept aside: the work is written down, or did not happen", "input": by_id, "output": {"type": "object", "required": ["settled"], "properties": {"settled": {"type": "boolean"}}}}
            }
        }))
        .expect("a valid manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.provide("triggers.event", |_, _| Ok(json!({})));
        b.op("budgets.list", |tx, _| Ok(json!({"budgets": limits(tx)?.iter().map(|d| view(tx, d, true)).collect::<Result<Vec<_>>>()?})));
        b.op("budgets.status", |tx, _| {
            let (me, manages) = (on_behalf(tx.who()).0, tx.holds(MANAGE)?);
            let mine = limits(tx)?.into_iter().filter(|d| d.body["person"].as_str().is_none_or(|p| p == me));
            Ok(json!({"budgets": mine.map(|d| view(tx, &d, manages)).collect::<Result<Vec<_>>>()?}))
        });
        b.op("budgets.set", |tx, i| {
            let (money, amount) = (currency(&i)?, parts(i["amount"].as_f64().unwrap_or(0.0)));
            let mut body = json!({"period": i["period"], "amount": amount, "currency": money, "stop": i["stop"] == true, "by": tx.who().subject});
            for k in ["person", "source"] {
                if i[k].is_string() {
                    body[k] = json!(word(&i, k)?);
                }
            }
            if !text(&i, "note").trim().is_empty() {
                body["note"] = json!(text(&i, "note").trim());
            }
            // worked out from what it limits, so two people who set the same one at once leave one
            let id = key(&[text(&body, "person"), text(&body, "source"), text(&i, "period"), &money]);
            if let Some(old) = tx.get(LIMITS, &id)? {
                for k in ["lifted", "lifted_by", "told"] {
                    // another amount has steps of its own to tell of
                    if !old.body[k].is_null() && (k != "told" || old.body["amount"] == amount) {
                        body[k] = old.body[k].clone();
                    }
                }
            }
            let d = tx.put(LIMITS, &id, body, Expect::Any)?;
            view(tx, &d, true)
        });
        b.op("budgets.remove", |tx, i| Ok(json!({"removed": tx.delete(LIMITS, text(&i, "id"))?})));
        b.op("budgets.lift", |tx, i| {
            let mut d = limit(tx, &i)?;
            d.body["lifted"] = json!(day::period(text(&d.body, "period"), day::of(tx.now())).0);
            d.body["lifted_by"] = json!(tx.who().subject);
            let d = tx.put(LIMITS, &d.id, d.body, Expect::Any)?;
            view(tx, &d, true)
        });
        b.op("budgets.check", |tx, i| {
            let person = on_behalf(tx.who()).0;
            Ok(match refused(tx, &person, &[&word(&i, "source")?], &cost_of(&i)?, false)? {
                Some(why) => json!({"allowed": false, "reason": why}),
                None => json!({"allowed": true}),
            })
        });
        b.op("budgets.reserve", |tx, i| {
            let (person, source, cost) = (on_behalf(tx.who()).0, word(&i, "source")?, cost_of(&i)?);
            for old in tx.query(HOLDS, &Query::new().lte("until", tx.now()).limit(100))?.items {
                tx.delete(HOLDS, &old.id)?;
            }
            if let Some(why) = refused(tx, &person, &[&source], &cost, true)? {
                return Ok(json!({"allowed": false, "reason": why}));
            }
            let until = tx.now() + tx.settings()["hold_minutes"].as_i64().unwrap_or(15) * 60_000;
            let d = tx.create(HOLDS, json!({"person": person, "source": source, "currency": cost.currency, "cost": cost.amount, "until": until, "by": tx.who().subject}))?;
            Ok(json!({"allowed": true, "id": d.id, "until": until}))
        });
        b.op("budgets.settle", |tx, i| {
            let mine = tx.get(HOLDS, text(&i, "id"))?.filter(|d| d.body["by"] == tx.who().subject.as_str());
            Ok(json!({"settled": mine.is_some() && tx.delete(HOLDS, text(&i, "id"))?}))
        });
        b.before("budgets.guard", |tx, op, _| {
            let space = op.split('.').next().unwrap_or(op);
            // a hook on everything also runs on this plugin's own work, and a used-up limit must stay changeable
            if space == "budgets" {
                return Ok(());
            }
            let person = on_behalf(tx.who()).0;
            match refused(tx, &person, &[space, op], &Cost::default(), false)? {
                Some(why) => Err(Error::reason(Category::Denied, "budgets.used_up", &why)),
                None => Ok(()),
            }
        });
        // Safe to repeat: a step that was told is remembered with its period.
        b.listener("budgets.watch", |tx, d| {
            let e = &d.event.data;
            for d in limits(tx)?.into_iter().filter(|d| d.body["currency"] == e["currency"] && covers(&d.body, text(e, "person"), text(e, "source"))) {
                let (from, _) = day::period(text(&d.body, "period"), day::of(tx.now()));
                let (amount, spent) = (d.body["amount"].as_i64().unwrap_or(0) as i128, used(tx, &d.body)?.0 as i128);
                let told = d.body["told"]["percent"].as_i64().filter(|_| d.body["told"]["from"] == from).unwrap_or(0);
                let Some(step) = STEPS.into_iter().find(|s| spent * 100 >= amount * *s as i128).filter(|s| *s > told) else { continue };
                let mut b = d.body.clone();
                b["told"] = json!({"from": from, "percent": step});
                tx.put(LIMITS, &d.id, b.clone(), Expect::Any)?;
                let mut to = vec![text(&b, "by")];
                to.extend(b["person"].as_str().filter(|p| *p != text(&b, "by")));
                for p in to {
                    tx.emit("budgets.reached", Audience::subject(p), json!({"id": d.id, "to": p, "percent": step, "period": b["period"], "amount": money(amount as i64), "currency": b["currency"], "source": b["source"]}))?;
                }
            }
            Ok(())
        });
    }
}
