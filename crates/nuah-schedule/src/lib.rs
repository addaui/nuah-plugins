// SPDX-License-Identifier: Apache-2.0
//! Schedules: a person says what is to be done and when, by the clock of their own city. What can be done is the list of `@nuah/actions`;
//! this plugin only knows the time. Saving one is the person's yes to exactly that one, with what its work goes on to do later, for half a
//! year; then they are asked again. When it is due it runs as the person with the rights they have then, once, even when the instance slept through several times.
#![recursion_limit = "256"]

pub mod zone;

use nuah_kernel::*;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use zone::{date_of, month_length, weekday, Zone};

pub const JOBS: &str = "schedule.jobs";
/// The times alone, for the clock: no words of anyone's.
pub const QUEUE: &str = "schedule.queue";
pub const MAX_JOBS: usize = 50;
/// How many may work at the same time; the rest wait for the next look.
const MAX_ACTIVE: usize = 16;
const MIN_MINUTES: i64 = 5;
const MAX_MINUTES: i64 = 7 * 1440;
const DAY_MS: i64 = 86_400_000;

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

/// `09:00` as minutes.
fn minute_of(at: &str) -> Option<i64> {
    let (h, m) = at.split_once(':')?;
    let (h, m) = (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?);
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}

/// The next time after `now` (milliseconds).
pub fn next_after(when: &Value, zone: &Zone, now: i64) -> Option<i64> {
    if when["kind"] == "minutes" {
        return Some(now + when["minutes"].as_i64()? * 60_000);
    }
    let (at, secs) = (minute_of(text(when, "at"))?, now.div_euclid(1000));
    let today = (secs + zone.ahead(secs)).div_euclid(86_400);
    // a week, and a month of any length, come round within 62 days
    (today..today + 63).find_map(|day| {
        let fits = match text(when, "kind") {
            "day" => true,
            "week" => when["days"].as_array().is_some_and(|d| d.contains(&json!(weekday(day)))),
            "month" => {
                let (y, m, d) = date_of(day);
                d == when["day"].as_i64().unwrap_or(1).min(month_length(y, m))
            }
            _ => false,
        };
        Some(zone.moment(day, at) * 1000).filter(|t| fits && *t > now)
    })
}

/// The time asked for, with nothing else in it.
fn timing(w: &Value) -> Result<Value> {
    let bad = |f: &str, m: &str| Error::invalid(f, m).with_reason("schedule.bad_time");
    let at = || minute_of(text(w, "at")).map(|m| format!("{:02}:{:02}", m / 60, m % 60)).ok_or_else(|| bad("at", "is a time such as 09:00"));
    Ok(match text(w, "kind") {
        "minutes" => {
            let m = w["minutes"].as_i64().filter(|m| (MIN_MINUTES..=MAX_MINUTES).contains(m)).ok_or_else(|| bad("minutes", "is from 5 minutes to 7 days"))?;
            json!({"kind": "minutes", "minutes": m})
        }
        "day" => json!({"kind": "day", "at": at()?}),
        "week" => {
            let days: BTreeSet<i64> = w["days"].as_array().into_iter().flatten().filter_map(|d| d.as_i64()).filter(|d| (1..=7).contains(d)).collect();
            if days.is_empty() {
                return Err(bad("days", "needs at least one day of the week"));
            }
            json!({"kind": "week", "at": at()?, "days": days})
        }
        "month" => {
            let d = w["day"].as_i64().filter(|d| (1..=31).contains(d)).ok_or_else(|| bad("day", "is a day of the month"))?;
            json!({"kind": "month", "at": at()?, "day": d})
        }
        _ => return Err(bad("kind", "is minutes, day, week or month")),
    })
}

/// What a person approves by saving: that this is done at its time, and what the work of its action goes on to do after it.
fn approve(tx: &mut Tx, what: String, later: &Value, until: Millis) -> Result<String> {
    let (mut purpose, mut operations) = (what, vec!["schedule.fire".to_string()]);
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
    held.into_iter().flat_map(|d| d.operations.clone()).filter(|op| op != "schedule.fire").collect()
}

fn view(tx: &Tx, d: &Doc, approved: &[Delegation]) -> Result<Value> {
    let b = &d.body;
    let queued = tx.get(QUEUE, &d.id)?;
    let live = queued.is_some() && b["until"].as_i64().unwrap_or(0) > tx.now();
    let state = if b["enabled"] == false { "off" } else if live { "on" } else { "ended" };
    Ok(json!({"id": d.id, "name": b["name"], "action": b["action"], "input": b["input"], "when": b["when"], "zone": b["zone"], "state": state,
        "next": if state == "on" { b["next"].clone() } else { Value::Null }, "last": b["last"], "until": b["until"],
        "later": queued.map(|q| later(approved, &q.body["delegation"])).unwrap_or_default()}))
}

