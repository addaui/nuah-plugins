// SPDX-License-Identifier: Apache-2.0
//! A task can wait for others of its project, never in a circle.
mod common;
use common::*;

fn id(w: &World, n: i64) -> Value {
    w.get(n)["id"].clone()
}
fn wait(w: &World, n: i64, on: &[i64]) -> Value {
    w.call(&who("sam"), "tasks.update", shop(n, json!({"waits_for": on})))
}
/// Why a task may not wait for these.
#[track_caller]
fn bad(w: &World, n: i64, on: Value) -> String {
    let e = w.ask(&who("sam"), "tasks.update", shop(n, json!({"waits_for": on}))).unwrap_err();
    assert_eq!(e.reason.as_deref(), Some("tasks.bad_wait"), "{e:?}");
    e.params["why"].as_str().unwrap().to_string()
}
fn to(w: &World, n: i64, status: &str) {
    w.call(&who("sam"), "tasks.move", shop(n, json!({"status": status})));
}

#[test]
fn a_task_waits_until_the_others_are_done() {
    let (w, sam) = (World::new(), who("sam"));
    let a = w.add("A", json!({}));
    let b = w.add("B", json!({"waits_for": [a]}));
    let short = |w: &World| w.call(&sam, "tasks.get", shop(b, json!({"compact": true})))["waits_for"].clone();
    assert_eq!(w.get(b)["waits_for"], json!([{"id": id(&w, a), "number": a, "title": "A", "done": false, "archived": false}]));
    assert_eq!((short(&w), w.get(b)["open_waits"].clone()), (json!([a]), json!([a])));
    to(&w, a, "done");
    assert_eq!((short(&w), w.get(b)["open_waits"].clone(), w.get(b)["waits_for"][0]["done"].clone()), (Value::Null, json!([]), json!(true)));
    to(&w, a, "todo");
    assert_eq!(short(&w), json!([a]));
    // the list says the same, and an id does as well as a number
    let list = w.call(&sam, "tasks.list", json!({"project": "shop", "compact": true}));
    assert_eq!(list["tasks"][1]["waits_for"], json!([a]));
    let t = w.call(&sam, "tasks.update", shop(b, json!({"waits_for": []})));
    assert_eq!(t["waits_for"], json!([]));
    let t = w.call(&sam, "tasks.update", shop(b, json!({"waits_for": [id(&w, a), a]})));
    assert_eq!(t["waits_for"].as_array().unwrap().len(), 1);
}

#[test]
fn what_cannot_be_waited_for_is_refused() {
    let (w, sam, kim) = (World::new(), who("sam"), who("kim"));
    let (a, b, c) = (w.add("A", json!({})), w.add("B", json!({})), w.add("C", json!({})));
    assert_eq!(bad(&w, a, json!([a])), "self");
    wait(&w, a, &[b]);
    assert_eq!(bad(&w, b, json!([a])), "circle");
    wait(&w, b, &[c]);
    assert_eq!(bad(&w, c, json!([a])), "circle");
    let sub = w.add("Sub", json!({"parent": id(&w, a)}));
    assert_eq!((bad(&w, sub, json!([a])), bad(&w, a, json!([sub]))), ("family".into(), "family".into()));
    let old = w.add("Old", json!({}));
    w.call(&sam, "tasks.update", shop(old, json!({"archived": true})));
    assert_eq!(bad(&w, c, json!([old])), "archived");
    let film = w.call(&kim, "tasks.create", json!({"project": "film", "title": "F"}));
    assert_eq!((bad(&w, c, json!([film["id"]])), bad(&w, c, json!(["made-up"])), bad(&w, c, json!([99]))), ("none".into(), "none".into(), "none".into()));
    // nothing of it was kept
    assert_eq!(w.get(c)["waits_for"], json!([]));
}

#[test]
fn a_circle_through_a_parent_is_refused() {
    let w = World::new();
    let p = w.add("P", json!({}));
    let sub = w.add("Sub", json!({"parent": id(&w, p)}));
    let x = w.add("X", json!({"waits_for": [sub]}));
    assert_eq!(bad(&w, p, json!([x])), "circle");
    // and the other way round: X waits for P, so nothing under P can wait for X
    let y = w.add("Y", json!({"waits_for": [p]}));
    assert_eq!(bad(&w, sub, json!([y])), "circle");
}

