// SPDX-License-Identifier: Apache-2.0
#![recursion_limit = "256"]
//! `@nuah/tasks`: tasks as a data unit that works headless (harness ADR 0212, moved from Madar's `@madar/tasks`). Columns,
//! order, subtasks, labels, custom attributes, repeats and the Today view; how they are shown (a board, a tree, a list) is
//! the Face's choice. Tasks belong to a project, which this plugin does not keep: the product answers the Extension point
//! `tasks.project` (one provider) with a project's columns, attributes, members and audience, and refuses a project the
//! caller may not see or change. An agent writes little: a plain `text` for a description, a task found by its number,
//! `compact` lists, and updates appended as notes rather than edits.

mod claims;
mod schemas;
mod util;
mod waits;

pub use nuah_richtext::{self as richtext, from_text, text_of};
use util::*;
use nuah_kernel::*;
use serde_json::{json, Value};

pub const TASKS: &str = "tasks.tasks";
pub const COUNTERS: &str = "tasks.counters";
pub const LABELS: &str = "tasks.labels";
pub const NOTES: &str = "tasks.notes";
const POINT: &str = "tasks.project";

/// What the index of entities knows of a task ([ADR 0092]): found by its title and description, with its project and
/// whether it is done; an archived task is not found.
///
/// [ADR 0092]: https://docs.addaui.com/nuah/adr/0092-one-index-of-entities-plugins-announce-them-in-their-events-the-data-port-searches-text-and-permissions-follow-the-events-audience/
pub fn entity(d: &Doc) -> Value {
    if d.body["archived"] == json!(true) {
        return json!({"kind": "tasks.task", "id": d.id, "removed": true});
    }
    json!({"kind": "tasks.task", "id": d.id, "title": d.body["title"], "text": richtext::text_of(d.body.get("description").unwrap_or(&Value::Null)),
        "context": {"project": d.body["project"], "done": !d.body["completed_at"].is_null()}})
}
const GAP: f64 = 1024.0;

pub fn view(d: &Doc) -> Value {
    let b = &d.body;
    json!({
        "id": d.id, "rev": d.rev, "project": b["project"], "number": b.get("number").cloned().unwrap_or(Value::Null), "title": b["title"],
        "status": b["status"], "priority": b["priority"], "band": band(b["priority"].as_i64().unwrap_or(0)),
        "due": b["due"], "assignee": b["assignee"], "labels": b["labels"], "parent": b["parent"],
        "position": b["position"], "archived": b["archived"], "created_by": b["created_by"],
        "created_at": b["created_at"], "completed_at": b["completed_at"],
        "repeat": b.get("repeat").cloned().unwrap_or(Value::Null), "description": b.get("description").cloned().unwrap_or(Value::Null), "custom": b.get("custom").cloned().unwrap_or_else(|| json!({})),
        "worker": b["worker"], "done_when": b["done_when"], "check": b["check"] == true,
        "words_by": if b["words_by"] == "hand" { "hand" } else { "other" },
    })
}

/// The project as its product sees it, refused when the caller may not read it (or change it, for `write`), or for `write` when its tasks are off.
fn project_of(tx: &mut Tx, id: &str, write: bool) -> Result<Value> {
    let p = project_any(tx, id, write)?;
    if write && p["off"] == true {
        return Err(Error::reason(Category::Conflict, "tasks.off", "Tasks are switched off in this project"));
    }
    Ok(p)
}

/// The same, also while its tasks are off.
fn project_any(tx: &mut Tx, id: &str, write: bool) -> Result<Value> {
    let p = tx.extension_call(POINT, json!({"action": "get", "project": id, "write": write}))?;
    if p.is_null() {
        return Err(Error::not_found("project"));
    }
    Ok(p)
}

/// Who hears about a project's tasks: the audience its product gave, or the caller alone.
fn audience(tx: &Tx, p: &Value) -> Audience {
    serde_json::from_value(p["audience"].clone()).unwrap_or_else(|_| Audience::subject(&tx.who().subject))
}

/// A description from either rich text or plain `text`; `None` when the input names neither.
fn description_in(i: &Value) -> Result<Option<Value>> {
    if let Some(t) = i.get("text") {
        if i.get("description").is_some() {
            return Err(Error::invalid("text", "give a description or text, not both"));
        }
        return Ok(Some(t.as_str().filter(|t| !t.trim().is_empty()).map(from_text).unwrap_or(Value::Null)));
    }
    Ok(i.get("description").cloned())
}

/// A task as an agent reads it: a few short fields, nothing empty.
fn compact(d: &Doc) -> Value {
    let b = &d.body;
    let mut out = json!({"id": d.id, "n": b["number"], "title": b["title"], "status": b["status"]});
    if b["priority"].as_i64().unwrap_or(0) > 0 {
        out["priority"] = b["priority"].clone();
    }
    for k in ["due", "assignee", "parent", "worker", "done_when"] {
        if !b[k].is_null() {
            out[k] = b[k].clone();
        }
    }
    if b["check"] == true {
        out["check"] = json!(true);
    }
    if b["labels"].as_array().is_some_and(|l| !l.is_empty()) {
        out["labels"] = b["labels"].clone();
    }
    out
}

fn shown(i: &Value, d: &Doc) -> Value {
    if i["compact"] == true { compact(d) } else { view(d) }
}

/// Tasks of one project as an operation answers them: with what they wait for and who is on them now.
fn answer(tx: &Tx, project: &str, i: &Value, docs: &[Doc]) -> Result<Vec<Value>> {
    let state = claims::state(tx, project)?;
    Ok(docs.iter().map(|d| {
        let (mut out, blocks, now) = (shown(i, d), state.waits.blocks(d), state.now(d));
        if i["compact"] != true {
            out["waits_for"] = state.waits.list(d);
            out["open_waits"] = json!(blocks);
            out["now"] = now;
            return out;
        }
        if !blocks.is_empty() {
            out["waits_for"] = json!(blocks);
        }
        if let Some((word, by)) = claims::word(&now) {
            out["now"] = json!(word);
            if by.is_string() {
                out["by"] = by.clone();
            }
        } else if d.body["by_claim"] == true && d.body["completed_at"].is_null() {
            // it stands where a claim put it, and nobody is on it any more
            out["now"] = json!("ran_out");
        }
        out
    }).collect())
}

fn answer_one(tx: &Tx, i: &Value, d: &Doc) -> Result<Value> {
    Ok(answer(tx, text(&d.body, "project"), i, std::slice::from_ref(d))?.remove(0))
}

/// A task by its id, or by its number in the project.
fn find(tx: &Tx, project: &str, i: &Value) -> Result<Doc> {
    if let Some(n) = i["number"].as_i64() {
        let found = tx.query(TASKS, &Query::new().eq("project", project).eq("number", n).limit(1))?.items;
        return found.into_iter().next().ok_or_else(|| Error::not_found("task"));
    }
    must_get(tx, project, text(i, "id"))
}

fn last_status(project: &Value) -> String {
    project["statuses"].as_array().and_then(|a| a.last()).map(|s| text(s, "id").to_string()).unwrap_or_default()
}

fn has_status(project: &Value, id: &str) -> bool {
    project["statuses"].as_array().is_some_and(|a| a.iter().any(|s| text(s, "id") == id))
}

fn must_get(tx: &Tx, project: &str, id: &str) -> Result<Doc> {
    let d = tx.get(TASKS, id)?.ok_or_else(|| Error::not_found("task"))?;
    if text(&d.body, "project") != project {
        return Err(Error::not_found("task"));
    }
    Ok(d)
}

fn check_assignee(tx: &mut Tx, project: &str, v: &Value) -> Result<()> {
    let Some(who) = v.as_str() else { return Ok(()) };
    let members = tx.extension_call(POINT, json!({"action": "members", "project": project}))?;
    if members["members"].as_array().is_some_and(|m| m.iter().any(|x| text(x, "subject") == who)) {
        Ok(())
    } else {
        Err(Error::reason(Category::Invalid, "tasks.assignee_not_member", "Only members of the project can be assigned").with_params(json!({"subject": who})))
    }
}

