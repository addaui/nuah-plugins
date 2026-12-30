// SPDX-License-Identifier: Apache-2.0
//! What a yes covers, and what can be brought back.
mod common;
use common::*;
use nuah_kernel::*;
use serde_json::{json, Value};

const MINUTE: i64 = 60_000;

fn agent() -> Identity {
    let [a, ..] = others();
    a
}
fn versions(w: &World, d: &Value) -> Vec<i64> {
    w.call(&who("sam"), "docs.versions", doc(d, json!({})))["versions"].as_array().unwrap().iter().map(|v| v["version"].as_i64().unwrap()).collect()
}
fn points(w: &World, d: &Value) -> Vec<Value> {
    w.call(&who("sam"), "docs.points", doc(d, json!({})))["points"].as_array().unwrap().clone()
}
/// Another text for the only block of a document.
fn says(w: &World, me: &Identity, d: &Value, text: &str) -> Value {
    let got = w.call(me, "docs.get", doc(d, json!({"blocks": true, "draft": d["draft"]})));
    let id = &ids(&got)[0];
    w.call(me, "docs.edit", doc(d, json!({"changes": [{"op": "replace", "id": id, "rev": got["touched"][id], "text": text}]})))
}
fn write(w: &World, me: &Identity, d: &Value, text: &str) -> Value {
    let rev = w.call(me, "docs.get", doc(d, json!({})))["rev"].clone();
    w.call(me, "docs.write", doc(d, json!({"base": rev, "text": text})))
}

#[test]
fn the_yes_is_for_these_words_and_pictures() {
    let (w, sam) = (World::new(), who("sam"));
    let d = w.decision(&sam, "Plan", "One.");
    let old = w.yes(&d, 1);
    says(&w, &agent(), &d, "Two.");
    let (mut right, mut late) = (w.yes(&d, 2), old.clone());
    for wrong in [old.clone(), w.yes(&d, 1), { late["rev"] = json!(2); late }] {
        assert_eq!(w.why(&sam, "docs.approve", wrong), "docs.stale");
    }
    assert_eq!(w.why(&sam, "docs.approve", doc(&d, json!({"rev": 2}))), "Invalid", "a yes names what it is for");
    w.call(&sam, "docs.approve", right.clone());
    let kept = &w.stored("docs.versions")[0].1;
    assert_eq!((&kept["digest"], &kept["rev"], &kept["approved_by"], &kept["auto"]), (&right["digest"].take(), &json!(2), &json!("sam"), &json!(false)));
}

#[test]
fn a_link_to_a_task_does_not_undo_the_reading() {
    let (w, sam) = (World::new(), who("sam"));
    let d = w.decision(&sam, "Plan", "One.");
    let yes = w.yes(&d, 1);
    w.call(&agent(), "docs.link", doc(&d, json!({"add": [{"type": "tasks.task", "id": "t1"}]})));
    assert_eq!(w.yes(&d, 1), yes);
    w.call(&sam, "docs.approve", yes);
}

#[test]
fn no_agent_key_or_plugin_approves() {
    let w = World::new();
    let d = w.decision(&who("sam"), "Plan", "One.");
    for me in others() {
        assert_eq!(w.why(&me, "docs.approve", w.yes(&d, 1)), "docs.only_person");
    }
}

#[test]
fn a_note_written_all_day_has_few_versions() {
    let (w, sam) = (World::new(), who("sam"));
    let d = w.note(&sam, "Day", "0");
    for n in 1..=300 {
        w.2.advance(MINUTE);
        says(&w, &sam, &d, &format!("Line {n}"));
    }
    assert_eq!(versions(&w, &d), [1]);
    assert_eq!(w.call(&sam, "docs.get", doc(&d, json!({})))["text"], "Line 300");
    let row = w.call(&sam, "docs.settle", doc(&d, json!({})));
    assert_eq!((&row["current"], &row["rev"]), (&json!(2), &json!(301)), "nobody has to read again");
    w.call(&sam, "docs.settle", doc(&d, json!({})));
    assert_eq!(versions(&w, &d), [2, 1]);
    // written and taken back is no change
    says(&w, &sam, &d, "x");
    says(&w, &sam, &d, "Line 300");
    w.call(&sam, "docs.settle", doc(&d, json!({})));
    assert_eq!(versions(&w, &d), [2, 1]);
    // a draft has nothing to settle
    let plan = w.decision(&sam, "Plan", "One.");
    assert_eq!(w.call(&sam, "docs.settle", doc(&plan, json!({})))["current"], Value::Null);
}

