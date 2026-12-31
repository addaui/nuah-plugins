// SPDX-License-Identifier: Apache-2.0
//! What can be started now, and one worker at a time: a claim is "I am on it", with an end time. The end is looked at when somebody
//! reads or takes, so a worker that died holds a task no longer than its claim.
use crate::waits::{self, all, Waits};
use crate::{add_note, answer, answer_one, audience, completed, end_of, entity, find, last_status, no_worker, project_of, text, util::ids_of, util::stale, workers, GAP, TASKS};
use nuah_kernel::*;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

pub const CLAIMS: &str = "tasks.claims";
const MINUTE: i64 = 60_000;
/// How long a claim holds when nothing is said.
const MINUTES: i64 = 30;

/// How the tasks of one project stand now, read once: what they wait for and who is on them.
pub struct State {
    pub waits: Waits,
    on_it: HashMap<String, Doc>,
}

pub fn state(tx: &Tx, project: &str) -> Result<State> {
    let now = tx.now();
    let open = all(tx, CLAIMS, Query::new().eq("project", project).eq("ended", Value::Null))?;
    let on_it = open.into_iter().filter(|c| runs(c, now)).map(|c| (text(&c.body, "task").to_string(), c)).collect();
    Ok(State { waits: waits::open(tx, project)?, on_it })
}

/// At exactly its end a claim is over.
fn runs(c: &Doc, now: i64) -> bool {
    c.body["ended"].is_null() && c.body["until"].as_i64().unwrap_or(0) > now
}

impl State {
    /// `waiting`, `taken`, `to_check`, or null.
    pub fn now(&self, d: &Doc) -> Value {
        let c = &d.body["to_check"];
        if c.is_object() {
            let mut out = json!({"worker": c["worker"], "try": c["try"]});
            if c["changed"] == true {
                out["changed"] = json!(true);
            }
            return json!({"to_check": out});
        }
        if let Some(c) = self.on_it.get(&d.id) {
            return json!({"taken": {"worker": c.body["worker"], "until": c.body["until"], "try": c.body["try"]}});
        }
        if d.body["completed_at"].is_null() && !self.waits.blocks(d).is_empty() {
            return json!("waiting");
        }
        Value::Null
    }
}

/// The one word for how a task stands, and the worker it is about.
pub fn word(now: &Value) -> Option<(&str, &Value)> {
    match now {
        Value::String(s) => Some((s, &Value::Null)),
        Value::Object(o) => o.iter().next().map(|(k, v)| (k.as_str(), &v["worker"])),
        _ => None,
    }
}

/// What decides whether a task can be started.
struct Field {
    state: State,
    workers: Vec<String>,
    /// Tasks that have an open subtask.
    parents: HashSet<String>,
    /// Those of them that were put away: their subtasks went with them.
    away: HashSet<String>,
    first: String,
}

fn field(tx: &mut Tx, project: &str, p: &Value) -> Result<Field> {
    let workers = workers(tx, project)?;
    let open = all(tx, TASKS, Query::new().eq("project", project).eq("archived", false).eq("completed_at", Value::Null).ne("parent", Value::Null))?;
    let parents: HashSet<String> = open.iter().map(|d| text(&d.body, "parent").to_string()).collect();
    let mut away = HashSet::new();
    for id in &parents {
        if tx.get(TASKS, id)?.is_none_or(|d| d.body["archived"] == true) {
            away.insert(id.clone());
        }
    }
    Ok(Field { state: state(tx, project)?, workers, parents, away, first: text(&p["statuses"][0], "id").to_string() })
}

fn taken() -> Error {
    Error::reason(Category::Conflict, "tasks.taken", "Somebody works on this task now")
}

