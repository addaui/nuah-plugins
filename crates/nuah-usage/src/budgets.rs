// SPDX-License-Identifier: Apache-2.0
//! Budgets: a limit on what is spent in a day or a month, for one person or everybody, for one source or all of them, and in a source for
//! one kind of use or one item.
//!
//! Three ways to ask, from weak to strong:
//! - `budgets.check` answers whether a limit is used up now. Two calls that ask at once may both be let through.
//! - The guard asks the same before any Operation the operator puts under it, so no caller can forget to. It cannot keep money aside
//!   either: the Core prepares an outbound Operation in a read.
//! - `budgets.reserve` keeps the money aside in the same transaction that counts it, so two calls never take the same last piece, and
//!   `budgets.settle` writes the use down in the same transaction that gives the money back, so it is never counted twice or not at all.
//!
//! What was kept aside and never settled was most likely spent: the work begins right after. So it goes on counting in its own day and
//! month, as an estimate, until it is settled after all or an administrator says that nothing was spent.
//!
//! A limit that cannot be counted is an error, never a yes. So is work nobody knows the price of, and work after a use that could not be
//! written down.

use crate::{admit, all, currency, day, item_of, key, money, on_behalf, part, parts, text, word, DAYS, MOST_MONEY, PARTS};
use nuah_kernel::telemetry::Level;
use nuah_kernel::*;
use serde_json::{json, Value};

const LIMITS: &str = "budgets.limits";
const HOLDS: &str = "budgets.holds";
const PRICES: &str = "budgets.prices";
const MANAGE: &str = "budgets.manage";
/// Where people are told, in percent.
const STEPS: [i64; 2] = [100, 80];
const DAY: i64 = 86_400_000;
/// The end of what waits for somebody: no time ends it. The last millisecond of the year 9999.
const NEVER: i64 = 253_402_300_799_999;

fn limits(tx: &Tx) -> Result<Vec<Doc>> {
    let mut out = all(tx, LIMITS, &Query::new())?;
    // a limit of the person says more than one for everybody
    out.sort_by_key(|d| (d.body["person"].is_null(), d.id.clone()));
    Ok(out)
}

/// Whether a limit is about this person and source; it may still be for a part of it only.
fn covers(b: &Value, person: &str, source: &str) -> bool {
    b["person"].as_str().is_none_or(|p| p == person) && b["source"].as_str().is_none_or(|s| s == source)
}
fn narrow(b: &Value) -> bool {
    b["what"].is_string() || b["item"].is_object()
}
/// Whether a limit on a part is about this kind of use of this item (as [`part`] names it). One that names no kind may be of any.
fn about(b: &Value, what: &str, item: &str) -> bool {
    b["what"].as_str().is_none_or(|w| w == what || what.is_empty()) && (!b["item"].is_object() || part(&b["item"]) == item)
}

/// The work may still be going on. What could not be written down is over, and waits only for somebody to write it.
fn going_on(tx: &Tx, h: &Value) -> bool {
    h["unwritten"].is_null() && h["until"].as_i64().is_some_and(|t| t > tx.now())
}
/// Whether what was kept aside counts in a period that began on day `from`.
fn counts(tx: &Tx, h: &Value, from: i64) -> bool {
    going_on(tx, h) || h["at"].as_i64().is_none_or(|at| day::of(at) >= from)
}

struct Counted {
    spent: i64,
    held: i64,
    /// The part of `held` nobody ever said the end of.
    estimated: i64,
}
/// What was spent in this period, and what is kept aside.
fn used(tx: &Tx, b: &Value) -> Result<Counted> {
    let mine = |mut q: Query| {
        for k in ["person", "source", "currency", "what"] {
            if let Some(v) = b[k].as_str() {
                q = q.eq(k, v);
            }
        }
        q
    };
    let cost = |d: &Doc| d.body["cost"].as_i64().unwrap_or(0);
    let (from, _) = day::period(text(b, "period"), day::of(tx.now()));
    let (item, mut spent, mut held) = (part(&b["item"]), mine(Query::new().gte("day", from)), mine(Query::new()));
    if narrow(b) {
        // without an item: the row that is the sum of all items
        spent = spent.eq("item", item.as_str());
    }
    if !item.is_empty() {
        held = held.eq("part", item.as_str());
    }
    let spent = all(tx, if narrow(b) { PARTS } else { DAYS }, &spent)?.iter().fold(0i64, |n, d| n.saturating_add(cost(d)));
    let (mut kept, mut estimated) = (0i64, 0i64);
    for d in all(tx, HOLDS, &held)?.iter().filter(|d| counts(tx, &d.body, from)) {
        kept = kept.saturating_add(cost(d));
        if !going_on(tx, &d.body) {
            estimated = estimated.saturating_add(cost(d));
        }
    }
    Ok(Counted { spent, held: kept, estimated })
}

