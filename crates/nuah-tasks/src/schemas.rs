// SPDX-License-Identifier: Apache-2.0
//! The shapes of what the tasks operations return, as JSON Schema (moved from Madar, ADR 0059 there). The Core checks every output
//! and the typed client the Face uses is generated from them (ADR 0059), so a result is described once, here.
//! Fields a result always has are `required`; a field that may be absent is not; extra fields are allowed so a plugin
//! can add one without breaking a Face.

use serde_json::{json, Value};

fn nullable(t: &str) -> Value {
    json!({"type": [t, "null"]})
}
fn list(of: Value) -> Value {
    json!({"type": "array", "items": of})
}
fn obj(required: &[&str], props: Value) -> Value {
    json!({"type": "object", "required": required, "properties": props})
}

const STR: &str = "string";
fn s() -> Value {
    json!({"type": "string"})
}
fn int() -> Value {
    json!({"type": "integer"})
}
fn num() -> Value {
    json!({"type": "number"})
}
fn boolean() -> Value {
    json!({"type": "boolean"})
}
fn strings() -> Value {
    list(s())
}

pub fn task() -> Value {
    obj(
        &["id", "rev", "project", "title", "status", "priority", "labels", "archived"],
        json!({
            "id": s(), "rev": int(), "project": s(), "number": nullable("integer"), "title": s(), "status": s(), "priority": int(), "band": s(),
            "due": nullable(STR), "assignee": nullable(STR), "labels": strings(), "parent": nullable(STR), "position": num(), "archived": boolean(),
            "created_by": s(), "created_at": int(), "completed_at": nullable("integer"), "can": strings(),
            "repeat": {"type": ["object", "null"], "properties": {"every": int(), "unit": s()}},
            "description": {"type": ["object", "null"]}, "custom": {"type": "object"},
            "worker": nullable(STR), "done_when": nullable(STR), "check": boolean(), "open_waits": list(int()), "now": {"type": ["string", "object", "null"]},
            "waits_for": list(obj(&["id", "number", "title", "done", "archived"], json!({"id": s(), "number": int(), "title": s(), "done": boolean(), "archived": boolean()}))),
        }),
    )
}

/// A task as `tasks.my` shows it: with the project it belongs to and the bucket it falls in.
pub fn my_task() -> Value {
    let mut t = task();
    t["properties"]["project_name"] = s();
    t["properties"]["bucket"] = s();
    t
}

pub fn my_tasks() -> Value {
    obj(&["tasks", "today"], json!({"tasks": list(my_task()), "today": s()}))
}

pub fn focus() -> Value {
    obj(&["start", "also", "today"], json!({"start": list(my_task()), "also": list(my_task()), "open": int(), "today": s()}))
}

pub fn stats() -> Value {
    let counts = json!({"type": "object", "additionalProperties": int()});
    obj(
        &["total", "open", "done", "overdue", "by_status", "by_band", "completed_per_day"],
        json!({
            "total": int(), "open": int(), "done": int(), "overdue": int(), "today": s(), "by_status": counts, "by_band": counts,
            "completed_per_day": list(obj(&["date", "n"], json!({"date": s(), "n": int()}))),
        }),
    )
}

pub fn label() -> Value {
    obj(&["id", "name"], json!({"id": s(), "name": s(), "color": s()}))
}

pub fn labels() -> Value {
    obj(&["labels"], json!({"labels": list(label())}))
}

