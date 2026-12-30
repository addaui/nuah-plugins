// SPDX-License-Identifier: Apache-2.0
//! What can be started now, and one worker at a time.
mod common;
use common::*;
use std::sync::atomic::Ordering::SeqCst;

const MINUTE: i64 = 60_000;

fn take(w: &World, n: i64, worker: &str) -> Value {
    w.call(&who("sam"), "tasks.claim", shop(n, json!({"worker": worker})))
}
fn ready(w: &World, more: Value) -> Vec<i64> {
    let mut i = json!({"project": "shop"});
    i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    w.call(&who("sam"), "tasks.ready", i)["tasks"].as_array().unwrap().iter().map(|t| t["number"].as_i64().unwrap()).collect()
}
fn of(claim: &Value, more: Value) -> Value {
    let mut i = json!({"project": "shop", "claim": claim["claim"]});
    i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    i
}
fn tries(w: &World, n: i64) -> Vec<(i64, String)> {
    w.call(&who("sam"), "tasks.claims", shop(n, json!({})))["claims"].as_array().unwrap().iter().map(|c| (c["try"].as_i64().unwrap(), c["how"].as_str().unwrap_or("").to_string())).collect()
}

#[test]
fn of_ten_who_ask_at_once_one_gets_the_task() {
    let w = World::new();
    let n = w.add("Import", json!({}));
    let got: Vec<Result<Value>> = std::thread::scope(|s| {
        let all: Vec<_> = (0..10)
            .map(|k| {
                let w = &w;
                s.spawn(move || w.core.call_as(&who("sam"), "tasks.claim", shop(n, json!({"worker": if k % 2 == 0 { "w1" } else { "w2" }})), Some(&format!("key-{k}"))).map(|r| r.output))
            })
            .collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    assert_eq!(got.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(got.iter().filter_map(|r| r.as_ref().err()).all(|e| e.reason.as_deref() == Some("tasks.taken")), "{got:?}");
    assert_eq!(tries(&w, n), [(1, "".to_string())]);
}

#[test]
fn the_same_request_twice_is_one_claim() {
    let w = World::new();
    let n = w.add("Import", json!({}));
    let go = || w.core.call_as(&who("sam"), "tasks.claim", shop(n, json!({"worker": "w1"})), Some("same")).unwrap().output;
    let (a, b) = (go(), go());
    assert_eq!((&a["claim"], &a["try"]), (&b["claim"], &json!(1)));
    assert_eq!(tries(&w, n).len(), 1);
}

#[test]
fn a_claim_runs_out_and_the_late_worker_changes_nothing() {
    let (w, sam) = (World::new(), who("sam"));
    let n = w.add("Import", json!({}));
    let one = take(&w, n, "w1");
    w.clock.advance(30 * MINUTE - 1);
    assert_eq!(w.why(&sam, "tasks.claim", shop(n, json!({"worker": "w2"}))), "tasks.taken");
    assert_eq!((ready(&w, json!({})), w.get(n)["now"]["taken"]["worker"].clone()), (vec![], json!("w1")));
    w.clock.advance(1);
    assert_eq!((ready(&w, json!({})), w.get(n)["now"].clone(), w.get(n)["status"].clone()), (vec![n], Value::Null, json!("doing")));
    assert_eq!(w.why(&sam, "tasks.claim.renew", of(&one, json!({}))), "tasks.claim_over");
    let two = take(&w, n, "w2");
    assert_eq!(two["try"], 2);
    let before = w.get(n);
    for op in ["tasks.claim.renew", "tasks.claim.release"] {
        assert_eq!(w.why(&sam, op, of(&one, json!({}))), "tasks.claim_over", "{op}");
    }
    assert_eq!(w.get(n), before);
    assert_eq!(tries(&w, n), [(2, "".to_string()), (1, "ran_out".to_string())]);
}

#[test]
fn renewing_does_not_make_an_open_edit_stale() {
    let (w, sam) = (World::new(), who("sam"));
    let n = w.add("Import", json!({}));
    let c = take(&w, n, "w1");
    let rev = w.get(n)["rev"].clone();
    w.clock.advance(20 * MINUTE);
    let r = w.call(&sam, "tasks.claim.renew", of(&c, json!({"minutes": 60})));
    assert_eq!(r["until"].as_i64().unwrap() - w.core.now(), 60 * MINUTE);
    w.clock.advance(59 * MINUTE);
    assert_eq!(w.get(n)["now"]["taken"]["until"], r["until"]);
    w.call(&sam, "tasks.update", shop(n, json!({"title": "Better", "expected_rev": rev})));
    assert_eq!(w.get(n)["now"]["taken"]["worker"], "w1");
}

#[test]
fn ready_leaves_out_what_cannot_be_started() {
    let (w, sam) = (World::new(), who("sam"));
    let id = |n: i64| w.get(n)["id"].clone();
    let done = w.add("Done", json!({"status": "done"}));
    let archived = w.add("Archived", json!({}));
    w.call(&sam, "tasks.update", shop(archived, json!({"archived": true})));
    let free = w.add("Free", json!({}));
    let waiting = w.add("Waiting", json!({"waits_for": [free]}));
    let taken = w.add("Taken", json!({}));
    take(&w, taken, "w1");
    let parent = w.add("Parent", json!({}));
    let sub = w.add("Sub", json!({"parent": id(parent)}));
    let person = w.add("A person's", json!({"assignee": "kim"}));
    let doing = w.add("Doing", json!({"status": "doing"}));
    let moved = w.add("Moved", json!({}));
    w.call(&sam, "tasks.move", shop(moved, json!({"status": "doing"})));
    assert_eq!(ready(&w, json!({})), [free, sub]);
    let why = |n: i64| {
        let e = w.ask(&sam, "tasks.claim", shop(n, json!({"worker": "w2"}))).unwrap_err();
        (e.reason.unwrap(), e.params["why"].as_str().unwrap_or("").to_string())
    };
    let not = |x: &str| ("tasks.not_ready".to_string(), x.to_string());
    assert_eq!((why(waiting).0, why(taken).0), ("tasks.waiting".into(), "tasks.taken".into()));
    assert_eq!((why(done), why(archived), why(parent), why(person), why(doing), why(moved)), (not("done"), not("archived"), not("subtasks"), not("person"), not("started"), not("started")));
    // a finished subtask, or an archived one, holds its parent up no more
    w.call(&sam, "tasks.move", shop(sub, json!({"status": "done"})));
    assert_eq!(ready(&w, json!({})), [free, parent]);
    assert_eq!(w.why(&sam, "tasks.claim", shop(free, json!({"worker": "w9"}))), "tasks.no_worker");
}

#[test]
fn a_task_of_a_worker_who_is_gone_is_not_handed_out() {
    let w = World::new();
    w.add("Theirs", json!({"worker": "w1"}));
    let free = w.add("Free", json!({}));
    w.now.no_workers.store(true, SeqCst);
    assert_eq!(ready(&w, json!({})), [free]);
}

#[test]
fn ready_puts_the_most_urgent_first() {
    let w = World::new();
    let plain = w.add("Plain", json!({}));
    let later = w.add("Later", json!({"due": "2027-03-01"}));
    let sooner = w.add("Sooner", json!({"due": "2027-02-01"}));
    let high = w.add("High", json!({"priority": 5}));
    let plain2 = w.add("Plain too", json!({}));
    assert_eq!(ready(&w, json!({})), [high, sooner, later, plain, plain2]);
    assert_eq!(ready(&w, json!({"limit": 2})), [high, sooner]);
}

#[test]
fn ready_for_one_worker_is_theirs_or_nobodys() {
    let (w, sam) = (World::new(), who("sam"));
    let (one, two, free) = (w.add("One", json!({"worker": "w1"})), w.add("Two", json!({"worker": "w2"})), w.add("Free", json!({})));
    assert_eq!((ready(&w, json!({"worker": "w1"})), ready(&w, json!({}))), (vec![one, free], vec![one, two, free]));
    let e = w.ask(&sam, "tasks.claim", shop(two, json!({"worker": "w1"}))).unwrap_err();
    assert_eq!((e.reason.as_deref(), &e.params["why"]), (Some("tasks.not_ready"), &json!("worker")));
}

#[test]
fn ready_fails_when_the_product_cannot_say_who_works() {
    let (w, sam) = (World::new(), who("sam"));
    w.add("Free", json!({}));
    assert_eq!(ready(&w, json!({})).len(), 1);
    w.now.broken.store(true, SeqCst);
    assert!(w.ask(&sam, "tasks.ready", json!({"project": "shop"})).is_err());
}

#[test]
fn a_claim_moves_the_task_and_giving_it_back_moves_it_back() {
    let (w, sam) = (World::new(), who("sam"));
    let n = w.add("Import", json!({}));
    let c = w.call(&sam, "tasks.claim", shop(n, json!({"worker": "w1", "ref": {"type": "runs.run", "id": "r1"}})));
    assert_eq!((&c["task"]["status"], &w.told_of("tasks.moved")[0]["status"]), (&json!("doing"), &json!("doing")));
    let t = w.call(&sam, "tasks.claim.release", of(&c, json!({"why": "No access"})));
    assert_eq!((&t["task"]["status"], &t["task"]["now"]), (&json!("todo"), &Value::Null));
    let all = w.call(&sam, "tasks.claims", shop(n, json!({})));
    let one = &all["claims"][0];
    assert_eq!((&one["how"], &one["said"], &one["ref"]["id"], &one["worker"]), (&json!("given_back"), &json!("No access"), &json!("r1"), &json!("w1")));
    assert_eq!(ready(&w, json!({})), [n]);
    let id = &t["task"]["id"];
    assert_eq!(w.told_of("tasks.claimed"), [json!({"project": "shop", "task": id, "claim": c["claim"]})]);
    assert_eq!(w.told_of("tasks.claim_ended"), [json!({"project": "shop", "task": id, "claim": c["claim"], "how": "given_back"})]);
}

#[test]
fn a_claim_is_only_reached_through_its_own_project() {
    let (w, kim) = (World::new(), who("kim"));
    let n = w.add("Import", json!({}));
    let c = take(&w, n, "w1");
    assert_eq!(w.why(&kim, "tasks.claim.release", json!({"project": "film", "claim": c["claim"]})), "NotFound");
    assert_eq!(w.why(&who("sam"), "tasks.claim.renew", json!({"project": "shop", "claim": "made-up"})), "NotFound");
}

#[test]
fn minutes_are_1_to_240() {
    let (w, sam) = (World::new(), who("sam"));
    let n = w.add("Import", json!({}));
    for m in [0, 241] {
        assert_eq!(w.why(&sam, "tasks.claim", shop(n, json!({"worker": "w1", "minutes": m}))), "Invalid");
    }
    let c = w.call(&sam, "tasks.claim", shop(n, json!({"worker": "w1", "minutes": 240})));
    assert_eq!(c["until"].as_i64().unwrap() - w.core.now(), 240 * MINUTE);
}

#[test]
fn tasks_are_found_by_how_they_stand_now() {
    let (w, sam) = (World::new(), who("sam"));
    let (a, b) = (w.add("A", json!({})), w.add("B", json!({})));
    let c = w.add("C", json!({"waits_for": [a]}));
    take(&w, b, "w1");
    let find = |now: &str| w.call(&sam, "tasks.query", json!({"project": "shop", "now": now, "compact": true}));
    let (waiting, taken) = (find("waiting"), find("taken"));
    assert_eq!((&waiting["total"], &waiting["tasks"][0]["n"], &waiting["tasks"][0]["now"]), (&json!(1), &json!(c), &json!("waiting")));
    assert_eq!((&taken["total"], &taken["tasks"][0]["n"], &taken["tasks"][0]["now"], &taken["tasks"][0]["by"]), (&json!(1), &json!(b), &json!("taken"), &json!("w1")));
    assert_eq!((w.get(c)["now"].clone(), w.get(a)["now"].clone()), (json!("waiting"), Value::Null));
}