/// The ids of those who can do a task of this project without an account; a product that names none has none.
fn workers(tx: &mut Tx, project: &str) -> Result<Vec<String>> {
    let named = tx.extension_call(POINT, json!({"action": "members", "project": project}))?;
    Ok(named["workers"].as_array().into_iter().flatten().map(|w| text(w, "id").to_string()).collect())
}

fn check_worker(tx: &mut Tx, project: &str, v: &Value) -> Result<()> {
    match v.as_str() {
        Some(id) if !workers(tx, project)?.iter().any(|w| w == id) => Err(no_worker(id)),
        _ => Ok(()),
    }
}

fn no_worker(id: &str) -> Error {
    Error::reason(Category::Invalid, "tasks.no_worker", "That worker is not available in this project").with_params(json!({"worker": id}))
}

/// A task has a worker or a person, not both.
fn one_of_two(i: &Value) -> Result<()> {
    if i["worker"].is_string() && i["assignee"].is_string() {
        return Err(Error::invalid("worker", "give a worker or an assignee, not both"));
    }
    Ok(())
}

fn check_labels(tx: &Tx, project: &str, v: &Value) -> Result<()> {
    for id in ids_of(v) {
        let ok = tx.get(LABELS, &id)?.is_some_and(|l| text(&l.body, "project") == project);
        if !ok {
            return Err(Error::reason(Category::Invalid, "tasks.unknown_label", "That label is not in this project").with_params(json!({"label": id})));
        }
    }
    Ok(())
}

/// Values for a project's custom attributes (ADR 0024). `null` removes a value.
fn check_custom(project: &Value, custom: &Value) -> Result<()> {
    let schema = project["attributes"].as_array().cloned().unwrap_or_default();
    for (k, v) in custom.as_object().cloned().unwrap_or_default() {
        let field = format!("custom.{k}");
        let Some(a) = schema.iter().find(|a| text(a, "key") == k) else {
            return Err(Error::reason(Category::Invalid, "tasks.unknown_attribute", "That attribute is not defined in this project").with_params(json!({"key": k})));
        };
        if v.is_null() {
            continue;
        }
        let ok = match text(a, "type") {
            "text" => v.as_str().is_some_and(|s| s.len() <= 500),
            "number" => v.is_number(),
            "boolean" => v.is_boolean(),
            "date" => return check_date(&field, &v),
            "choice" => v.as_str().is_some_and(|s| a["choices"].as_array().is_some_and(|c| c.iter().any(|x| x == s))),
            _ => false,
        };
        if !ok {
            return Err(Error::invalid(&field, "does not fit the attribute's type"));
        }
    }
    Ok(())
}

fn merge_custom(old: &Value, change: &Value) -> Value {
    let mut out = old.as_object().cloned().unwrap_or_default();
    for (k, v) in change.as_object().cloned().unwrap_or_default() {
        if v.is_null() { out.remove(&k); } else { out.insert(k, v); }
    }
    Value::Object(out)
}

/// What the Face needs to order the day: higher is more urgent (ADR 0024).
fn urgency(priority: i64, due: Option<&str>, today: &str) -> f64 {
    let late = match (due.and_then(day_number), day_number(today)) {
        (Some(d), Some(t)) if d < t => (t - d) as f64,
        _ => 0.0,
    };
    let due_today = if due == Some(today) { 3.0 } else { 0.0 };
    priority as f64 * 1.5 + late * 2.0 + due_today
}

fn column(tx: &Tx, project: &str, status: &str, except: Option<&str>) -> Result<Vec<Doc>> {
    let page = tx.query(TASKS, &Query::new().eq("project", project).eq("status", status).eq("archived", false).eq("parent", Value::Null).asc("position").limit(5000))?;
    Ok(page.items.into_iter().filter(|d| Some(d.id.as_str()) != except).collect())
}

fn end_of(tx: &Tx, project: &str, status: &str) -> Result<f64> {
    Ok(column(tx, project, status, None)?.last().and_then(|d| d.body["position"].as_f64()).map(|p| p + GAP).unwrap_or(GAP))
}

/// A finished task that repeats leaves a fresh copy in the first column, due one interval later (ADR 0025).
/// The finished task remembers its successor so completing it twice never makes two.
fn spawn_next(tx: &mut Tx, p: &Value, done: Doc) -> Result<Doc> {
    let r = done.body.get("repeat").cloned().unwrap_or(Value::Null);
    let (Some(every), Some(unit)) = (r["every"].as_i64(), r["unit"].as_str()) else { return Ok(done) };
    if done.body["repeats_into"].is_string() || !done.body["parent"].is_null() {
        return Ok(done);
    }
    let today = date_of(tx.now());
    let base = done.body["due"].as_str().filter(|d| *d > today.as_str()).map(String::from).unwrap_or(today);
    let due = add_interval(&base, every, unit);
    let first = p["statuses"][0]["id"].as_str().unwrap_or("").to_string();
    let b = &done.body;
    let pos = end_of(tx, text(b, "project"), &first)?;
    let number = next_number(tx, COUNTERS, text(b, "project"))?;
    let next = tx.create(TASKS, json!({
        "project": b["project"], "title": b["title"], "status": first, "priority": b["priority"], "due": due,
        "assignee": b["assignee"], "labels": b["labels"], "parent": Value::Null, "position": pos, "archived": false,
        "created_by": b["created_by"], "created_at": tx.now(), "completed_at": Value::Null,
        "custom": b["custom"], "description": b.get("description").cloned().unwrap_or(Value::Null), "repeat": r, "repeat_of": done.id, "number": number,
        "worker": b["worker"], "done_when": b["done_when"], "check": b["check"] == true,
    }))?;
    let mut body = done.body.clone();
    body["repeats_into"] = json!(next.id);
    let done = tx.put(TASKS, &done.id, body, Expect::Rev(done.rev))?;
    let aud = audience(tx, p);
    tx.emit("tasks.recurred", aud.clone(),
        json!({"project": done.body["project"], "from": done.id, "task": view(&next), "entities": [entity(&done), entity(&next)], "refs": richtext::refs_for("tasks.task", &next.id, text(&next.body, "title"), &next.body["description"])}))?;
    notify_assigned(tx, aud, &next)?;
    Ok(done)
}

/// Tells that a task is done, and leaves the next one when it repeats.
fn completed(tx: &mut Tx, p: &Value, d: Doc) -> Result<Doc> {
    let (by, aud) = (tx.who().subject.clone(), audience(tx, p));
    tx.emit("tasks.completed", aud, json!({"project": d.body["project"], "task": d.id, "title": d.body["title"], "created_by": d.body["created_by"], "assignee": d.body["assignee"], "by": by}))?;
    spawn_next(tx, p, d)
}

fn add_note(tx: &mut Tx, p: &Value, t: &Doc, words: &str) -> Result<Value> {
    let (by, at) = (tx.who().subject.clone(), tx.now());
    // notes keep their order even when two come in the same millisecond
    let seq = tx.count(NOTES, &[Cond { field: "task".into(), op: Cmp::Eq, value: json!(t.id) }])? as i64 + 1;
    let d = tx.create(NOTES, json!({"project": t.body["project"], "task": t.id, "text": words, "by": by, "at": at, "seq": seq}))?;
    let aud = audience(tx, p);
    tx.emit("tasks.noted", aud, json!({"project": t.body["project"], "task": t.id, "note": d.id, "title": t.body["title"], "by": by}))?;
    Ok(json!({"id": d.id, "task": t.id, "text": words, "by": by, "at": at}))
}

pub struct Tasks;

