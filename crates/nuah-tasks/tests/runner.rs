// SPDX-License-Identifier: Apache-2.0
//! What a program that hands out tasks by itself leans on: no way around a wait or a check, and whose words a task holds.
mod common;
use common::*;

fn agent() -> Identity {
    not_by_hand("delegation:x")
}
fn to_check(w: &World) -> i64 {
    let n = w.add("Import", json!({"check": true}));
    let c = w.call(&who("sam"), "tasks.claim", shop(n, json!({"worker": "w1"})));
    w.call(&who("sam"), "tasks.claim.finish", json!({"project": "shop", "claim": c["claim"], "said": "Done."}));
    n
}
fn ready(w: &World) -> Vec<i64> {
    w.call(&who("sam"), "tasks.ready", json!({"project": "shop"}))["tasks"].as_array().unwrap().iter().filter_map(|t| t["number"].as_i64()).collect()
}

#[test]
fn a_wait_cannot_be_dropped_and_passed_in_one_call() {
    let w = World::new();
    let first = w.add("First", json!({}));
    let n = w.add("Second", json!({"waits_for": [first]}));
    for status in ["doing", "done"] {
        assert_eq!(w.why(&agent(), "tasks.update", shop(n, json!({"waits_for": [], "status": status}))), "tasks.waiting", "{status}");
    }
    assert_eq!(w.get(n)["open_waits"], json!([first]), "nothing of the refused call is kept");
    w.call(&who("sam"), "tasks.update", shop(n, json!({"waits_for": [], "status": "done"})));
    assert_eq!(w.get(n)["status"], "done");
}

#[test]
fn a_new_task_cannot_be_born_past_its_check_or_its_waits() {
    let w = World::new();
    let first = w.add("First", json!({}));
    let new = |more: Value| {
        let mut i = json!({"project": "shop", "title": "New"});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        i
    };
    assert_eq!(w.why(&agent(), "tasks.create", new(json!({"status": "done", "check": true}))), "tasks.needs_check");
    assert_eq!(w.why(&agent(), "tasks.create", new(json!({"status": "doing", "waits_for": [first]}))), "tasks.waiting");
    w.call(&agent(), "tasks.create", new(json!({"status": "done"})));
    w.call(&agent(), "tasks.create", new(json!({"check": true, "waits_for": [first]})));
    w.call(&who("sam"), "tasks.create", new(json!({"status": "done", "check": true, "waits_for": [first]})));
}

#[test]
fn what_waits_for_a_check_is_not_put_away_by_an_agent() {
    let w = World::new();
    let n = to_check(&w);
    assert_eq!(w.why(&agent(), "tasks.update", shop(n, json!({"archived": true}))), "tasks.needs_check");
    assert_eq!(w.why(&agent(), "tasks.remove", shop(n, json!({}))), "tasks.needs_check");
    w.call(&who("sam"), "tasks.update", shop(n, json!({"archived": true})));
    let n = to_check(&w);
    w.call(&who("sam"), "tasks.remove", shop(n, json!({})));
}

#[test]
fn a_subtask_of_an_archived_task_is_not_handed_out() {
    let w = World::new();
    let top = w.add("Top", json!({}));
    let n = w.add("Sub", json!({"parent": w.get(top)["id"]}));
    assert_eq!(ready(&w), [n]);
    w.call(&who("sam"), "tasks.update", shop(top, json!({"archived": true})));
    assert!(ready(&w).is_empty());
    let e = w.ask(&agent(), "tasks.claim", shop(n, json!({"worker": "w1"}))).unwrap_err();
    assert_eq!((e.reason.as_deref(), &e.params["why"]), (Some("tasks.not_ready"), &json!("archived")));
}

#[test]
fn a_task_whose_claim_ran_out_does_not_look_like_work_somebody_does() {
    let w = World::new();
    let n = w.add("Import", json!({}));
    let c = w.call(&who("sam"), "tasks.claim", shop(n, json!({"worker": "w1", "minutes": 5})));
    let line = || w.call(&agent(), "tasks.get", shop(n, json!({"compact": true})));
    assert_eq!(line()["now"], "taken");
    assert!(c["until"].is_i64());
    w.clock.advance(5 * 60_000);
    assert_eq!((line()["now"].clone(), line().get("by").cloned(), w.get(n)["now"].clone()), (json!("ran_out"), None, Value::Null));
    // what somebody set to doing themselves stays that
    let own = w.add("Mine", json!({"status": "doing"}));
    assert_eq!(w.call(&agent(), "tasks.get", shop(own, json!({"compact": true}))).get("now"), None);
    assert_eq!(w.call(&agent(), "tasks.claim", shop(n, json!({"worker": "w2"})))["try"], 2);
}

#[test]
fn a_task_says_whether_the_person_wrote_its_words_last() {
    let w = World::new();
    let n = w.add("Import", json!({}));
    let by = || w.get(n)["words_by"].clone();
    assert_eq!(by(), "hand");
    for change in [json!({"title": "A"}), json!({"text": "B"}), json!({"done_when": "C"})] {
        w.call(&agent(), "tasks.update", shop(n, change));
        assert_eq!(by(), "other");
        w.call(&agent(), "tasks.move", shop(n, json!({"status": "doing"})));
        w.call(&who("sam"), "tasks.update", shop(n, json!({"priority": 2, "status": "todo"})));
        assert_eq!(by(), "other", "only words count");
        w.call(&who("sam"), "tasks.update", shop(n, json!({"title": format!("{} again", w.get(n)["title"])})));
        assert_eq!(by(), "hand");
        w.call(&agent(), "tasks.update", shop(n, json!({"priority": 0})));
        assert_eq!(by(), "hand");
    }
    let theirs = w.call(&agent(), "tasks.create", json!({"project": "shop", "title": "New"}));
    assert_eq!(theirs["words_by"], "other");
}
