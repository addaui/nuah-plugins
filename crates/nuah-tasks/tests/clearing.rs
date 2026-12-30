// SPDX-License-Identifier: Apache-2.0
//! What a task leaves behind when it goes, repeats or is told of.
mod common;
use common::*;
use std::sync::atomic::Ordering::SeqCst;

fn take(w: &World, n: i64) -> Value {
    w.call(&who("sam"), "tasks.claim", shop(n, json!({"worker": "w1"})))
}

#[test]
fn deleting_a_task_takes_its_waits_and_claims_with_it() {
    let (w, sam) = (World::new(), who("sam"));
    let first = w.add("First", json!({}));
    let p = w.add("Parent", json!({"waits_for": [first]}));
    let other = w.add("Other", json!({}));
    let sub = w.add("Sub", json!({"parent": w.get(p)["id"], "waits_for": [other]}));
    let after = w.add("After", json!({"waits_for": [sub]}));
    take(&w, first);
    w.call(&sam, "tasks.move", shop(first, json!({"status": "done"})));
    w.call(&sam, "tasks.move", shop(other, json!({"status": "done"})));
    take(&w, sub);
    assert_eq!((w.kept("tasks.waits"), w.kept("tasks.claims")), (3, 2));
    w.call(&sam, "tasks.remove", shop(p, json!({})));
    assert_eq!((w.kept("tasks.waits"), w.kept("tasks.claims")), (0, 1));
    assert_eq!(w.call(&sam, "tasks.ready", json!({"project": "shop"}))["tasks"][0]["number"], after);
}

#[test]
fn a_gone_project_leaves_no_wait_and_no_claim() {
    let (w, sam) = (World::new(), who("sam"));
    let a = w.add("A", json!({}));
    w.add("B", json!({"waits_for": [a]}));
    take(&w, a);
    w.now.gone.store(true, SeqCst);
    assert_eq!(w.call(&sam, "tasks.project_gone", json!({"project": "shop"}))["removed"], 2);
    for c in ["tasks.tasks", "tasks.notes", "tasks.waits", "tasks.claims"] {
        assert_eq!(w.kept(c), 0, "{c}");
    }
}

#[test]
fn the_next_copy_of_a_repeated_task_starts_clean() {
    let (w, sam) = (World::new(), who("sam"));
    let a = w.add("A", json!({}));
    let n = w.add("Weekly", json!({"worker": "w1", "check": true, "done_when": "It is sent", "repeat": {"every": 1, "unit": "week"}, "waits_for": [a]}));
    w.call(&sam, "tasks.move", shop(a, json!({"status": "done"})));
    let c = take(&w, n);
    w.call(&sam, "tasks.claim.finish", json!({"project": "shop", "claim": c["claim"], "said": "Sent."}));
    w.call(&sam, "tasks.check", shop(n, json!({"try": 1, "ok": true})));
    let next = w.get(n + 1);
    assert_eq!((&next["title"], &next["worker"], &next["done_when"], &next["check"], &next["status"]), (&json!("Weekly"), &json!("w1"), &json!("It is sent"), &json!(true), &json!("todo")));
    assert_eq!((&next["waits_for"], &next["now"]), (&json!([]), &Value::Null));
    assert_eq!(take(&w, n + 1)["try"], 1);
}

#[test]
fn new_events_give_away_no_words() {
    let (w, sam) = (World::new(), who("sam"));
    let n = w.add("SECRET title", json!({"check": true, "done_when": "SECRET end"}));
    let c = take(&w, n);
    w.call(&sam, "tasks.claim.finish", json!({"project": "shop", "claim": c["claim"], "said": "SECRET words"}));
    for kind in ["tasks.claimed", "tasks.claim_ended", "tasks.to_check"] {
        let told = w.told_of(kind);
        assert_eq!(told.len(), 1, "{kind}");
        assert!(!told[0].to_string().contains("SECRET"), "{told:?}");
    }
}