/// Take back the yes given for a job, and its place in the queue.
fn withdraw(tx: &mut Tx, id: &str) -> Result<()> {
    if let Some(q) = tx.get(QUEUE, id)? {
        tx.revoke_delegation(text(&q.body, "delegation"))?;
        tx.delete(QUEUE, id)?;
    }
    Ok(())
}

/// Whether the yes behind a call is gone, so asking again with it is of no use.
fn over(e: &Error) -> bool {
    e.key.starts_with("kernel.delegation_") || e.category == Category::Unauthenticated
}

/// Start what is due, each on a thread of its own, so a slow one holds up no other.
fn tick(core: &Core, busy: &Arc<Mutex<BTreeSet<String>>>) {
    let Ok(due) = core.call_as_self("schedule.due", json!({})) else { return };
    for q in due["due"].as_array().into_iter().flatten() {
        let id = text(q, "id").to_string();
        {
            let mut b = busy.lock().unwrap();
            // one still working is not started again; its next time is looked at when it is done
            if b.len() >= MAX_ACTIVE || !b.insert(id.clone()) {
                continue;
            }
        }
        let (core, mine, q, key) = (core.clone(), busy.clone(), q.clone(), id.clone());
        let started = std::thread::Builder::new().name("nuah-schedule-job".into()).spawn(move || {
            if let Err(e) = core.call_delegated(text(&q, "delegation"), "schedule.fire", json!({"id": key, "due": q["due"]})) {
                if over(&e) {
                    let _ = core.call_as_self("schedule.drop", json!({"id": key, "delegation": q["delegation"]}));
                }
            }
            mine.lock().unwrap().remove(&key);
        });
        if started.is_err() {
            busy.lock().unwrap().remove(&id);
        }
    }
}