impl Field {
    /// Refuses, with the reason, a task that cannot be started now (by this worker).
    fn check(&self, d: &Doc, worker: Option<&str>) -> Result<()> {
        let b = &d.body;
        let not = |why: &str| Err(Error::reason(Category::Conflict, "tasks.not_ready", "This task cannot be started now").with_params(json!({"why": why})));
        if !b["completed_at"].is_null() {
            return not("done");
        }
        if b["archived"] == true || self.away.contains(text(b, "parent")) {
            return not("archived");
        }
        if self.state.on_it.contains_key(&d.id) {
            return Err(taken());
        }
        if b["to_check"].is_object() {
            return not("to_check");
        }
        let blocks = self.state.waits.blocks(d);
        if !blocks.is_empty() {
            return Err(waiting(&blocks));
        }
        if self.parents.contains(&d.id) {
            return not("subtasks");
        }
        if b["assignee"].is_string() {
            return not("person");
        }
        if let Some(theirs) = b["worker"].as_str() {
            if !self.workers.iter().any(|w| w == theirs) {
                return not("worker_gone");
            }
            if worker.is_some_and(|w| w != theirs) {
                return not("worker");
            }
        }
        // what somebody set to doing without a claim is theirs
        if text(b, "status") != self.first && b["by_claim"] != true {
            return not("started");
        }
        Ok(())
    }
}

fn waiting(on: &[i64]) -> Error {
    Error::reason(Category::Conflict, "tasks.waiting", "This task waits for others").with_params(json!({"on": on}))
}

fn over() -> Error {
    Error::reason(Category::Conflict, "tasks.claim_over", "This claim is over: somebody else may have the task now")
}

fn needs_check() -> Error {
    Error::reason(Category::Conflict, "tasks.needs_check", "Somebody else has to check this task first")
}

/// The caller is the person, by their own hand: no work under an approval, no key, no plugin in their name.
fn by_hand(tx: &Tx) -> bool {
    tx.who().via.is_none() && tx.who().acting_for.is_none()
}

/// What a change of a task would do to the one who works on it.
#[derive(Default)]
pub struct Wants<'a> {
    /// The column it goes to, when that is another one.
    pub status: Option<&'a str>,
    /// Another worker, or a person.
    pub given: bool,
    /// Archived or deleted.
    pub away: bool,
    pub uncheck: bool,
    /// What it waited for before this very call changed that.
    pub waited: Vec<i64>,
}

/// Whose words a task holds: the person's own hand, or anybody else.
pub fn words_by(tx: &Tx) -> Value {
    json!(if by_hand(tx) { "hand" } else { "other" })
}

/// A new task, saved a moment ago: only the person's own hand makes one that is past its check or its waits.
pub fn guard_new(tx: &Tx, p: &Value, task: &Doc) -> Result<()> {
    let b = &task.body;
    if by_hand(tx) || b["status"] == p["statuses"][0]["id"] {
        return Ok(());
    }
    if b["check"] == true && text(b, "status") == last_status(p) {
        return Err(needs_check());
    }
    let blocks = waits::open(tx, text(b, "project"))?.blocks(task);
    if blocks.is_empty() { Ok(()) } else { Err(waiting(&blocks)) }
}

/// The person's own hand goes past everything, and a claim that still runs ends with it. Anybody else is refused what would take a
/// task from its worker, start what waits, or finish what needs a check. `body` is the task as it will be saved.
pub fn guard(tx: &mut Tx, p: &Value, task: &Doc, wants: &Wants, body: &mut Value) -> Result<()> {
    if wants.status.is_none() && !wants.given && !wants.away && !wants.uncheck {
        return Ok(());
    }
    let claim = match task.body["claim"].as_str() {
        Some(id) => tx.get(CLAIMS, id)?.filter(|c| runs(c, tx.now())),
        None => None,
    };
    if by_hand(tx) {
        if let Some(c) = claim.filter(|_| wants.status.is_some() || wants.given || wants.away) {
            end(tx, p, &c, "taken_back", json!({}))?;
            body["claim"] = Value::Null;
        }
        if wants.status.is_some() {
            body["to_check"] = Value::Null;
        }
        return Ok(());
    }
    if claim.is_some() && (wants.status.is_some() || wants.given || wants.away) {
        return Err(taken());
    }
    if wants.uncheck || (wants.away && task.body["to_check"].is_object()) {
        return Err(needs_check());
    }
    let Some(status) = wants.status else { return Ok(()) };
    if task.body["to_check"].is_object() || (body["check"] == true && status == last_status(p)) {
        return Err(needs_check());
    }
    if status != text(&p["statuses"][0], "id") {
        let mut blocks = waits::open(tx, text(&task.body, "project"))?.blocks(task);
        blocks.extend(&wants.waited);
        blocks.sort_unstable();
        blocks.dedup();
        if !blocks.is_empty() {
            return Err(waiting(&blocks));
        }
    }
    Ok(())
}