fn lifted(tx: &Tx, b: &Value) -> bool {
    b["lifted"].as_i64() == Some(day::period(text(b, "period"), day::of(tx.now())).0) && b["lifted_until"].as_i64().is_none_or(|t| tx.now() < t)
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

/// Who wants to spend, and on what.
struct Ask<'a> {
    person: &'a str,
    /// The names it goes by: its source, and for the guard also the Operation.
    source: &'a [&'a str],
    part: Part<'a>,
    cost: Cost,
}
enum Part<'a> {
    /// Kept aside for exactly this. Only then are amounts weighed against what is left for everybody: without that, asking with one
    /// amount after another would tell a person what the others spent.
    Of { what: &'a str, item: &'a str },
    /// Only a look: the kind of use is named, and what it will be spent on may not be known yet. No amount is weighed.
    Named { what: &'a str, item: &'a str },
    /// The one who asks did not say. A limit on a part that is used up may be the one that counts, so it stops.
    Unsaid,
    /// The guard sees an Operation and no part of it: it leaves limits on parts to who reserves.
    Unseen,
}

fn no(why: &str, reason: String) -> Option<Value> {
    Some(json!({"allowed": false, "why": why, "reason": reason}))
}

/// The answer that this may not be spent, if it may not.
fn refused(tx: &Tx, ask: &Ask) -> Result<Option<Value>> {
    if ask.cost.amount == Some(0) {
        return Ok(None);
    }
    let exact = matches!(ask.part, Part::Of { .. });
    let mut unwritten = None;
    for d in limits(tx)? {
        let b = &d.body;
        let other_money = |c: Option<&str>| c.is_some_and(|c| b["currency"] != c);
        let on_part = match ask.part {
            Part::Of { what, item } | Part::Named { what, item } => about(b, what, item),
            Part::Unsaid => true,
            Part::Unseen => !narrow(b),
        };
        if b["stop"] != true || !on_part || other_money(ask.cost.currency.as_deref()) || !ask.source.iter().any(|s| covers(b, ask.person, s)) || lifted(tx, b) {
            continue;
        }
        if unwritten.is_none() {
            unwritten = Some(all(tx, HOLDS, &Query::new().eq("unwritten", true))?);
        }
        let missing = |h: &Doc| h.body["cost"] != 0 && covers(b, text(&h.body, "person"), text(&h.body, "source")) && about(b, text(&h.body, "what"), text(&h.body, "part")) && !other_money(h.body["currency"].as_str());
        if unwritten.iter().flatten().any(missing) {
            return Ok(no("unwritten", "Something that was spent could not be written down, so a limit cannot be counted. An administrator looks at it under the limits".into()));
        }
        let (amount, own) = (b["amount"].as_i64().unwrap_or(0), b["person"].is_string());
        let Counted { spent, held, .. } = used(tx, b)?;
        let gone = spent.saturating_add(held);
        let whole = format!("{} limit of {:.2} {} a {}{}", if own { "Your" } else { "The shared" }, money(amount), text(b, "currency"), text(b, "period"), if narrow(b) { " for this" } else { "" });
        if gone >= amount {
            return Ok(no("used_up", format!("{whole} is used up")));
        }
        if exact && ask.cost.amount.is_none() {
            return Ok(no("no_price", format!("{whole} cannot count this, because nobody knows what it costs. An administrator gives it a price, or says that it is free")));
        }
        let weighed = exact || (own && !narrow(b));
        if weighed && gone.saturating_add(ask.cost.amount.unwrap_or(0)) > amount {
            return Ok(no("not_enough", format!("{whole} does not leave enough for this")));
        }
    }
    Ok(None)
}

/// The price an administrator gave, the closest one first.
fn price(tx: &Tx, source: &str, detail: &str, what: &str, item: &str) -> Result<Cost> {
    let close = [(detail, item), (detail, "")].into_iter().filter(|_| !detail.is_empty());
    for (w, i) in close.chain([(what, item), ("", item), (what, ""), ("", "")]) {
        if let Some(d) = tx.get(PRICES, &key(&[source, w, i]))? {
            return Ok(Cost { amount: d.body["amount"].as_i64(), currency: d.body["currency"].as_str().map(String::from) });
        }
    }
    Ok(Cost::default())
}