struct Clockwork {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
    busy: Arc<Mutex<BTreeSet<String>>>,
}
impl Service for Clockwork {
    fn stop(mut self: Box<Self>) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        // work still going is given a moment to end; the Core has already waited for the calls it counted
        let started = std::time::Instant::now();
        while !self.busy.lock().unwrap().is_empty() && started.elapsed() < std::time::Duration::from_secs(2) {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

pub struct Schedule;

impl Plugin for Schedule {
    fn manifest(&self) -> Manifest {
        let job = json!({"type": "object", "required": ["id", "name", "action", "input", "when", "zone", "state", "next", "last", "until", "later"], "properties": {"later": {"type": "array", "items": {"type": "string"}}, "id": {"type": "string"}, "name": {"type": "string"}, "action": {"type": "string"}, "input": {"type": "object"}, "when": {"type": "object", "required": ["kind"], "properties": {"kind": {"type": "string", "enum": ["minutes", "day", "week", "month"]}, "minutes": {"type": "integer"}, "at": {"type": "string"}, "days": {"type": "array", "items": {"type": "integer"}}, "day": {"type": "integer"}}}, "zone": {"type": "string"}, "state": {"type": "string", "enum": ["on", "off", "ended"]}, "next": {"type": ["integer", "null"]}, "last": {"type": ["integer", "null"]}, "until": {"type": "integer"}}});
        let ran = json!({"type": "object", "required": ["status"], "properties": {"status": {"type": "string"}, "why": {"type": "string"}}});
        let by_id = json!({"type": "object", "required": ["id"], "properties": {"id": {"type": "string"}}, "additionalProperties": false});
        serde_json::from_value(json!({
            "id": "@nuah/schedule", "version": "0.1.0", "name": "Schedule", "namespaces": ["schedule"],
            "description": "Does something for you at a time you set, by the clock of your city",
            "requires": {"plugins": ["@nuah/actions"], "capabilities": ["serve", "delegate", "call:@nuah/actions:actions.check", "call:@nuah/actions:actions.run"]},
            "permissions": {
                "schedule.use": {"description": "Have things done for you at a time you set", "default": ["admin", "member"]},
                "schedule.clock": {"description": "See which schedules are due, without their words (the clock of the instance)", "default": ["plugin:@nuah/schedule"]}},
            "settings_schema": {"type": "object", "additionalProperties": false, "properties": {
                "look_seconds": {"type": "integer", "minimum": 1, "maximum": 300, "default": 10, "title": "Seconds between looks at the clock", "x-tier": "operator", "x-apply": "service"},
                "yes_days": {"type": "integer", "minimum": 1, "maximum": 730, "default": 180, "title": "Days until a person is asked again", "x-tier": "owner", "x-apply": "live"}}},
            "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/schedule.json")).expect("the schema file is JSON")},
            "operations": {
                "schedule.list": {"kind": "query", "permission": "schedule.use", "description": "Your schedules. `state` is on, off, or ended: it needs your yes again. `later` is what you approved its work to go on with", "output": {"type": "object", "required": ["jobs"], "properties": {"jobs": {"type": "array", "items": job}}}},
                "schedule.save": {"kind": "command", "output": job, "permission": "schedule.use", "description": "Add a schedule, or change the one with this id. Saving is your yes to it and to what its work goes on with `later`, for as long as `until` says",
                    "input": {"type": "object", "required": ["name", "action", "when", "zone"], "additionalProperties": false, "properties": {
                        "id": {"type": "string"}, "name": {"type": "string", "minLength": 1, "maxLength": 100}, "action": {"type": "string"}, "input": {"type": "object"},
                        "when": {"type": "object", "required": ["kind"], "additionalProperties": false, "description": "minutes: every `minutes`, from 5 to 10080 (7 days); day: `at`; week: `at` on `days` (1 is Monday); month: `at` on `day`, or the last day of a shorter month", "properties": {
                            "kind": {"type": "string", "enum": ["minutes", "day", "week", "month"]}, "minutes": {"type": "integer"}, "at": {"type": "string"}, "days": {"type": "array", "items": {"type": "integer"}, "maxItems": 7}, "day": {"type": "integer"}}},
                        "zone": {"type": "string", "description": "The city whose clock counts, such as Asia/Riyadh"}, "enabled": {"type": "boolean"}}},
                    "reasons": {"schedule.bad_time": "That is not a time that can come round", "schedule.no_zone": "This computer does not know the time in that place", "schedule.too_many": "You have as many schedules as one person may have"}},
                "schedule.delete": {"kind": "command", "output": {"type": "object"}, "permission": "schedule.use", "description": "Remove a schedule and take back your yes", "input": by_id},
                "schedule.run": {"kind": "outbound", "output": ran, "permission": "schedule.use", "description": "Do it now, once; its times stay as they are", "input": by_id},
                "schedule.take": {"kind": "command", "output": {"type": "object"}, "permission": "schedule.use", "description": "Set the next time of a due schedule and answer what to do now (used by schedule.fire)",
                    "input": {"type": "object", "required": ["id", "due"], "properties": {"id": {"type": "string"}, "due": {"type": "integer"}}, "additionalProperties": false}},
                "schedule.fire": {"kind": "outbound", "output": ran, "permission": "schedule.use", "description": "Do what a due schedule says (the clock calls it, with your yes)",
                    "input": {"type": "object", "required": ["id", "due"], "properties": {"id": {"type": "string"}, "due": {"type": "integer"}}, "additionalProperties": false}},
                "schedule.due": {"kind": "query", "output": {"type": "object"}, "permission": "schedule.clock", "description": "Which schedules are due"},
                "schedule.drop": {"kind": "command", "output": {"type": "object"}, "permission": "schedule.clock", "description": "Stop looking at a schedule whose yes has ended",
                    "input": {"type": "object", "required": ["id", "delegation"], "properties": {"id": {"type": "string"}, "delegation": {"type": "string"}}, "additionalProperties": false}}
            }
        }))
        .expect("a valid manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("schedule.list", |tx, _| {
            let docs = tx.query(JOBS, &Query::new().asc("created").limit(500))?.items;
            let approved = tx.delegations()?;
            Ok(json!({"jobs": docs.iter().map(|d| view(tx, d, &approved)).collect::<Result<Vec<_>>>()?}))
        });
        b.op("schedule.save", |tx, i| {
            let old = match i.get("id").and_then(|x| x.as_str()) {
                Some(id) => Some(tx.get(JOBS, id)?.ok_or_else(|| Error::not_found("schedule"))?),
                None => None,
            };
            if old.is_none() && tx.query(JOBS, &Query::new().limit(MAX_JOBS))?.items.len() >= MAX_JOBS {
                return Err(Error::invalid("name", "is one too many").with_reason("schedule.too_many"));
            }
            let name = text(&i, "name").trim().to_string();
            if name.is_empty() {
                return Err(Error::invalid("name", "is empty"));
            }
            let when = timing(&i["when"])?;
            let zone = Zone::named(text(&i, "zone")).ok_or_else(|| Error::invalid("zone", "is not in the time zone list of this computer").with_reason("schedule.no_zone"))?;
            let input = i.get("input").cloned().unwrap_or(json!({}));
            let action = tx.call("actions.check", json!({"action": i["action"], "input": input}))?;
            let now = tx.now();
            let next = next_after(&when, &zone, now).ok_or_else(|| Error::invalid("when", "never comes").with_reason("schedule.bad_time"))?;
            let enabled = i["enabled"] != false;
            let until = now + tx.settings()["yes_days"].as_i64().unwrap_or(180) * DAY_MS;
            let mut body = json!({"name": name, "action": i["action"], "input": input, "when": when, "zone": i["zone"], "enabled": enabled, "next": next, "until": until,
                "created": old.as_ref().and_then(|o| o.body["created"].as_i64()).unwrap_or(now)});
            if let Some(last) = old.as_ref().map(|o| &o.body["last"]).filter(|l| l.is_i64()) {
                body["last"] = last.clone();
            }
            let d = match &old {
                Some(o) => tx.put(JOBS, &o.id, body, Expect::Any)?,
                None => tx.create(JOBS, body)?,
            };
            // a changed schedule is another one: the old yes ends, whatever it was for
            withdraw(tx, &d.id)?;
            if enabled {
                let yes = approve(tx, format!("Schedule: {name}"), &action["later"], until)?;
                tx.put(QUEUE, &d.id, json!({"next": next, "delegation": yes}), Expect::Any)?;
            }
            view(tx, &d, &tx.delegations()?)
        });
        b.op("schedule.delete", |tx, i| {
            let id = text(&i, "id");
            // read first: a schedule of someone else is not there
            tx.get(JOBS, id)?.ok_or_else(|| Error::not_found("schedule"))?;
            withdraw(tx, id)?;
            tx.delete(JOBS, id)?;
            Ok(json!({"deleted": true}))
        });
        b.op("schedule.due", |tx, _| {
            let now = tx.now();
            let q = tx.query(QUEUE, &Query::new().lte("next", now).asc("next").limit(200))?;
            Ok(json!({"due": q.items.iter().map(|d| json!({"id": d.id, "due": d.body["next"], "delegation": d.body["delegation"]})).collect::<Vec<_>>()}))
        });
        b.op("schedule.drop", |tx, i| {
            let id = text(&i, "id");
            // saved again in between: that is a new yes
            if tx.get(QUEUE, id)?.is_some_and(|q| q.body["delegation"] == i["delegation"]) {
                tx.delete(QUEUE, id)?;
            }
            Ok(json!({}))
        });
        b.op("schedule.take", |tx, i| {
            let id = text(&i, "id");
            let (Some(mut d), Some(mut q)) = (tx.get(JOBS, id)?, tx.get(QUEUE, id)?) else { return Ok(json!({})) };
            let now = tx.now();
            if q.body["next"] != i["due"] || i["due"].as_i64().unwrap_or(i64::MAX) > now {
                return Ok(json!({}));
            }
            // the next time is set before the work starts, so work that is cut off is not started again and again
            let next = Zone::named(text(&d.body, "zone")).and_then(|z| next_after(&d.body["when"], &z, now)).unwrap_or(now + DAY_MS);
            q.body["next"] = json!(next);
            tx.put(QUEUE, id, q.body, Expect::Any)?;
            d.body["next"] = json!(next);
            d.body["last"] = json!(now);
            tx.put(JOBS, id, d.body.clone(), Expect::Any)?;
            Ok(json!({"job": {"action": d.body["action"], "input": d.body["input"], "name": d.body["name"]}}))
        });
        b.outbound("schedule.fire", |cx, i| {
            let taken = cx.call("schedule.take", i.clone())?;
            if taken["job"].is_null() {
                return Ok(json!({"status": "not due"}));
            }
            let j = &taken["job"];
            cx.call("actions.run", json!({"action": j["action"], "input": j["input"], "key": format!("schedule:{}:{}", text(&i, "id"), i["due"]), "from": "schedule", "from_id": i["id"], "from_name": j["name"]}))
        });
        b.outbound("schedule.run", |cx, i| {
            let all = cx.call("schedule.list", json!({}))?;
            let j = all["jobs"].as_array().into_iter().flatten().find(|j| j["id"] == i["id"]).ok_or_else(|| Error::not_found("schedule"))?;
            cx.call("actions.run", json!({"action": j["action"], "input": j["input"], "from": "schedule", "from_id": j["id"], "from_name": j["name"]}))
        });
    }

    fn serve(&self, ctx: ServiceContext) -> Result<Option<Box<dyn Service>>> {
        let wait = std::time::Duration::from_secs(ctx.settings["look_seconds"].as_u64().unwrap_or(10).max(1));
        let (stop, busy) = (Arc::new(AtomicBool::new(false)), Arc::<Mutex<BTreeSet<String>>>::default());
        let (flag, held, core) = (stop.clone(), busy.clone(), ctx.core);
        let handle = std::thread::Builder::new()
            .name("nuah-schedule".into())
            .spawn(move || {
                while !flag.load(Ordering::SeqCst) {
                    tick(&core, &held);
                    let looked = std::time::Instant::now();
                    while !flag.load(Ordering::SeqCst) && looked.elapsed() < wait {
                        std::thread::sleep(std::time::Duration::from_millis(50));
                    }
                }
            })
            .map_err(|e| Error::internal(format!("cannot start the clock of schedules: {e}")))?;
        Ok(Some(Box::new(Clockwork { stop, handle: Some(handle), busy })))
    }
}