/// Puts a task in the last column and saves it, as done now.
fn close(tx: &mut Tx, p: &Value, t: &Doc, mut body: Value) -> Result<Doc> {
    to_column(tx, &mut body, &last_status(p))?;
    body["completed_at"] = json!(tx.now());
    body["by_claim"] = json!(false);
    body["to_check"] = Value::Null;
    let d = save(tx, t, body)?;
    tell_moved(tx, p, &d)?;
    completed(tx, p, d)
}

fn save(tx: &mut Tx, t: &Doc, body: Value) -> Result<Doc> {
    tx.put(TASKS, &t.id, body, Expect::Rev(t.rev)).map_err(|e| stale(e, "tasks.stale_revision", "The task"))
}

/// The claim a caller names, while it still holds, and its task.
fn held(tx: &Tx, project: &str, i: &Value) -> Result<(Doc, Doc)> {
    let c = tx.get(CLAIMS, text(i, "claim"))?.filter(|c| text(&c.body, "project") == project).ok_or_else(|| Error::not_found("claim"))?;
    if !runs(&c, tx.now()) {
        return Err(over());
    }
    let d = tx.get(TASKS, text(&c.body, "task"))?.ok_or_else(over)?;
    Ok((c, d))
}

/// Ends a claim; `more` is what is remembered of it.
fn end(tx: &mut Tx, p: &Value, c: &Doc, how: &str, more: Value) -> Result<()> {
    let mut body = c.body.clone();
    body["ended"] = json!(tx.now());
    body["how"] = json!(how);
    for (k, v) in more.as_object().into_iter().flatten().filter(|(_, v)| !v.is_null()) {
        body[k] = v.clone();
    }
    tx.put(CLAIMS, &c.id, body, Expect::Rev(c.rev)).map_err(|e| stale(e, "tasks.claim_over", "The claim"))?;
    let aud = audience(tx, p);
    tx.emit("tasks.claim_ended", aud, json!({"project": c.body["project"], "task": c.body["task"], "claim": c.id, "how": how}))
}

/// Puts a task at the end of a column, without saving it.
fn to_column(tx: &Tx, body: &mut Value, status: &str) -> Result<()> {
    body["position"] = json!(if body["parent"].is_null() { end_of(tx, text(body, "project"), status)? } else { GAP });
    body["status"] = json!(status);
    Ok(())
}

fn tell_moved(tx: &mut Tx, p: &Value, d: &Doc) -> Result<()> {
    let aud = audience(tx, p);
    let mut positions = serde_json::Map::new();
    positions.insert(d.id.clone(), d.body["position"].clone());
    tx.emit("tasks.moved", aud, json!({"project": d.body["project"], "task": d.id, "status": d.body["status"], "positions": positions, "entity": entity(d)}))
}

