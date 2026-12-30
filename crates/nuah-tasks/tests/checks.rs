// SPDX-License-Identifier: Apache-2.0
//! Finishing, a check by somebody else, and the person who goes past everything.
mod common;
use common::*;

fn take(w: &World, n: i64, worker: &str) -> Value {
    w.call(&who("sam"), "tasks.claim", shop(n, json!({"worker": worker})))
}
fn finish(claim: &Value) -> Value {
    json!({"project": "shop", "claim": claim["claim"], "said": "It works now.", "links": [{"type": "docs.doc", "id": "d1"}]})
}
/// A task that needs a check, finished by w1.
fn finished(w: &World) -> i64 {
    let n = w.add("Import", json!({"check": true}));
    let c = take(w, n, "w1");
    w.call(&who("sam"), "tasks.claim.finish", finish(&c));
    n
}
fn notes(w: &World, n: i64) -> Vec<String> {
    w.call(&who("sam"), "tasks.notes", shop(n, json!({})))["notes"].as_array().unwrap().iter().map(|x| x["text"].as_str().unwrap().to_string()).collect()
}
fn ready(w: &World) -> Vec<Value> {
    w.call(&who("sam"), "tasks.ready", json!({"project": "shop"}))["tasks"].as_array().unwrap().iter().map(|t| t["number"].clone()).collect()
}
fn last_try(w: &World, n: i64) -> Value {
    w.call(&who("sam"), "tasks.claims", shop(n, json!({})))["claims"][0].clone()
}

#[test]
fn finishing_closes_the_task_and_keeps_what_was_said() {
    let (w, sam) = (World::new(), who("sam"));
    let n = w.add("Import", json!({"repeat": {"every": 1, "unit": "week"}}));
    let c = take(&w, n, "w1");
    let t = w.call(&sam, "tasks.claim.finish", finish(&c))["task"].clone();
    assert_eq!((&t["status"], &t["now"], t["completed_at"].is_i64()), (&json!("done"), &Value::Null, true));
    assert_eq!(notes(&w, n), ["It works now."]);
    assert_eq!((w.told_of("tasks.completed").len(), w.told_of("tasks.recurred").len()), (1, 1));
    let one = last_try(&w, n);
    assert_eq!((&one["how"], &one["said"], &one["links"][0]["id"]), (&json!("finished"), &json!("It works now."), &json!("d1")));
    assert_eq!(w.why(&sam, "tasks.claim.finish", finish(&c)), "tasks.claim_over");
}

#[test]
fn a_task_that_needs_a_check_waits_for_it() {
    let (w, sam) = (World::new(), who("sam"));
    let n = finished(&w);
    let t = w.get(n);
    assert_eq!((&t["status"], &t["now"]), (&json!("doing"), &json!({"to_check": {"worker": "w1", "try": 1}})));
    assert_eq!((ready(&w), notes(&w, n)), (vec![], vec!["It works now.".to_string()]));
    let found = w.call(&sam, "tasks.query", json!({"project": "shop", "now": "to_check", "compact": true}));
    assert_eq!((&found["total"], &found["tasks"][0]["now"], &found["tasks"][0]["by"]), (&json!(1), &json!("to_check"), &json!("w1")));
    assert_eq!(w.told_of("tasks.to_check"), [json!({"project": "shop", "task": t["id"], "try": 1})]);
    assert!(w.told_of("tasks.completed").is_empty());
    let e = w.ask(&sam, "tasks.claim", shop(n, json!({"worker": "w2"}))).unwrap_err();
    assert_eq!(e.params["why"], "to_check");
}

#[test]
fn nobody_checks_their_own_work() {
    let (w, agent) = (World::new(), not_by_hand("delegation:x"));
    let n = finished(&w);
    assert_eq!(w.why(&agent, "tasks.check", shop(n, json!({"try": 1, "ok": true, "worker": "w1"}))), "tasks.own_work");
    assert_eq!(w.why(&agent, "tasks.check", shop(n, json!({"try": 1, "ok": true, "worker": "w9"}))), "tasks.no_worker");
    let t = w.call(&agent, "tasks.check", shop(n, json!({"try": 1, "ok": true, "worker": "w2"})))["task"].clone();
    assert_eq!((&t["status"], &t["now"]), (&json!("done"), &Value::Null));
    assert_eq!(w.told_of("tasks.completed").len(), 1);
}

#[test]
fn a_check_is_for_exactly_what_was_finished() {
    let (w, sam) = (World::new(), who("sam"));
    for change in [json!({"title": "Other"}), json!({"text": "Other"}), json!({"done_when": "Other"})] {
        let n = finished(&w);
        w.call(&sam, "tasks.update", shop(n, change.clone()));
        assert_eq!(w.why(&sam, "tasks.check", shop(n, json!({"try": 1, "ok": true}))), "tasks.stale_revision", "{change}");
        // sending it back still works
        w.call(&sam, "tasks.check", shop(n, json!({"try": 1, "ok": false, "said": "Again"})));
    }
    let n = finished(&w);
    w.call(&sam, "tasks.update", shop(n, json!({"priority": 3})));
    assert_eq!(w.why(&sam, "tasks.check", shop(n, json!({"try": 2, "ok": true}))), "tasks.no_check");
    w.call(&sam, "tasks.check", shop(n, json!({"try": 1, "ok": true})));
    assert_eq!(w.why(&sam, "tasks.check", shop(n, json!({"try": 1, "ok": true}))), "tasks.no_check");
}

