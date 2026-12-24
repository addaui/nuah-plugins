// SPDX-License-Identifier: Apache-2.0
//! One list of things that can be done, filled by any plugin; doing one checks its words first, runs once for a key, and is written down
//! for the person it was done for.
use nuah_actions::Actions;
use nuah_adapters::*;
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

/// A plugin that can do things: a note, and something that always fails.
#[derive(Clone, Default)]
struct Notes(Arc<Mutex<Vec<String>>>);
impl Plugin for Notes {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({
            "id": "@test/notes", "version": "1", "namespaces": ["notes"],
            "requires": {"extension_points": ["actions.action@^1"]},
            "permissions": {"notes.use": {"default": ["member"]}, "notes.wipe": {"default": ["admin"]}},
            "provides": [{"extension_point": "actions.action", "operations": ["notes.add", "notes.break", "notes.wipe"], "data": {"actions": [
                {"id": "notes.add", "operation": "notes.add", "title": "Add a note", "fields": [{"name": "text", "title": "Words", "type": "text", "required": true}, {"name": "loud", "title": "Loud", "type": "text"}], "fixed": {"by": "action"}},
                {"id": "notes.break", "operation": "notes.break", "title": "Break"},
                {"id": "notes.wipe", "operation": "notes.wipe", "title": "Wipe"},
                {"id": "notes.stolen", "operation": "other.secret", "title": "Not mine to offer"}]}}],
            "operations": {
                "notes.add": {"kind": "command", "permission": "notes.use", "input": {"type": "object"}},
                "notes.break": {"kind": "command", "permission": "notes.use"},
                "notes.wipe": {"kind": "command", "permission": "notes.wipe"}}
        }))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("actions.action", |_, _| Ok(json!({})));
        let kept = self.0.clone();
        b.op("notes.add", move |tx, i| {
            kept.lock().unwrap().push(format!("{}:{}:{}", tx.who().subject, i["text"].as_str().unwrap_or("?"), i["by"].as_str().unwrap_or("?")));
            Ok(json!({}))
        });
        b.op("notes.break", |_, _| Err(Error::invalid("x", "it broke")));
        b.op("notes.wipe", |_, _| Ok(json!({})));
    }
}
struct Other;
impl Plugin for Other {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/other", "version": "1", "namespaces": ["other"], "permissions": {"other.use": {"default": ["member"]}},
            "operations": {"other.secret": {"kind": "command", "permission": "other.use"}}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.op("other.secret", |_, _| Ok(json!({})));
    }
}

fn start() -> (Core, Notes) {
    let notes = Notes::default();
    let cat = Catalog(vec![Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyRoles), Arc::new(StdClock), Arc::new(StdIds), Arc::new(Actions), Arc::new(notes.clone()), Arc::new(Other)]);
    let mut p = Profile { name: "test".into(), enabled: cat.0.iter().map(|p| p.manifest().id).collect(), ..Default::default() };
    p.enabled.sort();
    p.grants.insert("@nuah/actions".into(), ["add", "break", "wipe"].map(|o| format!("call:@test/notes:notes.{o}")).to_vec());
    (Core::start(&Distribution { name: "test".into(), catalog: cat, profile: p }).unwrap_or_else(|e| panic!("{e:#?}")), notes)
}
fn who(n: &str) -> Identity {
    Identity::new(n, n, &["member"])
}
fn call(c: &Core, n: &str, op: &str, i: Value) -> Result<Value> {
    c.call_as(&who(n), op, i, None).map(|r| r.output)
}
fn reason(r: Result<Value>) -> String {
    let e = r.unwrap_err();
    e.reason.unwrap_or(e.key)
}
fn history(c: &Core, n: &str) -> Vec<Value> {
    call(c, n, "actions.history", json!({})).unwrap()["done"].as_array().unwrap().clone()
}