pub fn bind(b: &mut Bindings) {
    b.op("tasks.ready", |tx, i| {
        let project = text(&i, "project").to_string();
        let p = project_of(tx, &project, false)?;
        let field = field(tx, &project, &p)?;
        let mut open = all(tx, TASKS, Query::new().eq("project", project.as_str()).eq("archived", false).eq("completed_at", Value::Null))?;
        open.retain(|d| field.check(d, i["worker"].as_str()).is_ok());
        open.sort_by_key(|d| {
            let b = &d.body;
            (std::cmp::Reverse(b["priority"].as_i64().unwrap_or(0)), b["due"].is_null(), text(b, "due").to_string(), b["number"].as_i64())
        });
        open.truncate(i["limit"].as_u64().unwrap_or(100) as usize);
        Ok(json!({"tasks": answer(tx, &project, &i, &open)?}))
    });

    b.op("tasks.claim", |tx, i| {
        let project = text(&i, "project").to_string();
        let p = project_of(tx, &project, true)?;
        let t = find(tx, &project, &i)?;
        let field = field(tx, &project, &p)?;
        let worker = text(&i, "worker");
        if !field.workers.iter().any(|w| w == worker) {
            return Err(no_worker(worker));
        }
        field.check(&t, Some(worker))?;
        // one that ran out is closed when the next begins
        if let Some(old) = t.body["claim"].as_str().map(|id| tx.get(CLAIMS, id)).transpose()?.flatten().filter(|c| c.body["ended"].is_null()) {
            let at = old.body["until"].clone();
            end(tx, &p, &old, "ran_out", json!({"ended": at}))?;
        }
        let (now, n) = (tx.now(), t.body["tries"].as_i64().unwrap_or(0) + 1);
        let until = now + i["minutes"].as_i64().unwrap_or(MINUTES) * MINUTE;
        let c = tx.create(CLAIMS, json!({"project": project, "task": t.id, "worker": worker, "try": n, "from": now, "until": until, "ref": i["ref"], "ended": null}))?;
        let mut body = t.body.clone();
        body["claim"] = json!(c.id);
        body["tries"] = json!(n);
        let columns = ids_of(&json!(p["statuses"].as_array().into_iter().flatten().map(|s| s["id"].clone()).collect::<Vec<_>>()));
        let moves = columns.len() > 2 && text(&t.body, "status") == columns[0];
        if moves {
            to_column(tx, &mut body, &columns[1])?;
            body["by_claim"] = json!(true);
        }
        // somebody was quicker by a moment
        let d = tx.put(TASKS, &t.id, body, Expect::Rev(t.rev)).map_err(|e| if stale(e.clone(), "stale", "").reason.as_deref() == Some("stale") { taken() } else { e })?;
        let aud = audience(tx, &p);
        tx.emit("tasks.claimed", aud, json!({"project": project, "task": d.id, "claim": c.id}))?;
        if moves {
            tell_moved(tx, &p, &d)?;
        }
        Ok(json!({"claim": c.id, "try": n, "until": until, "task": answer_one(tx, &json!({}), &d)?}))
    });

    b.op("tasks.claim.renew", |tx, i| {
        let project = text(&i, "project").to_string();
        project_of(tx, &project, true)?;
        let (c, _) = held(tx, &project, &i)?;
        let until = tx.now() + i["minutes"].as_i64().unwrap_or(MINUTES) * MINUTE;
        let mut body = c.body.clone();
        body["until"] = json!(until);
        tx.put(CLAIMS, &c.id, body, Expect::Rev(c.rev)).map_err(|e| stale(e, "tasks.claim_over", "The claim"))?;
        Ok(json!({"until": until}))
    });

    b.op("tasks.claim.release", |tx, i| {
        let project = text(&i, "project").to_string();
        let p = project_of(tx, &project, true)?;
        let (c, t) = held(tx, &project, &i)?;
        end(tx, &p, &c, "given_back", json!({"said": i["why"]}))?;
        let mut body = t.body.clone();
        body["claim"] = Value::Null;
        let back = body["by_claim"] == true;
        if back {
            to_column(tx, &mut body, text(&p["statuses"][0], "id"))?;
            body["by_claim"] = json!(false);
        }
        let d = save(tx, &t, body)?;
        if back {
            tell_moved(tx, &p, &d)?;
        }
        Ok(json!({"task": answer_one(tx, &json!({}), &d)?}))
    });

    b.op("tasks.claim.finish", |tx, i| {
        let project = text(&i, "project").to_string();
        let p = project_of(tx, &project, true)?;
        let (c, t) = held(tx, &project, &i)?;
        end(tx, &p, &c, "finished", json!({"said": i["said"], "links": i["links"]}))?;
        add_note(tx, &p, &t, text(&i, "said"))?;
        let mut body = t.body.clone();
        body["claim"] = Value::Null;
        let d = if t.body["check"] == true {
            body["to_check"] = json!({"try": c.body["try"], "worker": c.body["worker"]});
            let d = save(tx, &t, body)?;
            let aud = audience(tx, &p);
            tx.emit("tasks.to_check", aud, json!({"project": project, "task": d.id, "try": c.body["try"]}))?;
            d
        } else {
            close(tx, &p, &t, body)?
        };
        Ok(json!({"task": answer_one(tx, &json!({}), &d)?}))
    });

    b.op("tasks.check", |tx, i| {
        let project = text(&i, "project").to_string();
        let p = project_of(tx, &project, true)?;
        let t = find(tx, &project, &i)?;
        let waits = &t.body["to_check"];
        if !waits.is_object() || waits["try"] != i["try"] {
            return Err(Error::reason(Category::Conflict, "tasks.no_check", "This try does not wait for a check"));
        }
        // a key could name any worker, also one it never was: it would check its own work
        if tx.who().via.as_deref().is_some_and(|v| v.starts_with("key:")) {
            return Err(Error::denied("A key does not check a task"));
        }
        match i["worker"].as_str() {
            Some(w) if waits["worker"] == w => return Err(Error::reason(Category::Denied, "tasks.own_work", "Somebody else has to check this work")),
            Some(w) if !workers(tx, &project)?.iter().any(|x| x == w) => return Err(no_worker(w)),
            None if !by_hand(tx) => return Err(Error::denied("Only the person checks without naming a worker")),
            _ => {}
        }
        let (ok, said) = (i["ok"] == true, text(&i, "said").trim());
        if ok && waits["changed"] == true {
            return Err(Error::reason(Category::Conflict, "tasks.stale_revision", "The task changed since it was finished: send it back, or move it yourself"));
        }
        if !ok && said.is_empty() {
            return Err(Error::invalid("said", "say what is missing"));
        }
        if !said.is_empty() {
            add_note(tx, &p, &t, said)?;
        }
        let mut body = t.body.clone();
        body["to_check"] = Value::Null;
        let d = if ok {
            close(tx, &p, &t, body)?
        } else {
            let d = save(tx, &t, body)?;
            let aud = audience(tx, &p);
            tx.emit("tasks.updated", aud, json!({"project": project, "task": crate::view(&d), "changes": {"to_check": true}, "entity": entity(&d)}))?;
            d
        };
        Ok(json!({"task": answer_one(tx, &json!({}), &d)?}))
    });

    b.op("tasks.claims", |tx, i| {
        let project = text(&i, "project").to_string();
        project_of(tx, &project, false)?;
        let t = find(tx, &project, &i)?;
        let now = tx.now();
        let page = tx.query(CLAIMS, &Query::new().eq("task", t.id.as_str()).desc("try").limit(50))?;
        let claims: Vec<Value> = page.items.iter().map(|c| {
            let b = &c.body;
            let late = b["ended"].is_null() && !runs(c, now);
            json!({"id": c.id, "try": b["try"], "worker": b["worker"], "from": b["from"], "until": b["until"], "ref": b["ref"], "said": b["said"], "links": b["links"].as_array().cloned().unwrap_or_default(),
                "ended": if late { b["until"].clone() } else { b["ended"].clone() }, "how": if late { json!("ran_out") } else { b["how"].clone() }})
        }).collect();
        Ok(json!({"claims": claims}))
    });
}
