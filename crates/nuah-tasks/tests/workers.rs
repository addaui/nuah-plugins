// SPDX-License-Identifier: Apache-2.0
//! A task can be given to somebody without an account: a worker the product names.
mod common;
use common::*;
use std::sync::atomic::Ordering::SeqCst;

#[test]
fn a_task_is_given_to_a_worker_or_to_a_person_never_both() {
    let (w, sam) = (World::new(), who("sam"));
    let n = w.add("Import", json!({"worker": "w1"}));
    let t = w.get(n);
    assert_eq!((&t["worker"], &t["assignee"]), (&json!("w1"), &Value::Null));
    let t = w.call(&sam, "tasks.update", shop(n, json!({"assignee": "kim"})));
    assert_eq!((&t["worker"], &t["assignee"]), (&Value::Null, &json!("kim")));
    let t = w.call(&sam, "tasks.update", shop(n, json!({"worker": "w2"})));
    assert_eq!((&t["worker"], &t["assignee"]), (&json!("w2"), &Value::Null));
    assert_eq!(w.told_of("tasks.updated").last().unwrap()["changes"], json!({"worker": [null, "w2"], "assignee": ["kim", null]}));
    let t = w.call(&sam, "tasks.update", shop(n, json!({"worker": null, "assignee": "kim"})));
    assert_eq!((&t["worker"], &t["assignee"]), (&Value::Null, &json!("kim")));
    assert_eq!(w.why(&sam, "tasks.update", shop(n, json!({"worker": "w1", "assignee": "sam"}))), "Invalid");
    assert_eq!(w.why(&sam, "tasks.create", json!({"project": "shop", "title": "x", "worker": "w1", "assignee": "sam"})), "Invalid");
}

#[test]
fn a_worker_the_product_does_not_name_is_refused() {
    let (w, sam) = (World::new(), who("sam"));
    assert_eq!(w.why(&sam, "tasks.create", json!({"project": "shop", "title": "x", "worker": "w9"})), "tasks.no_worker");
    assert_eq!(w.why(&sam, "tasks.create", json!({"project": "quiet", "title": "x", "worker": "w1"})), "tasks.no_worker");
    let n = w.add("Import", json!({}));
    assert_eq!(w.why(&sam, "tasks.update", shop(n, json!({"worker": "w9"}))), "tasks.no_worker");
}

#[test]
fn a_worker_who_is_gone_stays_on_the_task() {
    let (w, sam) = (World::new(), who("sam"));
    let n = w.add("Import", json!({"worker": "w1"}));
    w.now.no_workers.store(true, SeqCst);
    assert_eq!(w.get(n)["worker"], "w1");
    assert_eq!(w.call(&sam, "tasks.list", json!({"project": "shop"}))["tasks"][0]["worker"], "w1");
    let t = w.call(&sam, "tasks.update", shop(n, json!({"title": "Import again", "worker": "w1"})));
    assert_eq!((&t["title"], &t["worker"]), (&json!("Import again"), &json!("w1")));
}

#[test]
fn tasks_are_found_by_their_worker() {
    let (w, sam) = (World::new(), who("sam"));
    w.add("One", json!({"worker": "w1"}));
    w.add("Two", json!({"worker": "w2"}));
    w.add("Three", json!({}));
    for op in ["tasks.list", "tasks.query"] {
        let got = w.call(&sam, op, json!({"project": "shop", "worker": "w1"}));
        assert_eq!(got["tasks"].as_array().unwrap().iter().map(|t| t["title"].clone()).collect::<Vec<_>>(), ["One"], "{op}");
    }
}

#[test]
fn what_it_takes_to_be_done_is_kept() {
    let (w, sam) = (World::new(), who("sam"));
    let long = "x".repeat(2000);
    let n = w.add("Import", json!({"done_when": long, "check": true}));
    let t = w.get(n);
    assert_eq!((&t["done_when"], &t["check"]), (&json!(long), &json!(true)));
    assert_eq!(w.why(&sam, "tasks.update", shop(n, json!({"done_when": "x".repeat(2001)}))), "Invalid");
    let t = w.call(&sam, "tasks.update", shop(n, json!({"done_when": null, "check": false})));
    assert_eq!((&t["done_when"], &t["check"]), (&Value::Null, &json!(false)));
}

#[test]
fn a_task_without_any_of_it_reads_as_before() {
    let (w, sam) = (World::new(), who("sam"));
    let n = w.add("Plain", json!({}));
    let t = w.call(&sam, "tasks.get", shop(n, json!({"compact": true})));
    assert_eq!(t, json!({"id": t["id"], "n": n, "title": "Plain", "status": "todo"}));
    let n = w.add("Given", json!({"worker": "w1", "check": true, "done_when": "It works"}));
    let t = w.call(&sam, "tasks.get", shop(n, json!({"compact": true})));
    assert_eq!(t, json!({"id": t["id"], "n": n, "title": "Given", "status": "todo", "worker": "w1", "check": true, "done_when": "It works"}));
}