/// Write the use of a reservation down in Usage, as the one who reserved it. What it says itself wins; a cost it does not know is the one
/// kept aside, because leaving it out would let a limit never fill.
fn write_down(tx: &mut Tx, h: &Value, u: &Value) -> Result<Value> {
    let mut r = u.clone();
    (r["source"], r["what"]) = (h["source"].clone(), h["what"].clone());
    for k in ["item", "detail"] {
        if !h[k].is_null() {
            r[k] = h[k].clone();
        }
    }
    if !r["cost"].is_object() && h["cost"].is_i64() {
        r["cost"] = json!({"amount": money(h["cost"].as_i64().unwrap_or(0)), "currency": h["currency"]});
        r["estimated"] = json!(true);
    }
    if !going_on(tx, h) {
        // it belongs to the day it was spent on, not to the one somebody came back to say so
        r["at"] = h["at"].clone();
    }
    Ok(tx.import("usage", "usage.record", r)?["id"].clone())
}

/// Take `what` and `item` over from the input, as they are kept.
fn narrowed(i: &Value, body: &mut Value) -> Result<()> {
    if i["what"].is_string() {
        body["what"] = json!(word(i, "what")?);
    }
    if i["item"].is_object() {
        body["item"] = item_of(i)?;
    }
    Ok(())
}

fn price_view(d: &Doc) -> Value {
    let b = &d.body;
    let mut v = json!({"id": d.id, "source": b["source"], "cost": {"amount": money(b["amount"].as_i64().unwrap_or(0)), "currency": b["currency"]}, "free": b["amount"] == 0});
    for k in ["what", "item"] {
        if !b[k].is_null() {
            v[k] = b[k].clone();
        }
    }
    v
}