#[test]
fn the_list_holds_what_plugins_offer_and_this_person_may_do() {
    let (c, _) = start();
    let l = call(&c, "ada", "actions.list", json!({})).unwrap();
    let ids: Vec<&str> = l["actions"].as_array().unwrap().iter().map(|a| a["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["notes.add", "notes.break"], "not what she may not do, nor what a plugin offers of another");
    assert_eq!(l["actions"][0]["fields"][0]["name"], "text");
    assert_eq!(l["actions"][0]["plugin"], "@test/notes");
}

#[test]
fn doing_one_runs_it_as_the_person_with_its_fixed_words_and_writes_it_down() {
    let (c, notes) = start();
    let r = call(&c, "ada", "actions.run", json!({"action": "notes.add", "input": {"text": "milk"}, "from": "schedule", "from_id": "j1", "from_name": "Shopping"})).unwrap();
    assert_eq!(r["status"], "done");
    assert_eq!(*notes.0.lock().unwrap(), ["ada:milk:action"]);
    let h = history(&c, "ada");
    assert_eq!((h.len(), &h[0]["status"], &h[0]["title"], &h[0]["from_name"]), (1, &json!("done"), &json!("Add a note"), &json!("Shopping")));
    assert!(history(&c, "sam").is_empty(), "it is hers alone");
}

#[test]
fn what_it_was_not_asked_for_is_refused_and_a_fixed_word_stays() {
    let (c, notes) = start();
    let run = |input: Value| call(&c, "ada", "actions.run", json!({"action": "notes.add", "input": input}));
    assert_eq!(reason(run(json!({}))), "actions.missing");
    assert_eq!(reason(run(json!({"text": "  "}))), "actions.missing");
    assert_eq!(reason(run(json!({"text": "x", "by": "me"}))), "actions.unknown_field");
    assert_eq!(reason(call(&c, "ada", "actions.run", json!({"action": "notes.gone", "input": {}}))), "actions.gone");
    assert_eq!(reason(call(&c, "ada", "actions.run", json!({"action": "notes.wipe", "input": {}}))), "actions.gone");
    assert_eq!(reason(call(&c, "ada", "actions.check", json!({"action": "notes.add", "input": {}}))), "actions.missing");
    assert!(notes.0.lock().unwrap().is_empty() && history(&c, "ada").is_empty());
}

#[test]
fn the_same_key_is_done_once() {
    let (c, notes) = start();
    let run = |n: &str| call(&c, n, "actions.run", json!({"action": "notes.add", "input": {"text": "once"}, "key": "rule:1:7"})).unwrap();
    assert_eq!(run("ada")["status"], "done");
    assert_eq!(run("ada")["status"], "repeated");
    assert_eq!(run("sam")["status"], "done", "another person's key is another key");
    assert_eq!(notes.0.lock().unwrap().len(), 2);
}

#[test]
fn a_failure_is_an_answer_and_says_why() {
    let (c, _) = start();
    let r = call(&c, "ada", "actions.run", json!({"action": "notes.break", "input": {}})).unwrap();
    assert_eq!(r["status"], "failed");
    let h = history(&c, "ada");
    assert_eq!(h[0]["status"], "failed");
    assert!(h[0]["why"].as_str().unwrap().contains("it broke"), "{h:?}");
}

#[test]
fn one_that_was_left_out_is_written_down_too_and_the_list_of_one_thing_is_its_own() {
    let (c, _) = start();
    call(&c, "ada", "actions.note", json!({"action": "notes.add", "status": "skipped", "why": "too many", "from": "rule", "from_id": "r1"})).unwrap();
    call(&c, "ada", "actions.run", json!({"action": "notes.add", "input": {"text": "x"}, "from": "rule", "from_id": "r2"})).unwrap();
    let h = call(&c, "ada", "actions.history", json!({"from_id": "r1"})).unwrap();
    assert_eq!((h["done"].as_array().unwrap().len(), &h["done"][0]["status"]), (1, &json!("skipped")));
}

#[test]
fn only_the_newest_are_kept() {
    let (c, _) = start();
    for n in 0..230 {
        call(&c, "ada", "actions.note", json!({"action": "notes.add", "status": "skipped", "why": n.to_string()})).unwrap();
    }
    let all = call(&c, "ada", "actions.history", json!({"limit": 500})).unwrap();
    assert_eq!(all["done"].as_array().unwrap().len(), nuah_actions::KEEP);
}