#[test]
fn not_good_needs_words_and_frees_the_task() {
    let (w, sam) = (World::new(), who("sam"));
    let n = finished(&w);
    for said in [json!({}), json!({"said": "  "})] {
        let mut i = shop(n, json!({"try": 1, "ok": false}));
        i.as_object_mut().unwrap().extend(said.as_object().unwrap().clone());
        assert_eq!(w.why(&sam, "tasks.check", i), "Invalid");
    }
    w.call(&sam, "tasks.check", shop(n, json!({"try": 1, "ok": false, "said": "Tests are missing."})));
    assert_eq!((ready(&w), notes(&w, n)), (vec![json!(n)], vec!["It works now.".to_string(), "Tests are missing.".to_string()]));
    assert_eq!(take(&w, n, "w2")["try"], 2);
}

#[test]
fn without_a_worker_only_the_persons_own_hand_checks() {
    let w = World::new();
    let n = finished(&w);
    for via in ["delegation:x", "key:x"] {
        assert_eq!(w.why(&not_by_hand(via), "tasks.check", shop(n, json!({"try": 1, "ok": true}))), "Denied");
    }
    w.call(&who("sam"), "tasks.check", shop(n, json!({"try": 1, "ok": true})));
}

#[test]
fn the_person_goes_past_everything_and_the_claim_ends() {
    let (w, sam) = (World::new(), who("sam"));
    let doings: [(&str, Value); 6] = [
        ("tasks.move", json!({"status": "todo"})),
        ("tasks.move", json!({"status": "done"})),
        ("tasks.update", json!({"status": "done"})),
        ("tasks.update", json!({"worker": "w2"})),
        ("tasks.update", json!({"assignee": "sam"})),
        ("tasks.update", json!({"archived": true})),
    ];
    for (op, change) in doings {
        let n = w.add("Import", json!({"check": true}));
        let c = take(&w, n, "w1");
        w.call(&sam, op, shop(n, change.clone()));
        assert_eq!((last_try(&w, n)["how"].clone(), w.get(n)["now"].clone()), (json!("taken_back"), Value::Null), "{change}");
        assert_eq!(w.why(&sam, "tasks.claim.finish", finish(&c)), "tasks.claim_over", "{change}");
    }
    let n = w.add("Gone", json!({}));
    let c = take(&w, n, "w1");
    w.call(&sam, "tasks.remove", shop(n, json!({})));
    assert_ne!(w.why(&sam, "tasks.claim.finish", finish(&c)), "Internal");
    assert_eq!(w.told_of("tasks.claim_ended").last().unwrap()["how"], "taken_back");
    // a waiting task and one that waits for a check
    let a = w.add("A", json!({}));
    let b = w.add("B", json!({"waits_for": [a]}));
    assert_eq!(w.call(&sam, "tasks.move", shop(b, json!({"status": "done"})))["status"], "done");
    let n = finished(&w);
    assert_eq!(w.call(&sam, "tasks.move", shop(n, json!({"status": "todo"})))["now"], Value::Null);
}

#[test]
fn sorting_a_column_or_better_words_end_no_claim() {
    let (w, sam) = (World::new(), who("sam"));
    let n = w.add("Import", json!({}));
    take(&w, n, "w1");
    w.call(&sam, "tasks.move", shop(n, json!({"status": "doing"})));
    w.call(&sam, "tasks.update", shop(n, json!({"title": "Import all", "worker": null})));
    assert_eq!(w.get(n)["now"]["taken"]["worker"], "w1");
}

#[test]
fn an_agent_or_a_key_is_refused_with_the_reason() {
    let w = World::new();
    for via in ["delegation:x", "key:x"] {
        let other = not_by_hand(via);
        let taken = w.add("Taken", json!({}));
        take(&w, taken, "w1");
        for (op, i) in [("tasks.move", json!({"status": "todo"})), ("tasks.update", json!({"status": "done"})), ("tasks.update", json!({"worker": "w2"})), ("tasks.update", json!({"assignee": "sam"})), ("tasks.update", json!({"archived": true})), ("tasks.remove", json!({}))] {
            assert_eq!(w.why(&other, op, shop(taken, i.clone())), "tasks.taken", "{op} {i}");
        }
        let free = w.add("Free", json!({}));
        let waiting = w.add("Waiting", json!({"waits_for": [free]}));
        for (op, status) in [("tasks.move", "doing"), ("tasks.move", "done"), ("tasks.update", "doing")] {
            assert_eq!(w.why(&other, op, shop(waiting, json!({"status": status}))), "tasks.waiting");
        }
        let checked = w.add("Checked", json!({"check": true}));
        w.call(&other, "tasks.move", shop(checked, json!({"status": "doing"})));
        assert_eq!(w.why(&other, "tasks.move", shop(checked, json!({"status": "done"}))), "tasks.needs_check");
        assert_eq!(w.why(&other, "tasks.update", shop(checked, json!({"status": "done"}))), "tasks.needs_check");
        assert_eq!(w.why(&other, "tasks.update", shop(checked, json!({"check": false}))), "tasks.needs_check");
        let to_check = finished(&w);
        assert_eq!(w.why(&other, "tasks.move", shop(to_check, json!({"status": "todo"}))), "tasks.needs_check");
        // words and notes are always welcome, and so is what nobody guards
        for n in [taken, waiting, to_check] {
            w.call(&other, "tasks.note", shop(n, json!({"text": "Hello"})));
            w.call(&other, "tasks.update", shop(n, json!({"title": "New"})));
        }
        w.call(&other, "tasks.move", shop(free, json!({"status": "done"})));
    }
    assert!(w.told_of("tasks.claim_ended").iter().all(|e| e["how"] == "finished"));
}