/// A limit as it is shown. What a limit for everybody has used is only for who looks after limits: less your own, it is the others'. Nor
/// is the item it is for named to others: it may be one they cannot see.
fn view(tx: &Tx, d: &Doc, manages: bool) -> Result<Value> {
    let b = &d.body;
    let Counted { spent, held, estimated } = used(tx, b)?;
    let (amount, off) = (b["amount"].as_i64().unwrap_or(0), lifted(tx, b));
    let (from, until) = day::period(text(b, "period"), day::of(tx.now()));
    let mut v = json!({"id": d.id, "person": b["person"], "source": b["source"], "period": b["period"], "amount": money(amount), "currency": b["currency"], "stop": b["stop"], "lifted": off,
        "stopped": b["stop"] == true && !off && spent.saturating_add(held) >= amount, "from": from * DAY, "until": until * DAY});
    if off {
        v["lifted_until"] = json!(b["lifted_until"].as_i64().unwrap_or(until * DAY));
    }
    if manages || b["person"].is_string() {
        v["spent"] = json!(money(spent));
        v["held"] = json!(money(held));
        v["estimated"] = json!(money(estimated));
    }
    if b["what"].is_string() {
        v["what"] = b["what"].clone();
    }
    if b["item"].is_object() {
        v["item"] = if manages || b["person"].is_string() { b["item"].clone() } else { json!({"type": b["item"]["type"]}) };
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
        let one = json!({"type": "object", "required": ["id", "person", "source", "period", "amount", "currency", "stop", "stopped", "lifted", "from", "until"], "properties": {"id": {"type": "string"}, "person": maybe, "source": maybe, "period": {"type": "string"}, "amount": {"type": "number"}, "currency": {"type": "string"}, "stop": {"type": "boolean"}, "stopped": {"type": "boolean"}, "lifted": {"type": "boolean"}, "lifted_until": {"type": "integer", "description": "While it is lifted: when it holds again"}, "from": {"type": "integer"}, "until": {"type": "integer"}, "spent": {"type": "number"}, "held": {"type": "number", "description": "Kept aside and not written down"}, "estimated": {"type": "number", "description": "The part of `held` from work nobody said the end of. It was most likely spent"}, "what": {"type": "string"}, "item": {"type": "object", "required": ["type"], "properties": {"type": {"type": "string"}, "id": {"type": "string"}}}, "note": {"type": "string"}}});
        let some = json!({"type": "object", "required": ["budgets"], "properties": {"budgets": {"type": "array", "items": one}}});
        let by_id = json!({"type": "object", "required": ["id"], "additionalProperties": false, "properties": {"id": name(100)}});
        let period = json!({"type": "string", "enum": ["day", "month"]});
        let item = json!({"type": "object", "required": ["type", "id"], "additionalProperties": false, "properties": {"type": name(80), "id": name(200)}});
        let a_price = json!({"type": "object", "required": ["id", "source", "cost", "free"], "properties": {"id": {"type": "string"}, "source": {"type": "string"}, "what": {"type": "string"}, "item": item, "cost": cost(json!(["amount", "currency"])), "free": {"type": "boolean"}}});
        let answer = json!({"type": "object", "required": ["allowed"], "properties": {"allowed": {"type": "boolean"}, "why": {"type": "string", "description": "used_up, not_enough, no_price or unwritten"}, "reason": {"type": "string"}, "id": {"type": "string"}, "until": {"type": "integer"}}});
        serde_json::from_value(json!({
            "id": "@nuah/budgets", "version": "0.1.0", "name": "Budgets", "namespaces": ["budgets"],
            "description": "Limits on what is spent in a day or a month: a warning on the way, and a stop when it is used up",
            "requires": {"plugins": ["@nuah/usage"], "capabilities": ["emit"]},
            "imports": {"usage": {"plugin": "@nuah/usage", "version": ">=0.1.0, <2.0.0", "operations": ["usage.record"], "optional": true}},
            "provides": [{"extension_point": "triggers.event", "optional": true, "data": {"events": [{"id": "budgets.reached", "kind": "budgets.reached", "title": "A spending limit is nearly or fully used", "icon": "gauge", "to": "to", "fields": [
                {"name": "percent", "title": "Percent", "path": "percent"}, {"name": "amount", "title": "Limit", "path": "amount"}, {"name": "currency", "title": "Currency", "path": "currency"}, {"name": "period", "title": "Period", "path": "period"}, {"name": "source", "title": "Source", "path": "source"}, {"name": "what", "title": "Kind of use", "path": "what"}, {"name": "person", "title": "Person", "path": "person"}]}]}}],
            "permissions": {
                "budgets.manage": {"description": "Set, lift and remove limits, and see what each has used", "default": ["admin"]},
                "budgets.use": {"description": "Ask whether something may be spent, and see the limits you are under", "default": ["admin", "member"]},
                "budgets.reserve": {"description": "Keep money aside for work that starts. A plugin that spends needs only its grant to call budgets.reserve and budgets.settle. A person who holds this can take what is left for everybody, and learn how much that is", "default": []}},
            "settings_schema": {"type": "object", "additionalProperties": false, "properties": {
                "hold_minutes": {"type": "integer", "minimum": 1, "maximum": 1440, "default": 15, "title": "Minutes work may take. What it kept aside and never settled then counts as spent in its own day and month", "x-tier": "operator", "x-apply": "live"}}},
            "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/budgets.json")).expect("the schema file is JSON"), "reads": {"usage.days": ["day", "person", "source", "currency", "cost"], "usage.parts": ["day", "person", "source", "currency", "what", "item", "cost"]}},
            "events": {"budgets.reached": {"description": "A limit reached 80 or 100 percent, once in a period. `to` is who set it, or the person it is for. `person`, `source`, `what` and `item` are what the limit is for; null means all of them", "data": {"type": "object", "additionalProperties": false, "required": ["id", "to", "percent", "period", "amount", "currency", "source", "person", "what", "item"], "properties": {"id": {"type": "string"}, "to": {"type": "string"}, "percent": {"type": "integer"}, "period": {"type": "string"}, "amount": {"type": "number"}, "currency": {"type": "string"}, "source": maybe, "person": maybe, "what": maybe, "item": {"type": ["object", "null"], "required": ["type", "id"], "additionalProperties": false, "properties": {"type": {"type": "string"}, "id": {"type": "string"}}}}}}},
            "listeners": [{"id": "budgets.watch", "on": ["usage.recorded"], "handler": "budgets.watch"}],
            "hooks": [{"stage": "before", "on": "*", "handler": "budgets.guard", "optional": true, "access": {"veto": true}, "reasons": {"budgets.used_up": "A spending limit is used up"}}],
            "operations": {
                "budgets.list": {"kind": "query", "permission": MANAGE, "description": "Every limit, with what it has used", "output": some},
                "budgets.status": {"kind": "query", "permission": "budgets.use", "description": "The limits you are under. Of one for everybody you see whether it stops you, not what it has used", "output": some},
                "budgets.set": {"kind": "command", "permission": MANAGE, "description": "Set a limit: for a `person` or everybody, for a `source` or all of them, and in a source for one kind of use (`what`) or one `item`, such as one connection. An item without a source counts whatever is spent on it. One on a part counts exactly only what a plugin reserves; a plugin that only asks is stopped as soon as a part of its source is used up, and the guard does not see parts. There is one for each of these, period and currency; setting it again changes it. Without `stop` it only warns. Days and months are those of UTC",
                    "input": {"type": "object", "required": ["period", "amount", "currency"], "additionalProperties": false, "properties": {"person": name(200), "source": name(80), "what": name(120), "item": item, "period": period, "amount": {"type": "number", "minimum": 0.01, "maximum": 1e9}, "currency": name(12), "stop": {"type": "boolean"}, "note": {"type": "string", "maxLength": 200}}}, "output": one},
                "budgets.remove": {"kind": "command", "permission": MANAGE, "description": "Remove a limit", "input": by_id, "output": {"type": "object", "required": ["removed"], "properties": {"removed": {"type": "boolean"}}}},
                "budgets.lift": {"kind": "command", "permission": MANAGE, "description": "Let everything through until the period ends, or until the earlier time `until`, such as the end of today", "input": {"type": "object", "required": ["id"], "additionalProperties": false, "properties": {"id": name(100), "until": {"type": "integer", "minimum": 0}}}, "output": one},
                "budgets.check": {"kind": "query", "permission": "budgets.use", "description": "Whether something may be spent now. It keeps nothing aside, so calls that ask at once may all be let through. Without an amount only a limit that is used up says no. An amount is weighed against your own limits; against one for everybody only by budgets.reserve. With `what` or `item` a limit on another kind or item does not say no, and one on an item you did not name is not looked at",
                    "input": {"type": "object", "required": ["source"], "additionalProperties": false, "properties": {"source": name(80), "what": name(120), "item": item, "cost": cost(json!(["currency"]))}}, "output": answer},
                "budgets.reserve": {"kind": "command", "signed_in": true, "description": "Keep the most this can cost aside, or say no. For a plugin that spends, calling as itself. Say the kind of use (`what`) and the `item`, or limits on those cannot count it. Leave `cost` out when it is not known: then the price an administrator gave counts, and without one a limit that stops says no. Never send zero for unknown: zero is free. Then do the work and call budgets.settle. When nobody settles, it counts as spent, in the day and month it was kept aside in",
                    "input": {"type": "object", "required": ["source"], "additionalProperties": false, "properties": {"source": name(80), "what": name(120), "detail": {"type": "string", "minLength": 1, "maxLength": 300, "description": "A closer name within `what`, such as the model. A price given for it as `what` counts first; limits do not"}, "item": item, "count": {"type": "integer", "minimum": 1, "maximum": 1000, "default": 1, "description": "How many of `what`: the price an administrator gave is for one. A `cost` is for all of them"}, "cost": cost(json!(["amount", "currency"]))}}, "output": answer},
                "budgets.settle": {"kind": "command", "signed_in": true, "description": "End what you kept aside. With `use` the work was done, and it is written down in Usage in the same step: without a `cost` there, what was kept aside counts, as an estimate. Without `use` nothing was spent, or it is written down already. When it cannot be written down, `written` is false, and limits that stop let nothing more through until it is",
                    "input": {"type": "object", "required": ["id"], "additionalProperties": false, "properties": {"id": name(100), "use": {"type": "object", "required": ["units"], "additionalProperties": false, "properties": {"units": {"type": "object", "maxProperties": 20, "additionalProperties": {"type": "number", "minimum": 0}}, "cost": cost(json!(["amount", "currency"])), "ok": {"type": "boolean"}, "shared": {"type": "boolean"}}}}},
                    "output": {"type": "object", "required": ["settled"], "properties": {"settled": {"type": "boolean"}, "written": {"type": "boolean"}, "entry": {"type": "string", "description": "The entry in Usage, to correct when the service tells the cost later"}}}},
                "budgets.claim": {"kind": "command", "signed_in": true, "description": "For a plugin that makes paid calls for others, calling as itself: whether this reservation of the caller stands for one call, and use it up for that. It must be open, of the person this is for, and not claimed before. `item` is what the call is paid with: a reservation for another item does not stand for it, and one that names none does not where a limit that stops is on that item. Whoever made the reservation still settles it",
                    "input": {"type": "object", "required": ["id"], "additionalProperties": false, "properties": {"id": name(100), "item": item}}, "output": {"type": "object", "required": ["claimed"], "properties": {"claimed": {"type": "boolean"}, "why": {"type": "string", "description": "not_open, claimed or other_item. One of another person is not_open"}}}},
                "budgets.unwritten": {"kind": "query", "permission": MANAGE, "description": "Money that is gone, or most likely is, and is not in Usage. One that `stops` could not be written down, and lets no paid work through that its limits cover. The others were never said the end of, as after a crash, and only count",
                    "output": {"type": "object", "required": ["unwritten"], "properties": {"unwritten": {"type": "array", "items": {"type": "object", "required": ["id", "at", "source", "by", "why", "stops"], "properties": {"id": {"type": "string"}, "at": {"type": "integer"}, "source": {"type": "string"}, "by": {"type": "string"}, "why": {"type": "string"}, "stops": {"type": "boolean"}, "cost": cost(json!(["amount", "currency"]))}}}}}},
                "budgets.release": {"kind": "command", "permission": MANAGE, "description": "Let go of one of budgets.unwritten. With `nothing_spent` its money is given back: only when you know that. Without it, one that stops paid work stops it no longer, and what it cost, as far as it is known, still counts in its day and month",
                    "input": {"type": "object", "required": ["id"], "additionalProperties": false, "properties": {"id": name(100), "nothing_spent": {"type": "boolean"}}}, "output": {"type": "object", "required": ["released"], "properties": {"released": {"type": "boolean"}}}},
                "budgets.price.set": {"kind": "command", "permission": MANAGE, "description": "Say the most one use costs, where the plugin that spends does not know it: for a `source`, and in it for one kind of use or one item. The closest one counts. Zero needs `free`, so nobody says free where he means unknown",
                    "input": {"type": "object", "required": ["source", "cost"], "additionalProperties": false, "properties": {"source": name(80), "what": name(120), "item": item, "cost": cost(json!(["amount", "currency"])), "free": {"type": "boolean"}}}, "output": a_price},
                "budgets.price.list": {"kind": "query", "permission": MANAGE, "description": "The prices that were given", "output": {"type": "object", "required": ["prices"], "properties": {"prices": {"type": "array", "items": a_price}}}},
                "budgets.price.remove": {"kind": "command", "permission": MANAGE, "description": "Take a price away: what it was for is of unknown cost again", "input": by_id, "output": {"type": "object", "required": ["removed"], "properties": {"removed": {"type": "boolean"}}}}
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
            narrowed(&i, &mut body)?;
            if body["what"].is_string() && !body["source"].is_string() {
                return Err(Error::invalid("source", "is needed for a limit on one kind of use: another source may mean something else by it"));
            }
            if !text(&i, "note").trim().is_empty() {
                body["note"] = json!(text(&i, "note").trim());
            }
            // worked out from what it limits, so two people who set the same one at once leave one
            let item = part(&body["item"]);
            let mut of = vec![text(&body, "person"), text(&body, "source"), text(&i, "period"), &money];
            if narrow(&body) {
                of.extend([text(&body, "what"), &item]);
            }
            let id = key(&of);
            if let Some(old) = tx.get(LIMITS, &id)? {
                for k in ["lifted", "lifted_until", "lifted_by", "told"] {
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
            let (from, end) = day::period(text(&d.body, "period"), day::of(tx.now()));
            d.body.as_object_mut().expect("a limit is an object").remove("lifted_until");
            if let Some(t) = i["until"].as_i64() {
                if t <= tx.now() || t > end * DAY {
                    return Err(Error::invalid("until", "is a time to come, and not after the end of the period"));
                }
                d.body["lifted_until"] = json!(t);
            }
            d.body["lifted"] = json!(from);
            d.body["lifted_by"] = json!(tx.who().subject);
            let d = tx.put(LIMITS, &d.id, d.body, Expect::Any)?;
            view(tx, &d, true)
        });
        b.op("budgets.check", |tx, i| {
            let (person, source) = (on_behalf(tx.who()).0, word(&i, "source")?);
            let mut named = json!({});
            narrowed(&i, &mut named)?;
            let (what, item) = (text(&named, "what"), part(&named["item"]));
            let on = if narrow(&named) { Part::Named { what, item: &item } } else { Part::Unsaid };
            let ask = Ask { person: &person, source: &[&source], part: on, cost: cost_of(&i)? };
            Ok(match refused(tx, &ask)? {
                Some(no) => json!({"allowed": false, "reason": no["reason"]}),
                None => json!({"allowed": true}),
            })
        });
        b.op("budgets.reserve", |tx, i| {
            admit(tx, "budgets.reserve")?;
            // better to stop now than to find out after the money is spent
            if !matches!(tx.partner("usage"), Partner::Ready(_)) {
                return Err(Error::reason(Category::Unsupported, "budgets.cannot_write", "The budgets plugin may not write to the usage log, so nothing can be counted. An administrator grants it usage.record"));
            }
            let (person, source, me) = (on_behalf(tx.who()).0, word(&i, "source")?, tx.who().subject.clone());
            // a day longer than its month, so that who comes late can still say what it cost
            let month = day::period("month", day::of(tx.now())).0 * DAY;
            for old in tx.query(HOLDS, &Query::new().lt("until", month - DAY).limit(100))?.items {
                tx.delete(HOLDS, &old.id)?;
            }
            // Whoever could not write something down tries again first. Only for the same person: an entry is always of who asks.
            for h in all(tx, HOLDS, &Query::new().eq("unwritten", true).eq("by", me.as_str()).eq("person", person.as_str()))? {
                if write_down(tx, &h.body, &h.body["use"]).is_ok() {
                    tx.delete(HOLDS, &h.id)?;
                }
            }
            let mut body = json!({"person": person, "source": source, "by": me});
            narrowed(&i, &mut body)?;
            if i["detail"].is_string() {
                body["detail"] = json!(word(&i, "detail")?);
            }
            let (what, item) = (text(&body, "what").to_string(), part(&body["item"]));
            let mut cost = cost_of(&i)?;
            if cost.amount.is_none() {
                cost = price(tx, &source, text(&body, "detail"), &what, &item)?;
                cost.amount = cost.amount.map(|n| n.saturating_mul(i["count"].as_i64().unwrap_or(1).max(1)));
            }
            if let (Some(n), Some(c)) = (cost.amount, &cost.currency) {
                (body["cost"], body["currency"]) = (json!(n), json!(c));
            }
            if let Some(no) = refused(tx, &Ask { person: &person, source: &[&source], part: Part::Of { what: &what, item: &item }, cost })? {
                return Ok(no);
            }
            if !item.is_empty() {
                body["part"] = json!(item);
            }
            let until = tx.now() + tx.settings()["hold_minutes"].as_i64().unwrap_or(15) * 60_000;
            (body["at"], body["until"]) = (json!(tx.now()), json!(until));
            let d = tx.create(HOLDS, body)?;
            Ok(json!({"allowed": true, "id": d.id, "until": until}))
        });
        b.op("budgets.settle", |tx, i| {
            admit(tx, "budgets.reserve")?;
            let mine = tx.get(HOLDS, text(&i, "id"))?.filter(|d| d.body["by"] == tx.who().subject.as_str() && d.body["unwritten"] != true);
            let Some(mut h) = mine else { return Ok(json!({"settled": false})) };
            if !i["use"].is_object() {
                return Ok(json!({"settled": tx.delete(HOLDS, &h.id)?}));
            }
            if h.body["person"] != on_behalf(tx.who()).0.as_str() {
                return Err(Error::invalid("id", "was kept aside for another person, and an entry is always of the one who asks"));
            }
            if h.body["what"].is_null() {
                return Err(Error::invalid("use", "needs a reservation that said what it is for"));
            }
            let e = match write_down(tx, &h.body, &i["use"]) {
                Ok(entry) => {
                    tx.delete(HOLDS, &h.id)?;
                    return Ok(json!({"settled": true, "written": true, "entry": entry}));
                }
                Err(e) => e,
            };
            // The money is gone, so the use is kept here and counts. It waits for no time to end.
            tx.log(Level::Error, "budgets.use_not_written", json!({"id": h.id, "by": h.body["by"], "reason": e.reason, "category": e.category}));
            if i["use"]["cost"].is_object() {
                let c = cost_of(&i["use"])?;
                (h.body["cost"], h.body["currency"]) = (json!(c.amount), json!(c.currency));
            }
            if going_on(tx, &h.body) {
                h.body["at"] = json!(tx.now());
            }
            (h.body["use"], h.body["unwritten"], h.body["until"]) = (i["use"].clone(), json!(true), json!(NEVER));
            h.body["why"] = json!(e.reason.as_deref().unwrap_or(&e.key));
            tx.put(HOLDS, &h.id, h.body, Expect::Any)?;
            Ok(json!({"settled": false, "written": false}))
        });
        b.op("budgets.claim", |tx, i| {
            admit(tx, "budgets.reserve")?;
            let (person, no) = (on_behalf(tx.who()).0, |why: &str| Ok(json!({"claimed": false, "why": why})));
            let Some(mut h) = tx.get(HOLDS, text(&i, "id"))?.filter(|h| h.body["person"] == person.as_str() && going_on(tx, &h.body)) else { return no("not_open") };
            if h.body["claimed_by"].is_string() {
                return no("claimed");
            }
            if i["item"].is_object() {
                let (asked, kept) = (part(&item_of(&i)?), text(&h.body, "part").to_string());
                // a limit on the item did not count this money
                let missed = kept.is_empty() && limits(tx)?.iter().any(|l| l.body["stop"] == true && part(&l.body["item"]) == asked && l.body["person"].as_str().is_none_or(|p| p == person) && !lifted(tx, &l.body));
                if missed || (!kept.is_empty() && kept != asked) {
                    return no("other_item");
                }
            }
            h.body["claimed_by"] = json!(tx.who().subject);
            // two at the same moment: one of them finds it changed
            tx.put(HOLDS, &h.id, h.body, Expect::Rev(h.rev))?;
            Ok(json!({"claimed": true}))
        });
        b.op("budgets.unwritten", |tx, _| {
            let month = day::period("month", day::of(tx.now())).0;
            let mut open = all(tx, HOLDS, &Query::new())?;
            open.retain(|d| d.body["unwritten"] == true || (!going_on(tx, &d.body) && counts(tx, &d.body, month)));
            open.sort_by_key(|d| d.body["at"].as_i64());
            // not whose it was, nor what for: it may be private
            Ok(json!({"unwritten": open.iter().map(|d| {
                let b = &d.body;
                let mut v = json!({"id": d.id, "at": b["at"], "source": b["source"], "by": b["by"], "why": b["why"].as_str().unwrap_or("never_settled"), "stops": b["unwritten"] == true});
                if let Some(n) = b["cost"].as_i64() {
                    v["cost"] = json!({"amount": money(n), "currency": b["currency"]});
                }
                v
            }).collect::<Vec<_>>()}))
        });
        b.op("budgets.release", |tx, i| {
            let Some(mut h) = tx.get(HOLDS, text(&i, "id"))?.filter(|d| !going_on(tx, &d.body)) else { return Err(Error::not_found("use")) };
            if i["nothing_spent"] == true {
                tx.log(Level::Info, "budgets.given_back", json!({"id": h.id, "by": tx.who().subject}));
                return Ok(json!({"released": tx.delete(HOLDS, &h.id)?}));
            }
            if h.body["unwritten"] != true {
                return Err(Error::invalid("nothing_spent", "is needed: this stops nothing, so there is only its money to give back"));
            }
            (h.body["unwritten"], h.body["until"]) = (json!(false), json!(tx.now()));
            tx.put(HOLDS, &h.id, h.body, Expect::Any)?;
            Ok(json!({"released": true}))
        });
        b.op("budgets.price.set", |tx, i| {
            let cost = cost_of(&i)?;
            if (cost.amount == Some(0)) != (i["free"] == true) {
                return Err(Error::invalid("free", "goes with a cost of zero, and only with that"));
            }
            let mut body = json!({"source": word(&i, "source")?, "amount": cost.amount, "currency": cost.currency, "by": tx.who().subject});
            narrowed(&i, &mut body)?;
            let id = key(&[text(&body, "source"), text(&body, "what"), &part(&body["item"])]);
            let d = tx.put(PRICES, &id, body, Expect::Any)?;
            Ok(price_view(&d))
        });
        b.op("budgets.price.list", |tx, _| Ok(json!({"prices": all(tx, PRICES, &Query::new())?.iter().map(price_view).collect::<Vec<_>>()})));
        b.op("budgets.price.remove", |tx, i| Ok(json!({"removed": tx.delete(PRICES, text(&i, "id"))?})));
        b.before("budgets.guard", |tx, op, _| {
            let space = op.split('.').next().unwrap_or(op);
            // a hook on everything also runs on this plugin's own work, and a used-up limit must stay changeable
            if space == "budgets" {
                return Ok(());
            }
            let person = on_behalf(tx.who()).0;
            match refused(tx, &Ask { person: &person, source: &[space, op], part: Part::Unseen, cost: Cost::default() })? {
                Some(no) => Err(Error::reason(Category::Denied, "budgets.used_up", text(&no, "reason"))),
                None => Ok(()),
            }
        });
        // Safe to repeat: a step that was told is remembered with its period.
        b.listener("budgets.watch", |tx, d| {
            let e = &d.event.data;
            for d in limits(tx)?.into_iter().filter(|d| d.body["currency"] == e["currency"] && covers(&d.body, text(e, "person"), text(e, "source"))) {
                let (from, _) = day::period(text(&d.body, "period"), day::of(tx.now()));
                let (amount, spent) = (d.body["amount"].as_i64().unwrap_or(0) as i128, used(tx, &d.body)?.spent as i128);
                let told = d.body["told"]["percent"].as_i64().filter(|_| d.body["told"]["from"] == from).unwrap_or(0);
                let Some(step) = STEPS.into_iter().find(|s| spent * 100 >= amount * *s as i128).filter(|s| *s > told) else { continue };
                let mut b = d.body.clone();
                b["told"] = json!({"from": from, "percent": step});
                tx.put(LIMITS, &d.id, b.clone(), Expect::Any)?;
                let mut to = vec![text(&b, "by")];
                to.extend(b["person"].as_str().filter(|p| *p != text(&b, "by")));
                for p in to {
                    tx.emit("budgets.reached", Audience::subject(p), json!({"id": d.id, "to": p, "percent": step, "period": b["period"], "amount": money(amount as i64), "currency": b["currency"], "source": b["source"], "person": b["person"], "what": b["what"], "item": b["item"]}))?;
                }
            }
            Ok(())
        });
    }
}