#[test]
fn a_pause_of_ten_minutes_keeps_the_state_before_it() {
    let (w, sam) = (World::new(), who("sam"));
    let written = |d: Value| {
        says(&w, &sam, &d, "b");
        w.2.advance(9 * MINUTE);
        says(&w, &sam, &d, "c");
        w.2.advance(11 * MINUTE);
        says(&w, &sam, &d, "d");
        d
    };
    let (note, plan) = (written(w.note(&sam, "Note", "a")), written(w.decision(&sam, "Plan", "a")));
    assert_eq!(versions(&w, &note), [2, 1]);
    assert_eq!(w.call(&sam, "docs.get", doc(&note, json!({"version": 2})))["text"], "c");
    let kept = points(&w, &plan);
    assert_eq!((kept.len(), &kept[0]["reason"], &kept[0]["by"], &kept[0]["title"]), (1, &json!("pause"), &json!("sam"), &json!("Plan")));
    let whole = w.call(&sam, "docs.point", doc(&plan, json!({"point": kept[0]["id"]})));
    assert_eq!((&whole["text"], &whole["why"], whole["body"]["blocks"].as_array().unwrap().len()), (&json!("c"), &json!("because"), 1));
    assert_eq!(w.why(&sam, "docs.point", doc(&note, json!({"point": kept[0]["id"]}))), "docs.no_point", "a point of another document is not there");
}

#[test]
fn agents_cannot_push_out_what_the_person_wrote() {
    let (w, sam) = (World::new(), who("sam"));
    let (note, plan) = (w.note(&sam, "Note", "first"), w.decision(&sam, "Plan", "first"));
    for d in [&note, &plan] {
        says(&w, &sam, d, "Mine.");
        for n in 0..60 {
            write(&w, &agent(), d, &format!("Agent {n}"));
        }
    }
    let kept = points(&w, &plan);
    assert_eq!(kept.len(), 20);
    let mine = kept.iter().find(|p| p["by_agent"] == false).expect("the person's words are gone");
    assert_eq!(mine["reason"], "writer");
    assert_eq!(w.call(&sam, "docs.point", doc(&plan, json!({"point": mine["id"]})))["text"], "Mine.");
    let left = versions(&w, &note);
    assert_eq!(left.len(), 50);
    assert_eq!(w.call(&sam, "docs.get", doc(&note, json!({"version": 2})))["text"], "Mine.");
    // taken out whole although some versions are gone
    let out = w.call(&sam, "docs.export", json!({"project": "shop"}));
    let all = out["docs"][0]["versions"].as_array().unwrap();
    assert_eq!((all.len(), &all[50]["text"]), (51, &json!("Agent 59")));
}