#[test]
fn a_subtask_waits_for_what_its_parent_waits_for() {
    let (w, sam) = (World::new(), who("sam"));
    let (a, p) = (w.add("A", json!({})), w.add("P", json!({})));
    let sub = w.add("Sub", json!({"parent": id(&w, p)}));
    wait(&w, p, &[a]);
    let t = w.get(sub);
    assert_eq!((&t["waits_for"], &t["open_waits"]), (&json!([]), &json!([a])));
    assert_eq!(w.call(&sam, "tasks.get", shop(sub, json!({"compact": true})))["waits_for"], json!([a]));
}

#[test]
fn twenty_are_kept_and_one_more_is_refused() {
    let (w, sam) = (World::new(), who("sam"));
    let all: Vec<i64> = (0..21).map(|n| w.add(&format!("T{n}"), json!({}))).collect();
    let me = w.add("Me", json!({}));
    wait(&w, me, &all[..20]);
    assert_eq!(w.why(&sam, "tasks.update", shop(me, json!({"waits_for": all, "title": "Changed"}))), "tasks.many_waits");
    let t = w.get(me);
    assert_eq!((t["waits_for"].as_array().unwrap().len(), &t["title"]), (20, &json!("Me")));
}

#[test]
fn an_archived_unfinished_task_still_blocks_and_a_deleted_one_does_not() {
    let (w, sam) = (World::new(), who("sam"));
    let (a, b) = (w.add("A", json!({})), w.add("B", json!({})));
    let c = w.add("C", json!({"waits_for": [a, b]}));
    w.call(&sam, "tasks.update", shop(a, json!({"archived": true})));
    w.call(&sam, "tasks.remove", shop(b, json!({})));
    let t = w.get(c);
    assert_eq!((&t["open_waits"], &t["waits_for"][0]["archived"], t["waits_for"].as_array().unwrap().len()), (&json!([a]), &json!(true), 1));
    // what it waits for already may stay in the list when more is added
    let d = w.add("D", json!({}));
    assert_eq!(wait(&w, c, &[a, d])["open_waits"], json!([a, d]));
}

#[test]
fn a_chain_of_500_opens_and_closing_it_is_a_circle() {
    let (w, sam) = (World::new(), who("sam"));
    let mut all = vec![w.add("T0", json!({}))];
    for n in 1..500 {
        all.push(w.add(&format!("T{n}"), json!({"waits_for": [all[n - 1]]})));
    }
    let list = w.call(&sam, "tasks.list", json!({"project": "shop", "limit": 500}));
    assert_eq!(list["tasks"].as_array().unwrap().iter().filter(|t| t["open_waits"].as_array().unwrap().len() == 1).count(), 499);
    assert_eq!(bad(&w, all[0], json!([all[499]])), "circle");
}

#[test]
fn a_plain_task_has_no_waits_in_its_compact_line() {
    let (w, sam) = (World::new(), who("sam"));
    let n = w.add("Plain", json!({}));
    let t = w.call(&sam, "tasks.get", shop(n, json!({"compact": true})));
    assert_eq!(t, json!({"id": t["id"], "n": n, "title": "Plain", "status": "todo"}));
}

#[test]
fn a_change_of_waits_is_a_change_of_the_task() {
    let (w, sam) = (World::new(), who("sam"));
    let (a, b) = (w.add("A", json!({})), w.add("B", json!({})));
    let rev = w.get(b)["rev"].clone();
    wait(&w, b, &[a]);
    assert_eq!(w.why(&sam, "tasks.update", shop(b, json!({"title": "x", "expected_rev": rev}))), "tasks.stale_revision");
    assert_eq!(w.told_of("tasks.updated")[0]["changes"], json!({"waits_for": [[], [a]]}));
    let rev = w.get(b)["rev"].clone();
    assert_eq!(wait(&w, b, &[a])["rev"], rev);
}