#[test]
fn the_person_and_the_worker_at_the_same_moment() {
    let (w, sam) = (World::new(), who("sam"));
    for round in 0..50 {
        let n = w.add("Import", json!({}));
        let c = take(&w, n, "w1");
        let (hand, worker) = std::thread::scope(|s| {
            let a = s.spawn(|| w.ask(&sam, "tasks.move", shop(n, json!({"status": "todo"}))));
            let b = s.spawn(|| w.ask(&sam, "tasks.claim.finish", finish(&c)));
            (a.join().unwrap(), b.join().unwrap())
        });
        let why = |r: &Result<Value>| r.as_ref().err().map(|e| e.reason.clone().unwrap_or(format!("{e:?}")));
        for r in [&hand, &worker] {
            assert!(why(r).is_none_or(|x| ["tasks.stale_revision", "tasks.claim_over"].contains(&x.as_str())), "round {round}: {r:?}");
        }
        assert!(hand.is_ok() || worker.is_ok());
        let (t, one) = (w.get(n), last_try(&w, n));
        assert_eq!((t["now"].clone(), t["status"] == "done"), (Value::Null, t["completed_at"].is_i64()));
        assert_eq!((notes(&w, n).len(), one["how"].clone()), if worker.is_ok() { (1, json!("finished")) } else { (0, json!("taken_back")) }, "round {round}");
    }
}

#[test]
fn a_task_changed_since_it_was_finished_says_so() {
    let w = World::new();
    let n = finished(&w);
    assert_eq!(w.get(n)["now"], json!({"to_check": {"worker": "w1", "try": 1}}));
    w.call(&who("sam"), "tasks.update", shop(n, json!({"title": "Import it all"})));
    assert_eq!(w.get(n)["now"], json!({"to_check": {"worker": "w1", "try": 1, "changed": true}}));
}

#[test]
fn a_move_by_an_old_page_undoes_nothing() {
    let (w, sam) = (World::new(), who("sam"));
    for check in [false, true] {
        let n = w.add("Import", json!({"check": check}));
        let c = take(&w, n, "w1");
        let seen = w.get(n)["rev"].clone();
        w.call(&sam, "tasks.claim.renew", json!({"project": "shop", "claim": c["claim"]}));
        assert_eq!(w.get(n)["rev"], seen, "renewing changes nothing of the task");
        w.call(&sam, "tasks.claim.finish", finish(&c));
        let after = w.get(n);
        assert_eq!(w.why(&sam, "tasks.move", shop(n, json!({"status": "todo", "expected_rev": seen}))), "tasks.stale_revision");
        assert_eq!(w.get(n), after);
        w.call(&sam, "tasks.move", shop(n, json!({"status": "todo", "expected_rev": after["rev"]})));
    }
}

#[test]
fn a_page_and_a_worker_at_the_same_moment_never_both_win() {
    let (w, sam) = (World::new(), who("sam"));
    for round in 0..50 {
        let n = w.add("Import", json!({}));
        let c = take(&w, n, "w1");
        let seen = w.get(n)["rev"].clone();
        let (hand, worker) = std::thread::scope(|s| {
            let a = s.spawn(|| w.ask(&sam, "tasks.move", shop(n, json!({"status": "todo", "expected_rev": seen}))));
            let b = s.spawn(|| w.ask(&sam, "tasks.claim.finish", finish(&c)));
            (a.join().unwrap(), b.join().unwrap())
        });
        assert!(hand.is_ok() != worker.is_ok(), "round {round}: {hand:?} {worker:?}");
    }
}

#[test]
fn a_key_never_passes_a_check_whoever_it_names() {
    let w = World::new();
    let n = finished(&w);
    let key = not_by_hand("key:k1");
    for more in [json!({}), json!({"worker": "w2"})] {
        let mut i = json!({"try": 1, "ok": true});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        assert_eq!(w.ask(&key, "tasks.check", shop(n, i)).unwrap_err().category, Category::Denied);
    }
    assert!(w.get(n)["now"]["to_check"].is_object());
    w.call(&not_by_hand("delegation:d1"), "tasks.check", shop(n, json!({"try": 1, "ok": true, "worker": "w2"})));
    assert_eq!(w.get(n)["status"], "done");
}