impl Plugin for Tasks {
    fn manifest(&self) -> Manifest {
        let date = json!({"type":["string","null"]});
        let proj = json!({"type":"string"});
        let minutes = json!({"type":"integer","minimum":1,"maximum":240});
        let link = json!({"type":"object","required":["type","id"],"additionalProperties":false,"properties":{"type":{"type":"string","maxLength":100},"id":{"type":"string","maxLength":500}}});
        serde_json::from_value(json!({
            "id": "@nuah/tasks", "version": "0.7.0", "name": "Tasks", "namespaces": ["tasks"],
            "provides": [{"extension_point": "prefs.item", "optional": true}],
            "description": "Tasks of a project: columns, order, subtasks, labels, notes and a Today view, shown however the product likes",
            "requires": {"extension_points": ["tasks.project@^1"], "capabilities": ["emit"]},
            "defines": {"extension_points": {"tasks.project": {"version": "1.2.0", "policy": "single",
                "description": "The projects tasks belong to. {action: get, project, write} answers {id, name, statuses [{id, name}] (the last is done), attributes, audience, off?} (`off`: its tasks may be read and not written for now) or refuses one the caller may not read (or change, for write); {action: members, project} answers {members [{subject}], workers? [{id, name}]} (`workers`: who can do a task without an account; left out, there are none); {action: list} answers {projects [{id, name, statuses}]} the caller can see.",
                "input": {"type": "object", "required": ["action"], "properties": {"action": {"enum": ["get", "members", "list"]}, "project": {"type": "string"}, "write": {"type": "boolean"}}}}}},
            "permissions": {"tasks.read": {"description": "Read the tasks of projects you can see", "default": ["admin", "member"]},
                "tasks.write": {"description": "Add and change the tasks of projects you can change", "default": ["admin", "member"]}},
            "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/tasks.json")).expect("the tasks schema")},
            "events": {
                "tasks.created": {}, "tasks.recurred": {}, "tasks.updated": {}, "tasks.moved": {}, "tasks.removed": {},
                "tasks.assigned": {}, "tasks.completed": {}, "tasks.label_created": {}, "tasks.label_removed": {}, "tasks.noted": {}, "tasks.claimed": {}, "tasks.claim_ended": {}, "tasks.to_check": {}
            },
            "operations": {
                "tasks.create": {"kind": "command", "description": "Add a task to a project, optionally as a subtask", "permission": "tasks.write",
                    "reasons": {"tasks.off": "Tasks are switched off in this project", "tasks.assignee_not_member": "Only members can be assigned", "tasks.no_worker": "That worker is not available in this project", "tasks.bad_wait": "A task cannot wait for that one", "tasks.many_waits": "A task waits for at most 20 others", "tasks.unknown_label": "That label is not in this project",
                                "tasks.bad_status": "That column does not exist", "tasks.bad_parent": "A subtask needs a top-level task of the same project as its parent"},
                    "input": {"type":"object","required":["project","title"],"properties":{
                        "project":proj,"title":{"type":"string","minLength":1,"maxLength":200},
                        "status":{"type":"string"},"priority":{"type":"integer","minimum":0,"maximum":10},"due":date,
                        "assignee":{"type":["string","null"]},"worker":{"type":["string","null"],"maxLength":100},"done_when":{"type":["string","null"],"maxLength":2000},"check":{"type":"boolean"},"waits_for":{"type":"array","maxItems":100,"items":{"type":["string","integer"]}},"labels":{"type":"array","maxItems":20,"items":{"type":"string"}},"parent":{"type":["string","null"]},"custom":{"type":"object"},"description":{"type":["object","null"]},"text":{"type":["string","null"],"maxLength":200000},"compact":{"type":"boolean"},"repeat":{"type":["object","null"],"additionalProperties":false,"required":["every","unit"],"properties":{"every":{"type":"integer","minimum":1,"maximum":365},"unit":{"enum":["day","week","month"]}}}},"additionalProperties":false},
                    "output": {"type":"object","required":["id","title","status"]}},
                "tasks.get": {"kind": "query", "description": "One task", "permission": "tasks.read",
                    "input": {"type":"object","required":["project"],"properties":{"project":proj,"id":{"type":"string"},"number":{"type":"integer","minimum":1},"compact":{"type":"boolean"}},"additionalProperties":false},
                    "output": {"type":"object"}},
                "tasks.list": {"kind": "query", "description": "Tasks of a project, filtered and paged", "permission": "tasks.read",
                    "input": {"type":"object","required":["project"],"properties":{
                        "project":proj,"status":{"type":"string"},"assignee":{"type":"string"},"worker":{"type":"string"},"label":{"type":"string"},"parent":{"type":["string","null"]},
                        "archived":{"type":"boolean"},"compact":{"type":"boolean"},"limit":{"type":"integer","minimum":1,"maximum":500},"after":{"type":"integer","minimum":0}},"additionalProperties":false},
                    "output": {"type":"object","required":["tasks"]}},
                "tasks.update": {"kind": "command", "description": "Change a task's fields; pass expected_rev to refuse overwriting someone else's edit", "permission": "tasks.write",
                    "reasons": {"tasks.off": "Tasks are switched off in this project", "tasks.taken": "Somebody works on this task now", "tasks.waiting": "This task waits for others", "tasks.needs_check": "Somebody else has to check this task first", "tasks.stale_revision": "The task changed since you read it", "tasks.archived": "An archived task can only be restored",
                                "tasks.assignee_not_member": "Only members can be assigned", "tasks.no_worker": "That worker is not available in this project", "tasks.bad_wait": "A task cannot wait for that one", "tasks.many_waits": "A task waits for at most 20 others", "tasks.unknown_label": "That label is not in this project", "tasks.bad_status": "That column does not exist"},
                    "input": {"type":"object","required":["project"],"properties":{
                        "project":proj,"id":{"type":"string"},"number":{"type":"integer","minimum":1},"expected_rev":{"type":"integer","minimum":1},"title":{"type":"string","minLength":1,"maxLength":200},
                        "status":{"type":"string"},"priority":{"type":"integer","minimum":0,"maximum":10},"due":date,
                        "assignee":{"type":["string","null"]},"worker":{"type":["string","null"],"maxLength":100},"done_when":{"type":["string","null"],"maxLength":2000},"check":{"type":"boolean"},"waits_for":{"type":"array","maxItems":100,"items":{"type":["string","integer"]}},"labels":{"type":"array","maxItems":20,"items":{"type":"string"}},"archived":{"type":"boolean"},"custom":{"type":"object"},"description":{"type":["object","null"]},"text":{"type":["string","null"],"maxLength":200000},"compact":{"type":"boolean"},"repeat":{"type":["object","null"],"additionalProperties":false,"required":["every","unit"],"properties":{"every":{"type":"integer","minimum":1,"maximum":365},"unit":{"enum":["day","week","month"]}}}},"additionalProperties":false},
                    "output": {"type":"object","required":["id","title","status"]}},
                "tasks.move": {"kind": "command", "description": "Move a task to a column and a place in it; pass expected_rev to refuse moving what changed since you read it", "permission": "tasks.write",
                    "reasons": {"tasks.stale_revision": "The task changed since you read it", "tasks.off": "Tasks are switched off in this project", "tasks.taken": "Somebody works on this task now", "tasks.waiting": "This task waits for others", "tasks.needs_check": "Somebody else has to check this task first", "tasks.bad_status": "That column does not exist", "tasks.unknown_attribute": "That attribute is not defined in this project", "tasks.archived": "An archived task can only be restored"},
                    "input": {"type":"object","required":["project"],"properties":{"project":proj,"id":{"type":"string"},"number":{"type":"integer","minimum":1},"expected_rev":{"type":"integer","minimum":1},"status":{"type":"string"},"after":{"type":["string","null"]},"compact":{"type":"boolean"}},"additionalProperties":false},
                    "output": {"type":"object","required":["id","title","status"]}},
                "tasks.remove": {"kind": "command", "output": {"type":"object"}, "description": "Delete a task and its subtasks", "permission": "tasks.write",
                    "reasons": {"tasks.taken": "Somebody works on this task now", "tasks.off": "Tasks are switched off in this project"},
                    "input": {"type":"object","required":["project"],"properties":{"project":proj,"id":{"type":"string"},"number":{"type":"integer","minimum":1}},"additionalProperties":false}},
                "tasks.query": {"kind": "query", "description": "Find tasks in a project: filter, sort (also by custom attributes), page", "permission": "tasks.read",
                    "input": {"type":"object","required":["project"],"properties":{"project":proj,"status":{"type":"string"},"assignee":{"type":["string","null"]},"worker":{"type":["string","null"]},"label":{"type":"string"},
                        "priority_min":{"type":"integer","minimum":0,"maximum":10},"due_before":date,"due_after":date,"done":{"type":"boolean"},"archived":{"type":"boolean"},
                        "q":{"type":"string","maxLength":100},"now":{"enum":["waiting","taken","to_check"]},"custom":{"type":"object"},"sort":{"type":"string","maxLength":40},"desc":{"type":"boolean"},
                        "compact":{"type":"boolean"},"limit":{"type":"integer","minimum":1,"maximum":500},"after":{"type":"integer","minimum":0}},"additionalProperties":false},
                    "output": {"type":"object","required":["tasks"]}},
                "tasks.ready": {"kind": "query", "description": "The tasks that can be started now, best first: open, given to nobody or to a worker who is there, waiting for nothing and with nobody on them", "permission": "tasks.read",
                    "input": {"type":"object","required":["project"],"properties":{"project":proj,"worker":{"type":"string","maxLength":100},"compact":{"type":"boolean"},"limit":{"type":"integer","minimum":1,"maximum":100}},"additionalProperties":false},
                    "output": {"type":"object","required":["tasks"]}},
                "tasks.claim": {"kind": "command", "description": "Take a task for a worker, for 30 minutes unless said: until then nobody else gets it. Renew it while the work goes on", "permission": "tasks.write",
                    "reasons": {"tasks.off": "Tasks are switched off in this project", "tasks.taken": "Somebody works on this task now", "tasks.waiting": "This task waits for others", "tasks.not_ready": "This task cannot be started now", "tasks.no_worker": "That worker is not available in this project"},
                    "input": {"type":"object","required":["project","worker"],"properties":{"project":proj,"id":{"type":"string"},"number":{"type":"integer","minimum":1},"worker":{"type":"string","maxLength":100},"minutes":minutes,"ref":link},"additionalProperties":false},
                    "output": {"type":"object","required":["claim","try","until","task"]}},
                "tasks.claim.renew": {"kind": "command", "description": "Keep a task: its claim now ends this many minutes from now", "permission": "tasks.write",
                    "reasons": {"tasks.off": "Tasks are switched off in this project", "tasks.claim_over": "This claim is over"},
                    "input": {"type":"object","required":["project","claim"],"properties":{"project":proj,"claim":{"type":"string"},"minutes":minutes},"additionalProperties":false},
                    "output": {"type":"object","required":["until"]}},
                "tasks.claim.release": {"kind": "command", "description": "Give a task back unfinished: it can be started again", "permission": "tasks.write",
                    "reasons": {"tasks.off": "Tasks are switched off in this project", "tasks.claim_over": "This claim is over"},
                    "input": {"type":"object","required":["project","claim"],"properties":{"project":proj,"claim":{"type":"string"},"why":{"type":"string","maxLength":2000}},"additionalProperties":false},
                    "output": {"type":"object","required":["task"]}},
                "tasks.claim.finish": {"kind": "command", "description": "Say that a task is finished and what was done; it is closed, or waits for somebody else's check when it needs one", "permission": "tasks.write",
                    "reasons": {"tasks.off": "Tasks are switched off in this project", "tasks.claim_over": "This claim is over", "tasks.stale_revision": "The task changed at the same moment"},
                    "input": {"type":"object","required":["project","claim","said"],"properties":{"project":proj,"claim":{"type":"string"},"said":{"type":"string","minLength":1,"maxLength":20000},"links":{"type":"array","maxItems":20,"items":link}},"additionalProperties":false},
                    "output": {"type":"object","required":["task"]}},
                "tasks.check": {"kind": "command", "description": "Say whether a finished task is good: it is closed, or goes back with what is missing. Never by the worker who did it", "permission": "tasks.write",
                    "reasons": {"tasks.off": "Tasks are switched off in this project", "tasks.own_work": "Somebody else has to check this work", "tasks.no_check": "This try does not wait for a check", "tasks.no_worker": "That worker is not available in this project", "tasks.stale_revision": "The task changed since it was finished"},
                    "input": {"type":"object","required":["project","try","ok"],"properties":{"project":proj,"id":{"type":"string"},"number":{"type":"integer","minimum":1},"try":{"type":"integer","minimum":1},"ok":{"type":"boolean"},"said":{"type":"string","maxLength":20000},"worker":{"type":"string","maxLength":100}},"additionalProperties":false},
                    "output": {"type":"object","required":["task"]}},
                "tasks.claims": {"kind": "query", "description": "Who took a task, when, and how each try ended, newest first", "permission": "tasks.read",
                    "input": {"type":"object","required":["project"],"properties":{"project":proj,"id":{"type":"string"},"number":{"type":"integer","minimum":1}},"additionalProperties":false},
                    "output": {"type":"object","required":["claims"]}},
                "tasks.stats": {"kind": "query", "description": "Numbers for a project's overview: per column, per priority band, overdue, and completions per day", "permission": "tasks.read",
                    "input": {"type":"object","required":["project"],"properties":{"project":proj,"days":{"type":"integer","minimum":1,"maximum":120}},"additionalProperties":false},
                    "output": schemas::stats()},
                "tasks.focus": {"kind": "query", "description": "Where to start the day: your open tasks ranked by urgency, the top few and then some more",
                    "input": {"type":"object","properties":{"today":{"type":"string"}},"additionalProperties":false},
                    "output": schemas::focus()},
                "tasks.my": {"kind": "query", "description": "Today: what is assigned to you, across projects",
                    "input": {"type":"object","properties":{"today":{"type":"string"}},"additionalProperties":false},
                    "output": schemas::my_tasks()},
                "tasks.labels.create": {"kind": "command", "description": "Add a label to a project", "permission": "tasks.write",
                    "reasons": {"tasks.off": "Tasks are switched off in this project"},
                    "input": {"type":"object","required":["project","name"],"properties":{"project":proj,"name":{"type":"string","minLength":1,"maxLength":40},"color":{"type":"string","maxLength":20}},"additionalProperties":false},
                    "output": schemas::label()},
                "tasks.labels.list": {"kind": "query", "description": "The labels of a project", "permission": "tasks.read",
                    "input": {"type":"object","required":["project"],"properties":{"project":proj},"additionalProperties":false},
                    "output": schemas::labels()},
                "tasks.labels.remove": {"kind": "command", "output": {"type":"object"}, "description": "Remove a label from a project and from its tasks", "permission": "tasks.write",
                    "reasons": {"tasks.off": "Tasks are switched off in this project"},
                    "input": {"type":"object","required":["project","id"],"properties":{"project":proj,"id":{"type":"string"}},"additionalProperties":false}},
                "tasks.note": {"kind": "command", "description": "Add an update to a task, kept in order; prefer this to rewriting its description", "permission": "tasks.write",
                    "reasons": {"tasks.off": "Tasks are switched off in this project"},
                    "input": {"type":"object","required":["project","text"],"properties":{"project":proj,"id":{"type":"string"},"number":{"type":"integer","minimum":1},"text":{"type":"string","minLength":1,"maxLength":20000}},"additionalProperties":false},
                    "output": {"type":"object","required":["id","task","text","at"]}},
                "tasks.notes": {"kind": "query", "description": "A task's updates, oldest first", "permission": "tasks.read",
                    "input": {"type":"object","required":["project"],"properties":{"project":proj,"id":{"type":"string"},"number":{"type":"integer","minimum":1},"limit":{"type":"integer","minimum":1,"maximum":500}},"additionalProperties":false},
                    "output": {"type":"object","required":["notes"]}},
                "tasks.columns_free": {"kind": "query", "description": "For a product changing a project's columns: refuses when a column left out still holds tasks", "permission": "tasks.read",
                    "reasons": {"tasks.off": "Tasks are switched off in this project", "tasks.status_in_use": "A column that still holds tasks cannot be removed"},
                    "input": {"type":"object","required":["project","statuses"],"properties":{"project":proj,"statuses":{"type":"array"}},"additionalProperties":false}},
                "tasks.project_gone": {"kind": "command", "output": {"type":"object"}, "description": "For a product that deleted a project: removes its tasks and labels (refused while the project is still there; nothing is removed for a caller who made no task in it)", "permission": "tasks.write",
                    "reasons": {"tasks.project_exists": "That project is still there"},
                    "input": {"type":"object","required":["project"],"properties":{"project":proj},"additionalProperties":false}},
                "tasks.member_left": {"kind": "command", "output": {"type":"object"}, "description": "For a product that took a person off a project: unassigns their tasks (refused while they are a member)", "permission": "tasks.write",
                    "reasons": {"tasks.still_member": "That person is still a member"},
                    "input": {"type":"object","required":["project","subject"],"properties":{"project":proj,"subject":{"type":"string"}},"additionalProperties":false}}
            },
        }))
        .expect("the tasks manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        claims::bind(b);
        b.provide("prefs.item", |_tx, _i| {
            Ok(json!({"items": [
                json!({"key": "tasks.default_priority", "group": "behaviour", "type": "integer", "default": 0, "min": 0, "max": 10, "label": {"en": "Default task priority", "ar": "أولوية المهمة الافتراضية"}}),
                json!({"key": "tasks.due_soon_days", "group": "behaviour", "type": "integer", "default": 3, "min": 0, "max": 30, "label": {"en": "Due soon window (days)", "ar": "نافذة الاستحقاق القريب (أيام)"}}),
            ]}))
        });
        b.op("tasks.create", |tx, i| {
            let project = text(&i, "project").to_string();
            let p = project_of(tx, &project, true)?;
            let status = i.get("status").and_then(|s| s.as_str()).map(String::from).unwrap_or_else(|| p["statuses"][0]["id"].as_str().unwrap_or("").to_string());
            if !has_status(&p, &status) {
                return Err(Error::reason(Category::Invalid, "tasks.bad_status", "That column does not exist"));
            }
            let assignee = i.get("assignee").cloned().unwrap_or(Value::Null);
            one_of_two(&i)?;
            check_assignee(tx, &project, &assignee)?;
            let worker = i.get("worker").cloned().unwrap_or(Value::Null);
            check_worker(tx, &project, &worker)?;
            let labels = i.get("labels").cloned().unwrap_or_else(|| json!([]));
            check_labels(tx, &project, &labels)?;
            if let Some(due) = i.get("due") {
                check_date("due", due)?;
            }
            let parent = i.get("parent").cloned().unwrap_or(Value::Null);
            if let Some(pid) = parent.as_str() {
                let ok = tx.get(TASKS, pid)?.is_some_and(|t| text(&t.body, "project") == project && t.body["parent"].is_null() && t.body["archived"] == false);
                if !ok {
                    return Err(Error::reason(Category::Invalid, "tasks.bad_parent", "A subtask needs a top-level task of the same project as its parent"));
                }
            }
            let position = if parent.is_null() { end_of(tx, &project, &status)? } else { GAP };
            let custom = i.get("custom").cloned().unwrap_or_else(|| json!({}));
            check_custom(&p, &custom)?;
            let description = description_in(&i)?.unwrap_or(Value::Null);
            if !description.is_null() {
                richtext::check("description", &description)?;
            }
            let me = tx.who().subject.clone();
            let now = tx.now();
            let done = status == last_status(&p);
            let number = next_number(tx, COUNTERS, &project)?;
            let d = tx.create(TASKS, json!({
                "project": project, "title": i["title"], "status": status,
                "priority": i.get("priority").cloned().unwrap_or(json!(0)), "due": i.get("due").cloned().unwrap_or(Value::Null),
                "assignee": assignee, "labels": labels, "parent": parent, "position": position, "archived": false,
                "created_by": me, "created_at": now, "completed_at": if done { json!(now) } else { Value::Null }, "number": number,
                "custom": custom, "description": description, "repeat": i.get("repeat").cloned().unwrap_or(Value::Null),
                "worker": worker, "done_when": i.get("done_when").cloned().unwrap_or(Value::Null), "check": i["check"] == true,
                "words_by": claims::words_by(tx),
            }))?;
            if let Some(on) = i["waits_for"].as_array() {
                waits::set(tx, &project, &d, on)?;
            }
            claims::guard_new(tx, &p, &d)?;
            let aud = audience(tx, &p);
            tx.emit("tasks.created", aud.clone(), json!({"project": project, "task": view(&d), "entity": entity(&d), "refs": richtext::refs_for("tasks.task", &d.id, text(&d.body, "title"), &d.body["description"])}))?;
            notify_assigned(tx, aud, &d)?;
            tx.metrics().inc("nuah_tasks_created_total", &[], 1.0);
            answer_one(tx, &i, &d)
        });

        b.op("tasks.get", |tx, i| {
            let project = text(&i, "project").to_string();
            project_of(tx, &project, false)?;
            let d = find(tx, &project, &i)?;
            answer_one(tx, &i, &d)
        });

        b.op("tasks.list", |tx, i| {
            let project = text(&i, "project").to_string();
            project_of(tx, &project, false)?;
            let project = project.as_str();
            let mut q = Query::new().eq("project", project).eq("archived", i.get("archived").and_then(|a| a.as_bool()).unwrap_or(false));
            if let Some(s) = i.get("status") {
                q = q.eq("status", s.clone());
            }
            if let Some(a) = i.get("assignee") {
                q = q.eq("assignee", a.clone());
            }
            if let Some(w) = i.get("worker") {
                q = q.eq("worker", w.clone());
            }
            if let Some(l) = i.get("label") {
                q = q.has("labels", l.clone());
            }
            if let Some(p) = i.get("parent") {
                q = q.eq("parent", p.clone());
            }
            let q = q.asc("position").limit(i.get("limit").and_then(|l| l.as_u64()).unwrap_or(200) as usize).offset(i.get("after").and_then(|l| l.as_u64()).unwrap_or(0) as usize);
            let page = tx.query(TASKS, &q)?;
            Ok(json!({"tasks": answer(tx, project, &i, &page.items)?, "next": page.next}))
        });

        b.op("tasks.update", |tx, i| {
            let project = text(&i, "project").to_string();
            let p = project_of(tx, &project, true)?;
            let old = find(tx, &project, &i)?;
            if let Some(n) = i["expected_rev"].as_u64() {
                if n != old.rev {
                    return Err(Error::reason(Category::Conflict, "tasks.stale_revision", "The task changed since you read it"));
                }
            }
            let only_restore = i.as_object().is_some_and(|o| o.keys().all(|k| ["project", "id", "number", "expected_rev", "archived", "compact"].contains(&k.as_str())));
            if old.body["archived"] == true && !(only_restore && i["archived"] == false) {
                return Err(Error::reason(Category::Conflict, "tasks.archived", "An archived task can only be restored"));
            }
            let mut body = old.body.clone();
            let mut changes = serde_json::Map::new();
            one_of_two(&i)?;
            for field in ["title", "priority", "due", "assignee", "worker", "done_when", "check", "labels", "archived", "status"] {
                let Some(new) = i.get(field) else { continue };
                if &body[field] == new || (new == false && body[field].is_null()) {
                    continue;
                }
                match field {
                    "status" if !has_status(&p, new.as_str().unwrap_or("")) => return Err(Error::reason(Category::Invalid, "tasks.bad_status", "That column does not exist")),
                    "due" => check_date("due", new)?,
                    "assignee" => check_assignee(tx, &project, new)?,
                    "worker" => check_worker(tx, &project, new)?,
                    "labels" => check_labels(tx, &project, new)?,
                    _ => {}
                }
                changes.insert(field.into(), json!([body[field], new]));
                body[field] = new.clone();
            }
            // who it is given to now takes the place of the other kind
            for (given, other) in [("worker", "assignee"), ("assignee", "worker")] {
                if i[given].is_string() && !body[other].is_null() {
                    changes.insert(other.into(), json!([body[other], null]));
                    body[other] = Value::Null;
                }
            }
            if let Some(c) = i.get("custom") {
                check_custom(&p, c)?;
                let merged = merge_custom(&body["custom"], c);
                if merged != body["custom"] {
                    changes.insert("custom".into(), json!([body["custom"], merged]));
                    body["custom"] = merged;
                }
            }
            if let Some(r) = i.get("repeat") {
                if r != &body["repeat"] && !(r.is_null() && body.get("repeat").is_none()) {
                    changes.insert("repeat".into(), json!([body.get("repeat").cloned().unwrap_or(Value::Null), r]));
                    body["repeat"] = r.clone();
                }
            }
            if let Some(dsc) = description_in(&i)? {
                if !dsc.is_null() {
                    richtext::check("description", &dsc)?;
                }
                if dsc != body["description"] {
                    changes.insert("description".into(), json!(true));
                    body["description"] = dsc;
                }
            }
            let waited = if i["waits_for"].is_array() { waits::open(tx, &project)?.blocks(&old) } else { vec![] };
            if let Some(on) = i["waits_for"].as_array() {
                if let Some((before, after)) = waits::set(tx, &project, &old, on)? {
                    changes.insert("waits_for".into(), json!([before, after]));
                }
            }
            if changes.is_empty() {
                return answer_one(tx, &json!({}), &old);
            }
            if ["title", "description", "done_when"].iter().any(|k| changes.contains_key(*k)) {
                body["words_by"] = claims::words_by(tx);
                if old.body["to_check"].is_object() {
                    body["to_check"]["changed"] = json!(true);
                }
            }
            let status = text(&body, "status").to_string();
            let wants = claims::Wants {
                status: changes.contains_key("status").then_some(status.as_str()),
                given: changes.contains_key("worker") || changes.contains_key("assignee"),
                away: changes.contains_key("archived") && body["archived"] == true,
                uncheck: changes.contains_key("check") && body["check"] != true,
                waited,
            };
            claims::guard(tx, &p, &old, &wants, &mut body)?;
            let last = last_status(&p);
            let was_done = text(&old.body, "status") == last;
            let is_done = text(&body, "status") == last;
            if is_done && !was_done {
                body["completed_at"] = json!(tx.now());
            } else if !is_done && was_done {
                body["completed_at"] = Value::Null;
            }
            if changes.contains_key("status") {
                body["by_claim"] = json!(false);
            }
            if changes.contains_key("status") && body["parent"].is_null() {
                body["position"] = json!(end_of(tx, &project, text(&body, "status"))?);
            }
            let d = tx.put(TASKS, &old.id, body, Expect::Rev(old.rev)).map_err(|e| stale(e, "tasks.stale_revision", "The task"))?;
            let aud = audience(tx, &p);
            tx.emit("tasks.updated", aud.clone(), json!({"project": project, "task": view(&d), "changes": changes, "entity": entity(&d),
                "refs": richtext::refs_for("tasks.task", &d.id, text(&d.body, "title"), &d.body["description"])}))?;
            if changes.contains_key("assignee") {
                notify_assigned(tx, aud.clone(), &d)?;
            }
            let d = if is_done && !was_done { completed(tx, &p, d)? } else { d };
            answer_one(tx, &i, &d)
        });

        b.op("tasks.move", |tx, i| {
            let project = text(&i, "project").to_string();
            let p = project_of(tx, &project, true)?;
            let t = find(tx, &project, &i)?;
            if i["expected_rev"].as_u64().is_some_and(|n| n != t.rev as u64) {
                return Err(Error::reason(Category::Conflict, "tasks.stale_revision", "The task changed since you read it"));
            }
            if t.body["archived"] == true {
                return Err(Error::reason(Category::Conflict, "tasks.archived", "An archived task can only be restored"));
            }
            let status = i.get("status").and_then(|s| s.as_str()).unwrap_or(text(&t.body, "status")).to_string();
            if !has_status(&p, &status) {
                return Err(Error::reason(Category::Invalid, "tasks.bad_status", "That column does not exist"));
            }
            let mut col = column(tx, &project, &status, Some(&t.id))?;
            let at = match i.get("after").and_then(|a| a.as_str()) {
                None => 0,
                Some(a) => col.iter().position(|d| d.id == a).map(|n| n + 1).ok_or_else(|| Error::not_found("task to place after"))?,
            };
            let before = if at == 0 { None } else { col[at - 1].body["position"].as_f64() };
            let next = col.get(at).and_then(|d| d.body["position"].as_f64());
            let pos = match (before, next) {
                (None, None) => GAP,
                (None, Some(n)) => n - GAP,
                (Some(b), None) => b + GAP,
                (Some(b), Some(n)) => (b + n) / 2.0,
            };
            let crowded = matches!((before, next), (Some(b), Some(n)) if (n - b).abs() < 1e-6);
            let was_done = text(&t.body, "status") == last_status(&p);
            let is_done = status == last_status(&p);
            let mut body = t.body.clone();
            if text(&body, "status") != status {
                claims::guard(tx, &p, &t, &claims::Wants { status: Some(&status), ..Default::default() }, &mut body)?;
                body["by_claim"] = json!(false);
            }
            body["status"] = json!(status);
            body["position"] = json!(pos);
            if is_done && !was_done {
                body["completed_at"] = json!(tx.now());
            } else if !is_done && was_done {
                body["completed_at"] = Value::Null;
            }
            let mut positions = serde_json::Map::new();
            let mut moved = if crowded {
                // renumber the whole column, with the moved task in its place
                let mut order: Vec<String> = col.drain(..).map(|d| d.id).collect();
                order.insert(at, t.id.clone());
                let mut moved = None;
                for (n, id) in order.iter().enumerate() {
                    let p = GAP * (n as f64 + 1.0);
                    positions.insert(id.clone(), json!(p));
                    if *id == t.id {
                        body["position"] = json!(p);
                        moved = Some(tx.put(TASKS, id, body.clone(), Expect::Rev(t.rev))?);
                    } else {
                        let d = tx.get(TASKS, id)?.ok_or_else(|| Error::internal("column changed"))?;
                        let mut b2 = d.body.clone();
                        b2["position"] = json!(p);
                        tx.put(TASKS, id, b2, Expect::Rev(d.rev))?;
                    }
                }
                moved.ok_or_else(|| Error::internal("moved task vanished"))?
            } else {
                positions.insert(t.id.clone(), json!(pos));
                tx.put(TASKS, &t.id, body, Expect::Rev(t.rev)).map_err(|e| stale(e, "tasks.stale_revision", "The task"))?
            };
            let aud = audience(tx, &p);
            tx.emit("tasks.moved", aud, json!({"project": project, "task": t.id, "status": status, "positions": positions, "entity": entity(&moved)}))?;
            if is_done && !was_done {
                moved = completed(tx, &p, moved)?;
            }
            answer_one(tx, &i, &moved)
        });

        b.op("tasks.remove", |tx, i| {
            let project = text(&i, "project").to_string();
            let p = project_of(tx, &project, true)?;
            let t = find(tx, &project, &i)?;
            let subs = tx.query(TASKS, &Query::new().eq("parent", t.id.as_str()).limit(1000))?;
            for d in std::iter::once(&t).chain(&subs.items) {
                claims::guard(tx, &p, d, &claims::Wants { away: true, ..Default::default() }, &mut d.body.clone())?;
            }
            let sub_ids: Vec<String> = subs.items.iter().map(|d| d.id.clone()).collect();
            for id in sub_ids.iter().chain([&t.id]) {
                for (coll, field) in [(waits::WAITS, "task"), (waits::WAITS, "on"), (claims::CLAIMS, "task")] {
                    for r in waits::all(tx, coll, Query::new().eq(field, id.as_str()))? {
                        tx.delete(coll, &r.id)?;
                    }
                }
                tx.delete(TASKS, id)?;
            }
            let aud = audience(tx, &p);
            tx.emit("tasks.removed", aud, json!({"project": project, "task": t.id, "subtasks": sub_ids, "title": t.body["title"],
                "entities": std::iter::once(&t.id).chain(&sub_ids).map(|id| json!({"kind": "tasks.task", "id": id, "removed": true})).collect::<Vec<_>>()}))?;
            Ok(json!({}))
        });


        b.op("tasks.query", |tx, i| {
            let project = text(&i, "project").to_string();
            let p = project_of(tx, &project, false)?;
            let mut q = Query::new().eq("project", project.as_str()).eq("archived", i["archived"] == true);
            if let Some(s) = i.get("status") { q = q.eq("status", s.clone()); }
            if let Some(a) = i.get("assignee") { q = q.eq("assignee", a.clone()); }
            if let Some(w) = i.get("worker") { q = q.eq("worker", w.clone()); }
            if let Some(l) = i.get("label") { q = q.has("labels", l.clone()); }
            if let Some(p) = i.get("priority_min") { q = q.gte("priority", p.clone()); }
            if let Some(d) = i.get("due_before") { check_date("due_before", d)?; q = q.lte("due", d.clone()); }
            if let Some(d) = i.get("due_after") { check_date("due_after", d)?; q = q.gte("due", d.clone()); }
            match i.get("done").and_then(|d| d.as_bool()) {
                Some(true) => q = q.ne("completed_at", Value::Null),
                Some(false) => q = q.eq("completed_at", Value::Null),
                None => {}
            }
            for (k, v) in i.get("custom").and_then(|c| c.as_object()).cloned().unwrap_or_default() {
                check_custom(&p, &json!({ k.clone(): v.clone() }))?;
                q = q.eq(&format!("custom.{k}"), v);
            }
            let sort = i.get("sort").and_then(|s| s.as_str()).unwrap_or("position");
            let sortable = ["position", "title", "priority", "due", "created_at", "completed_at", "status"];
            let field = if let Some(k) = sort.strip_prefix("custom.") {
                if !p["attributes"].as_array().is_some_and(|a| a.iter().any(|x| text(x, "key") == k)) {
                    return Err(Error::invalid("sort", "is not an attribute of this project"));
                }
                sort.to_string()
            } else if sortable.contains(&sort) {
                sort.to_string()
            } else {
                return Err(Error::invalid("sort", "cannot sort by that"));
            };
            q = if i["desc"] == true { q.desc(&field) } else { q.asc(&field) };
            let q = q.limit(5000);
            let needle = text(&i, "q").to_lowercase();
            let mut rows: Vec<Doc> = tx.query(TASKS, &q)?.items;
            if !needle.is_empty() {
                rows.retain(|d| text(&d.body, "title").to_lowercase().contains(&needle) || richtext::text_of(d.body.get("description").unwrap_or(&Value::Null)).to_lowercase().contains(&needle));
            }
            if let Some(now) = i["now"].as_str() {
                let state = claims::state(tx, &project)?;
                rows.retain(|d| claims::word(&state.now(d)).is_some_and(|(w, _)| w == now));
            }
            let (limit, after) = (i.get("limit").and_then(|l| l.as_u64()).unwrap_or(200) as usize, i.get("after").and_then(|l| l.as_u64()).unwrap_or(0) as usize);
            let total = rows.len();
            let page: Vec<Doc> = rows.into_iter().skip(after).take(limit).collect();
            let page = answer(tx, &project, &i, &page)?;
            Ok(json!({"tasks": page, "total": total, "next": if after + limit < total { json!(after + limit) } else { Value::Null }}))
        });

        b.op("tasks.stats", |tx, i| {
            let project = text(&i, "project").to_string();
            let days = i.get("days").and_then(|d| d.as_i64()).unwrap_or(30);
            let p = project_of(tx, &project, false)?;
            let today = date_of(tx.now());
            let last = last_status(&p);
            let rows = tx.query(TASKS, &Query::new().eq("project", project.as_str()).eq("archived", false).limit(5000))?.items;
            let mut by_status = serde_json::Map::new();
            for s in p["statuses"].as_array().cloned().unwrap_or_default() {
                by_status.insert(text(&s, "id").to_string(), json!(0));
            }
            let mut by_band = serde_json::Map::new();
            for b_ in ["low", "medium", "high", "urgent"] {
                by_band.insert(b_.into(), json!(0));
            }
            let (mut open, mut done, mut overdue) = (0u64, 0u64, 0u64);
            let mut per_day: std::collections::BTreeMap<String, u64> = (0..days).map(|n| (days_before(&today, n), 0)).collect();
            for d in &rows {
                let st = text(&d.body, "status").to_string();
                if let Some(n) = by_status.get_mut(&st) { *n = json!(n.as_u64().unwrap_or(0) + 1); }
                if st == last {
                    done += 1;
                    if let Some(at) = d.body["completed_at"].as_i64() {
                        if let Some(n) = per_day.get_mut(&date_of(at)) { *n += 1; }
                    }
                } else {
                    open += 1;
                    let bd = band(d.body["priority"].as_i64().unwrap_or(0));
                    if let Some(n) = by_band.get_mut(bd) { *n = json!(n.as_u64().unwrap_or(0) + 1); }
                    if d.body["due"].as_str().is_some_and(|x| x < today.as_str()) { overdue += 1; }
                }
            }
            Ok(json!({"total": rows.len(), "open": open, "done": done, "overdue": overdue, "by_status": by_status, "by_band": by_band, "today": today,
                "completed_per_day": per_day.into_iter().map(|(date, n)| json!({"date": date, "n": n})).collect::<Vec<_>>()}))
        });

        b.op("tasks.focus", |tx, i| {
            let today = i.get("today").and_then(|t| t.as_str()).map(String::from).unwrap_or_else(|| date_of(tx.now()));
            let me = tx.who().subject.clone();
            let projects = tx.extension_call(POINT, json!({"action": "list"}))?;
            let mut scored: Vec<(f64, Value)> = vec![];
            for p in projects["projects"].as_array().cloned().unwrap_or_default() {
                let pid = text(&p, "id").to_string();
                let last = last_status(&p);
                let page = tx.query(TASKS, &Query::new().eq("project", pid.as_str()).eq("assignee", me.as_str()).eq("archived", false).limit(1000))?;
                let open: Vec<Doc> = page.items.into_iter().filter(|d| text(&d.body, "status") != last).collect();
                for (d, mut v) in open.iter().zip(answer(tx, &pid, &i, &open)?) {
                    let score = urgency(d.body["priority"].as_i64().unwrap_or(0), d.body["due"].as_str(), &today);
                    v["project_name"] = p["name"].clone();
                    v["score"] = json!(score);
                    scored.push((score, v));
                }
            }
            scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then_with(|| text(&a.1, "due").cmp(text(&b.1, "due"))).then_with(|| text(&a.1, "id").cmp(text(&b.1, "id"))));
            let rows: Vec<Value> = scored.into_iter().map(|(_, v)| v).collect();
            Ok(json!({"today": today, "start": rows.iter().take(5).cloned().collect::<Vec<_>>(), "also": rows.iter().skip(5).take(10).cloned().collect::<Vec<_>>(), "open": rows.len()}))
        });

        b.op("tasks.my", |tx, i| {
            let today = i.get("today").and_then(|t| t.as_str()).map(String::from).unwrap_or_else(|| date_of(tx.now()));
            let me = tx.who().subject.clone();
            let projects = tx.extension_call(POINT, json!({"action": "list"}))?;
            let mut out = vec![];
            for p in projects["projects"].as_array().cloned().unwrap_or_default() {
                let pid = text(&p, "id").to_string();
                let last = last_status(&p);
                let page = tx.query(TASKS, &Query::new().eq("project", pid.as_str()).eq("assignee", me.as_str()).eq("archived", false).limit(500))?;
                let open: Vec<Doc> = page.items.into_iter().filter(|d| text(&d.body, "status") != last).collect();
                for (d, mut v) in open.iter().zip(answer(tx, &pid, &i, &open)?) {
                    let due = d.body["due"].as_str();
                    let bucket = match due {
                        None => "undated",
                        Some(x) if x < today.as_str() => "overdue",
                        Some(x) if x == today => "today",
                        _ => "upcoming",
                    };
                    v["bucket"] = json!(bucket);
                    v["project_name"] = p["name"].clone();
                    out.push(v);
                }
            }
            let rank = |b: &str| ["overdue", "today", "upcoming", "undated"].iter().position(|x| *x == b).unwrap_or(9);
            out.sort_by(|a, b| rank(text(a, "bucket")).cmp(&rank(text(b, "bucket"))).then_with(|| text(a, "due").cmp(text(b, "due"))).then_with(|| b["priority"].as_i64().cmp(&a["priority"].as_i64())));
            Ok(json!({"today": today, "tasks": out}))
        });

        b.op("tasks.labels.create", |tx, i| {
            let project = text(&i, "project").to_string();
            let p = project_of(tx, &project, true)?;
            let name = text(&i, "name").trim().to_string();
            let dup = tx.count(LABELS, &[Cond { field: "project".into(), op: Cmp::Eq, value: json!(project) }, Cond { field: "name".into(), op: Cmp::Eq, value: json!(name) }])?;
            if dup > 0 {
                return Err(Error::reason(Category::Conflict, "tasks.label_exists", "A label with that name already exists"));
            }
            let d = tx.create(LABELS, json!({"project": project, "name": name, "color": i.get("color").cloned().unwrap_or(json!("gray"))}))?;
            tx.emit("tasks.label_created", audience(tx, &p), json!({"project": project, "label": d.id, "name": name}))?;
            Ok(json!({"id": d.id, "name": name, "color": d.body["color"]}))
        });
        b.op("tasks.labels.list", |tx, i| {
            project_of(tx, text(&i, "project"), false)?;
            let page = tx.query(LABELS, &Query::new().eq("project", text(&i, "project")).asc("name").limit(500))?;
            Ok(json!({"labels": page.items.iter().map(|d| json!({"id": d.id, "name": d.body["name"], "color": d.body["color"]})).collect::<Vec<_>>()}))
        });
        b.op("tasks.labels.remove", |tx, i| {
            let project = text(&i, "project").to_string();
            let p = project_of(tx, &project, true)?;
            let id = text(&i, "id").to_string();
            let l = tx.get(LABELS, &id)?.filter(|l| text(&l.body, "project") == project).ok_or_else(|| Error::not_found("label"))?;
            let page = tx.query(TASKS, &Query::new().eq("project", project.as_str()).has("labels", id.as_str()).limit(2000))?;
            for t in page.items {
                let mut body = t.body.clone();
                body["labels"] = json!(ids_of(&t.body["labels"]).into_iter().filter(|x| *x != id).collect::<Vec<_>>());
                tx.put(TASKS, &t.id, body, Expect::Rev(t.rev))?;
            }
            tx.delete(LABELS, &l.id)?;
            tx.emit("tasks.label_removed", audience(tx, &p), json!({"project": project, "label": id}))?;
            Ok(json!({}))
        });

        // A column that still holds tasks cannot be removed from the project: the product asks before it changes the columns.
        b.op("tasks.columns_free", |tx, input| {
            let new = input["statuses"].as_array().cloned().unwrap_or_default();
            let project = text(&input, "project").to_string();
            let current = project_of(tx, &project, true)?;
            for s in current["statuses"].as_array().cloned().unwrap_or_default() {
                let id = text(&s, "id");
                if new.iter().any(|n| text(n, "id") == id) {
                    continue;
                }
                let n = tx.count(TASKS, &[Cond { field: "project".into(), op: Cmp::Eq, value: json!(project) }, Cond { field: "status".into(), op: Cmp::Eq, value: json!(id) }])?;
                if n > 0 {
                    return Err(Error::reason(Category::Conflict, "tasks.status_in_use", "A column that still holds tasks cannot be removed").with_params(json!({"status": id, "tasks": n})));
                }
            }
            Ok(json!({"free": true}))
        });

        // The product tells what happened to a project; each answer is checked, so a caller cannot use it to remove what is still there.
        b.op("tasks.project_gone", |tx, i| {
            let project = text(&i, "project").to_string();
            match tx.extension_call(POINT, json!({"action": "get", "project": project, "write": false})) {
                Ok(p) if !p.is_null() => return Err(Error::reason(Category::Conflict, "tasks.project_exists", "That project is still there")),
                Err(e) if e.category != Category::NotFound => return Err(e),
                _ => {}
            }
            // to somebody else a project they may not see looks gone too: only who made a task there clears it away, and the others
            // are told what they would be told of a project that never was
            let mine = Query::new().eq("project", project.as_str()).eq("created_by", tx.who().subject.as_str()).limit(1);
            if tx.query(TASKS, &mine)?.items.is_empty() {
                return Ok(json!({"removed": 0}));
            }
            let mut removed = 0;
            for coll in [TASKS, LABELS, NOTES, waits::WAITS, claims::CLAIMS] {
                loop {
                    let page = tx.query(coll, &Query::new().eq("project", project.as_str()).limit(200))?;
                    if page.items.is_empty() {
                        break;
                    }
                    for t in page.items {
                        tx.delete(coll, &t.id)?;
                        removed += usize::from(coll == TASKS);
                    }
                }
            }
            Ok(json!({"removed": removed}))
        });
        b.op("tasks.member_left", |tx, i| {
            let project = text(&i, "project").to_string();
            let who = text(&i, "subject").to_string();
            let p = project_any(tx, &project, true)?;
            if check_assignee(tx, &project, &json!(who)).is_ok() {
                return Err(Error::reason(Category::Conflict, "tasks.still_member", "That person is still a member"));
            }
            let aud = audience(tx, &p);
            let page = tx.query(TASKS, &Query::new().eq("project", project.as_str()).eq("assignee", who.as_str()).limit(1000))?;
            let n = page.items.len();
            for t in page.items {
                let mut body = t.body.clone();
                body["assignee"] = Value::Null;
                let nd = tx.put(TASKS, &t.id, body, Expect::Rev(t.rev))?;
                tx.emit("tasks.updated", aud.clone(), json!({"project": project, "task": view(&nd), "changes": {"assignee": [who, null]}, "entity": entity(&nd)}))?;
            }
            Ok(json!({"unassigned": n}))
        });

        // Updates are appended, never edited: an agent says what happened without rewriting what was there.
        b.op("tasks.note", |tx, i| {
            let project = text(&i, "project").to_string();
            let p = project_of(tx, &project, true)?;
            let t = find(tx, &project, &i)?;
            add_note(tx, &p, &t, text(&i, "text"))
        });
        b.op("tasks.notes", |tx, i| {
            let project = text(&i, "project").to_string();
            project_of(tx, &project, false)?;
            let t = find(tx, &project, &i)?;
            let limit = i["limit"].as_u64().unwrap_or(100) as usize;
            let page = tx.query(NOTES, &Query::new().eq("task", t.id.as_str()).asc("seq").limit(limit))?;
            Ok(json!({"task": t.id, "notes": page.items.iter().map(|d| json!({"id": d.id, "text": d.body["text"], "by": d.body["by"], "at": d.body["at"]})).collect::<Vec<_>>()}))
        });
    }
}

fn notify_assigned(tx: &mut Tx, aud: Audience, d: &Doc) -> Result<()> {
    let Some(to) = d.body["assignee"].as_str() else { return Ok(()) };
    let project = text(&d.body, "project").to_string();
    let by = tx.who().subject.clone();
    tx.emit("tasks.assigned", aud, json!({"project": project, "task": d.id, "title": d.body["title"], "assignee": to, "by": by}))
}