#[test]
fn bringing_back_makes_a_draft_and_no_approval() {
    let (w, sam) = (World::new(), who("sam"));
    let d = w.decision(&sam, "Plan", "One.");
    w.call(&sam, "docs.approve", w.yes(&d, 1));
    let d = write(&w, &sam, &d, "Two.");
    w.call(&sam, "docs.approve", w.yes(&d, 3));
    let back = |base: i64, more: Value| {
        let mut i = doc(&d, json!({"base": base}));
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        i
    };
    assert_eq!(w.why(&sam, "docs.bring_back", back(3, json!({"version": 1}))), "docs.stale");
    for none in [json!({}), json!({"version": 1, "point": "x"})] {
        assert_eq!(w.why(&sam, "docs.bring_back", back(4, none)), "Invalid");
    }
    let row = w.call(&agent(), "docs.bring_back", back(4, json!({"version": 1})));
    assert_eq!((&row["current"], &row["draft"], &row["draft_by_agent"]), (&json!(2), &json!(true), &json!(true)));
    let text = |draft: bool| w.call(&sam, "docs.get", doc(&d, json!({"draft": draft})))["text"].clone();
    assert_eq!((text(false), text(true)), (json!("Two."), json!("One.")));
    // a draft that is thrown away can come back
    w.call(&sam, "docs.draft.drop", doc(&d, json!({"rev": 5})));
    let kept = points(&w, &d);
    assert_eq!((kept.len(), &kept[0]["reason"]), (1, &json!("dropped")));
    w.call(&sam, "docs.bring_back", back(6, json!({"point": kept[0]["id"]})));
    assert_eq!(text(true), "One.");
    w.call(&sam, "docs.bring_back", back(7, json!({"version": 2})));
    assert_eq!((text(true), &points(&w, &d)[0]["reason"]), (json!("Two."), &json!("brought_back")));
    // a note says it at once, and what it said is a version
    let n = w.note(&sam, "Note", "a");
    says(&w, &sam, &n, "b");
    w.call(&sam, "docs.bring_back", doc(&n, json!({"base": 2, "version": 1})));
    assert_eq!((w.call(&sam, "docs.get", doc(&n, json!({})))["text"].clone(), versions(&w, &n)), (json!("a"), vec![2, 1]));
    // nothing is left behind
    w.call(&sam, "docs.remove", doc(&d, json!({})));
    assert!(w.stored("docs.points").is_empty());
}

#[test]
fn a_draft_that_never_counted_goes_whole() {
    let (w, sam) = (World::new(), who("sam"));
    let d = w.decision(&sam, "Plan", "One.");
    write(&w, &sam, &d, "Two.");
    assert_eq!(points(&w, &d).len(), 1);
    w.call(&sam, "docs.draft.drop", doc(&d, json!({"rev": 2})));
    assert!(w.stored("docs.points").is_empty());
}

#[test]
fn a_project_that_is_gone_takes_its_points_along() {
    let (w, sam) = (World::new(), who("sam"));
    let d = w.decision(&sam, "Plan", "One.");
    write(&w, &sam, &d, "Two.");
    w.1.gone.store(true, std::sync::atomic::Ordering::SeqCst);
    w.call(&sam, "docs.project_gone", json!({"project": "shop"}));
    assert!(w.stored("docs.points").is_empty());
}

#[test]
fn a_kind_can_start_with_words() {
    let (w, sam) = (World::new(), who("sam"));
    let made = |kind: &str| json!({"project": "shop", "kind": kind, "title": "New"});
    let d = w.call(&sam, "docs.write", made("prd"));
    assert_eq!(w.call(&sam, "docs.get", doc(&d, json!({})))["text"], "## Problem\n\n## Users");
    assert_eq!(w.why(&sam, "docs.write", made("note")), "Invalid");
    assert_eq!(w.list(&sam)["kinds"][2]["start"], "## Problem\n\n## Users");
    // a change of the title alone does not start it again
    says(&w, &sam, &d, "## Trouble");
    w.call(&sam, "docs.write", doc(&d, json!({"base": 2, "title": "Newer"})));
    assert_eq!(w.call(&sam, "docs.get", doc(&d, json!({})))["text"], "## Trouble\n\n## Users");
}

#[test]
fn export_carries_blocks() {
    let (w, sam) = (World::new(), who("sam"));
    let d = w.decision(&sam, "Plan", "One.");
    w.call(&sam, "docs.approve", w.yes(&d, 1));
    write(&w, &sam, &d, "Two.");
    let n = w.note(&sam, "Note", "a");
    says(&w, &sam, &n, "b");
    let out = w.call(&sam, "docs.export", json!({"project": "shop"}));
    let first = |v: &Value| v["body"]["blocks"][0]["content"][0]["text"].clone();
    let (plan, note) = (&out["docs"][0], &out["docs"][1]);
    assert_eq!((first(&plan["draft"]), first(&plan["versions"][0])), (json!("Two."), json!("One.")));
    // what a note says now goes along, also before it is a version
    assert_eq!((&note["draft"], &note["current"], note["versions"].as_array().unwrap().len(), first(&note["versions"][1]), &note["versions"][1]["version"]), (&Value::Null, &json!(2), 2, json!("b"), &json!(2)));
    assert_eq!(w.found("b", json!({})), ["Note"]);
}
