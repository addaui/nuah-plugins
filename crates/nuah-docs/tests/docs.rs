// SPDX-License-Identifier: Apache-2.0
//! Documents belong to projects the product answers for through `docs.project`. What binds waits for the person's yes, and that yes is
//! for exactly the draft they saw.
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::atomic::Ordering::SeqCst;

mod common;
use common::*;

#[test]
fn a_binding_kind_waits_for_a_yes_and_another_counts_at_once() {
    let (w, sam) = (World::new(), who("sam"));
    let d = w.decision(&sam, "Host the files", "On our own server.");
    assert_eq!((&d["number"], &d["current"], &d["draft"], &d["rev"]), (&json!(1), &Value::Null, &json!(true), &json!(1)));
    let d = w.call(&sam, "docs.approve", w.yes(&d, 1));
    assert_eq!((&d["current"], &d["draft"], &d["rev"]), (&json!(1), &json!(false), &json!(2)));
    let got = w.call(&sam, "docs.get", doc(&d, json!({})));
    assert_eq!((&got["shown"], &got["text"], &got["approved_by"], &got["title"]), (&json!("current"), &json!("On our own server."), &json!("sam"), &json!("Host the files")));
    let n = w.note(&sam, "Players", "Three compared.");
    assert_eq!((&n["number"], &n["current"], &n["draft"]), (&json!(2), &json!(1), &json!(false)));
    assert_eq!(w.call(&sam, "docs.get", doc(&n, json!({})))["approved_by"], Value::Null);
    assert_eq!(w.why(&sam, "docs.write", json!({"project": "shop", "kind": "poem", "title": "x", "text": "y"})), "docs.bad_kind");
    assert_eq!(w.why(&sam, "docs.write", doc(&n, json!({"kind": "decision", "base": 1}))), "docs.kind_fixed");
}

#[test]
fn an_approval_is_for_exactly_the_draft_that_was_shown() {
    let (w, sam, [agent, ..]) = (World::new(), who("sam"), others());
    let d = w.decision(&sam, "Comments", "Allowed.");
    let later = w.call(&agent, "docs.write", doc(&d, json!({"text": "Not allowed.", "base": 1})));
    assert_eq!((&later["rev"], &later["draft_by_agent"]), (&json!(2), &json!(true)));
    assert_eq!(w.why(&sam, "docs.approve", w.yes(&d, 1)), "docs.stale");
    assert_eq!(w.call(&sam, "docs.get", doc(&d, json!({})))["current"], Value::Null);
    w.call(&sam, "docs.approve", w.yes(&d, 2));
    assert_eq!(w.why(&sam, "docs.approve", w.yes(&d, 2)), "docs.no_draft");
    // the title and the reason were left out of the change, so they are those of the draft before
    let got = w.call(&sam, "docs.get", doc(&d, json!({})));
    assert_eq!((&got["text"], &got["title"], &got["why"]), (&json!("Not allowed."), &json!("Comments"), &json!("because")));
}

#[test]
fn two_writers_from_the_same_text_do_not_overwrite_each_other() {
    let (w, sam, kim) = (World::new(), who("sam"), who("kim"));
    let d = w.decision(&sam, "Colour", "Blue.");
    assert_eq!(w.call(&sam, "docs.write", doc(&d, json!({"text": "Green.", "base": 1})))["rev"], 2);
    assert_eq!(w.why(&kim, "docs.write", doc(&d, json!({"text": "Red.", "base": 1}))), "docs.stale");
    assert_eq!(w.why(&kim, "docs.write", doc(&d, json!({"text": "Red."}))), "docs.stale");
    assert_eq!(w.call(&sam, "docs.get", doc(&d, json!({"draft": true})))["text"], "Green.");
}

#[test]
fn only_the_person_approves() {
    let (w, sam) = (World::new(), who("sam"));
    for not_sam in others() {
        let d = w.decision(&not_sam, "Mine", "Text.");
        assert_eq!(w.why(&not_sam, "docs.approve", w.yes(&d, 1)), "docs.only_person");
        // a draft that never counted is its writer's to throw away
        let other = w.decision(&not_sam, "Not kept", "Text.");
        assert_eq!(w.call(&not_sam, "docs.draft.drop", doc(&other, json!({"rev": 1})))["gone"], true);
        assert_eq!(w.why(&sam, "docs.get", doc(&other, json!({}))), "docs.none");
        // one beside a text that counts is not
        w.call(&sam, "docs.approve", w.yes(&d, 1));
        w.call(&not_sam, "docs.write", doc(&d, json!({"text": "Other.", "base": 2})));
        assert_eq!(w.why(&not_sam, "docs.draft.drop", doc(&d, json!({"rev": 3}))), "docs.only_person");
        assert_eq!(w.call(&sam, "docs.draft.drop", doc(&d, json!({"rev": 3})))["gone"], false);
        let left = w.call(&sam, "docs.get", doc(&d, json!({})));
        assert_eq!((&left["text"], &left["draft"], &left["rev"]), (&json!("Text."), &json!(false), &json!(4)));
    }
}

#[test]
fn versions_are_never_rewritten() {
    let (w, sam) = (World::new(), who("sam"));
    let d = w.decision(&sam, "First name", "First words.");
    w.call(&sam, "docs.approve", w.yes(&d, 1));
    w.call(&sam, "docs.write", doc(&d, json!({"title": "Second name", "text": "Second words.", "why": "changed", "base": 2})));
    let row = &w.list(&sam)["docs"][0];
    assert_eq!((&row["title"], &row["draft"]), (&json!("First name"), &json!(true)), "what counts gives the title, not the draft");
    w.call(&sam, "docs.approve", w.yes(&d, 3));
    let first = w.call(&sam, "docs.get", doc(&d, json!({"version": 1})));
    assert_eq!((&first["text"], &first["title"], &first["why"], &first["approved_by"], &first["shown"]), (&json!("First words."), &json!("First name"), &json!("because"), &json!("sam"), &json!("version")));
    let all = w.call(&sam, "docs.versions", doc(&d, json!({})));
    assert_eq!(all["versions"].as_array().unwrap().iter().map(|v| v["version"].as_i64().unwrap()).collect::<Vec<_>>(), [2, 1]);
    assert_eq!(w.why(&sam, "docs.get", doc(&d, json!({"version": 9}))), "docs.no_version");
    assert_eq!(w.why(&sam, "docs.get", doc(&d, json!({"draft": true}))), "docs.no_draft");
}

#[test]
fn a_document_of_a_project_one_cannot_see_is_not_there() {
    let (w, sam, kim) = (World::new(), who("sam"), who("kim"));
    let secret = w.call(&kim, "docs.write", json!({"project": "film", "kind": "note", "title": "Ending", "text": "He wakes up."}));
    let told = |i: Value, op: &str| w.ask(&sam, op, i).map_err(|e| (e.category, e.reason, e.message)).expect_err(op);
    for (op, more) in [("docs.list", json!({})), ("docs.get", json!({"number": 1})), ("docs.versions", json!({"number": 1})), ("docs.write", json!({"kind": "note", "title": "a", "text": "b"})), ("docs.approve", json!({"number": 1, "rev": 1, "digest": "x"}))] {
        let of = |p: &str| {
            let mut i = more.clone();
            i["project"] = json!(p);
            i
        };
        assert_eq!(told(of("film"), op), told(of("nowhere"), op), "{op}");
    }
    assert_eq!(told(json!({"project": "shop", "id": secret["id"]}), "docs.get"), told(json!({"project": "shop", "id": "made-up"}), "docs.get"));
}

#[test]
fn a_product_may_let_anyone_approve() {
    let (w, [agent, ..]) = (World::new(), others());
    w.1.anyone.store(true, SeqCst);
    let d = w.decision(&agent, "Fast", "Text.");
    assert_eq!(w.call(&agent, "docs.approve", w.yes(&d, 1))["current"], 1);
}

#[test]
fn off_refuses_reads_and_writes_and_loses_nothing() {
    let (w, sam) = (World::new(), who("sam"));
    let d = w.decision(&sam, "Kept", "Text.");
    let before = w.list(&sam);
    w.1.off.store(true, SeqCst);
    for (op, i) in [
        ("docs.write", json!({"project": "shop", "kind": "note", "title": "a", "text": "b"})), ("docs.approve", w.yes(&d, 1)), ("docs.draft.drop", doc(&d, json!({"rev": 1}))),
        ("docs.get", doc(&d, json!({}))), ("docs.versions", doc(&d, json!({}))), ("docs.list", json!({"project": "shop"})),
    ] {
        assert_eq!(w.why(&sam, op, i), "docs.off", "{op}");
    }
    w.1.off.store(false, SeqCst);
    assert_eq!(w.list(&sam), before);
}

#[test]
fn a_search_takes_letters_as_they_are() {
    let (w, sam) = (World::new(), who("sam"));
    w.note(&sam, "Kitchen", "The mugs are blue.");
    w.note(&sam, "\u{645}\u{634}\u{631}\u{648}\u{639}", "x");
    w.note(&sam, "Sure", "It is 100% sure.");
    w.note(&sam, "Many", "It is 1000 of them.");
    w.note(&sam, "Star", "Four * here.");
    w.note(&sam, "About mugs", "Nothing.");
    w.decision(&sam, "Waiting mugs", "Text.");
    let old = w.note(&sam, "Old mugs", "Text.");
    w.call(&sam, "docs.archive", doc(&old, json!({})));
    assert_eq!(w.found("MUGS", json!({})), ["About mugs", "Kitchen"], "a title before a text");
    assert_eq!(w.found("mugs", json!({"drafts": true})), ["Waiting mugs", "About mugs", "Kitchen"]);
    assert_eq!(w.found("blue the", json!({})), ["Kitchen"], "every word, in any order");
    assert_eq!(w.found("\u{645}\u{634}\u{631}\u{648}\u{639}", json!({})).len(), 1);
    assert_eq!(w.found("100%", json!({})), ["Sure"]);
    assert_eq!(w.found("*", json!({})), ["Star"]);
    assert_eq!(w.ask(&sam, "docs.search", json!({"project": "shop", "words": "   "})).unwrap_err().category, Category::Invalid);
    // a letter that grows when it is made small does not break the piece that is shown
    w.note(&sam, "Turkish", &format!("{} needle {}", "\u{130}".repeat(300), "\u{645}".repeat(300)));
    let got = w.call(&sam, "docs.search", json!({"project": "shop", "words": "needle"}));
    let piece = got["found"][0]["excerpt"].as_str().unwrap();
    assert!(piece.contains("needle") && piece.chars().count() <= 200, "{piece}");
}

#[test]
fn links_are_kept_once_and_do_not_undo_what_is_being_read() {
    let (w, sam) = (World::new(), who("sam"));
    let d = w.decision(&sam, "Plan", "Steps.");
    let task = |n: &str| json!({"type": "tasks.task", "id": n});
    let linked = w.call(&sam, "docs.link", doc(&d, json!({"add": [task("a"), task("b"), task("a")]})));
    assert_eq!((&linked["links"], &linked["rev"]), (&json!([task("a"), task("b")]), &json!(1)));
    w.call(&sam, "docs.approve", w.yes(&d, 1));
    let left = w.call(&sam, "docs.link", doc(&d, json!({"add": [task("b"), task("c")], "remove": [task("a")]})));
    assert_eq!(left["links"], json!([task("b"), task("c")]));
    let many: Vec<Value> = (0..150).map(|n| task(&n.to_string())).collect();
    w.call(&sam, "docs.link", doc(&d, json!({"add": many})));
    let more: Vec<Value> = (150..300).map(|n| task(&n.to_string())).collect();
    assert_eq!(w.why(&sam, "docs.link", doc(&d, json!({"add": more}))), "docs.many_links");
}

#[test]
fn archive_restore_and_remove_are_the_persons_own() {
    let (w, sam) = (World::new(), who("sam"));
    let d = w.note(&sam, "Mine", "Text.");
    for not_sam in others() {
        for op in ["docs.archive", "docs.remove"] {
            assert_eq!(w.why(&not_sam, op, doc(&d, json!({}))), "docs.only_person", "{op}");
        }
    }
    w.call(&sam, "docs.archive", doc(&d, json!({})));
    for not_sam in others() {
        assert_eq!(w.why(&not_sam, "docs.restore", doc(&d, json!({}))), "docs.only_person");
    }
}

#[test]
fn an_archived_document_is_out_of_the_list_and_cannot_be_written() {
    let (w, sam) = (World::new(), who("sam"));
    let (d, new) = (w.note(&sam, "Old", "Text."), w.note(&sam, "New", "Text."));
    let gone = w.call(&sam, "docs.archive", doc(&d, json!({"replaced_by": new["number"]})));
    assert_eq!((&gone["archived"], &gone["replaced_by"]), (&json!(true), &new["number"]));
    let titles = |i: Value| w.call(&sam, "docs.list", i)["docs"].as_array().unwrap().iter().map(|d| d["title"].clone()).collect::<Vec<_>>();
    assert_eq!(titles(json!({"project": "shop"})), ["New"]);
    assert_eq!(titles(json!({"project": "shop", "archived": true})), ["Old"]);
    assert_eq!(w.why(&sam, "docs.write", doc(&d, json!({"text": "x", "base": 1}))), "docs.archived");
    assert_eq!(w.call(&sam, "docs.get", doc(&d, json!({})))["text"], "Text.");
    let back = w.call(&sam, "docs.restore", doc(&d, json!({})));
    assert_eq!((&back["archived"], &back["replaced_by"]), (&json!(false), &Value::Null));
    assert_eq!(titles(json!({"project": "shop"})).len(), 2);
    assert_eq!(w.why(&sam, "docs.archive", doc(&d, json!({"replaced_by": 99}))), "docs.none");
}

#[test]
fn removing_what_was_seen_leaves_what_others_wrote_since() {
    let (w, sam) = (World::new(), who("sam"));
    let d = w.note(&sam, "Notes", "One.");
    w.call(&sam, "docs.write", doc(&d, json!({"text": "Two.", "base": 1})));
    assert_eq!(w.why(&sam, "docs.remove", doc(&d, json!({"rev": 1}))), "docs.stale");
    assert_eq!(w.call(&sam, "docs.remove", doc(&d, json!({"rev": 2}))), json!({"removed": true}));
}

#[test]
fn removing_takes_every_version_and_the_draft_with_it() {
    let (w, sam) = (World::new(), who("sam"));
    let (d, other) = (w.note(&sam, "Gone", "One."), w.note(&sam, "Stays", "Text."));
    w.call(&sam, "docs.write", doc(&d, json!({"text": "Two.", "base": 1})));
    assert_eq!(w.call(&sam, "docs.remove", doc(&d, json!({}))), json!({"removed": true}));
    assert_eq!(w.why(&sam, "docs.get", doc(&d, json!({}))), "docs.none");
    w.1.gone.store(true, SeqCst);
    // what a project that is gone still has: one document, one version
    assert_eq!(w.call(&sam, "docs.project_gone", json!({"project": "shop"})), json!({"removed": 1, "versions": 1}));
    let _ = other;
}

#[test]
fn a_deleted_project_leaves_nothing_and_a_living_one_is_refused() {
    let (w, sam) = (World::new(), who("sam"));
    w.note(&sam, "One", "Text.");
    w.decision(&sam, "Two", "Text.");
    assert_eq!(w.why(&sam, "docs.project_gone", json!({"project": "shop"})), "docs.project_exists");
    w.1.off.store(true, SeqCst);
    assert_eq!(w.why(&sam, "docs.project_gone", json!({"project": "shop"})), "docs.project_exists");
    w.1.gone.store(true, SeqCst);
    assert_eq!(w.call(&sam, "docs.project_gone", json!({"project": "shop"}))["removed"], 2);
    w.1.gone.store(false, SeqCst);
    w.1.off.store(false, SeqCst);
    assert_eq!(w.list(&sam)["docs"], json!([]));
}

#[test]
fn nobody_clears_away_the_documents_of_a_project_that_is_not_theirs() {
    // to sam, kim's project looks like one that is gone
    let (w, sam, kim) = (World::new(), who("sam"), who("kim"));
    w.call(&kim, "docs.write", json!({"project": "film", "kind": "note", "title": "Ending", "text": "Text."}));
    assert_eq!(w.call(&sam, "docs.project_gone", json!({"project": "film"}))["removed"], 0);
    assert_eq!(w.call(&kim, "docs.list", json!({"project": "film"}))["docs"].as_array().unwrap().len(), 1);
}

#[test]
fn events_name_the_document_and_never_say_what_is_in_it() {
    let (w, sam) = (World::new(), who("sam"));
    let d = w.decision(&sam, "SECRET title", "SECRET text");
    w.call(&sam, "docs.approve", w.yes(&d, 1));
    w.call(&sam, "docs.archive", doc(&d, json!({})));
    w.call(&sam, "docs.restore", doc(&d, json!({})));
    let n = w.note(&sam, "SECRET note", "SECRET text");
    w.call(&sam, "docs.remove", doc(&n, json!({})));
    let told = w.told();
    assert_eq!(told.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), ["docs.drafted", "docs.approved", "docs.archived", "docs.restored", "docs.saved", "docs.removed"]);
    assert_eq!(told[1].1, json!({"project": "shop", "doc": d["id"], "kind": "decision", "version": 1}));
    assert!(told.iter().all(|(_, v)| !v.to_string().contains("SECRET")), "{told:?}");
}

#[test]
fn a_document_thrown_away_before_it_ever_counted_is_told_as_removed() {
    let (w, sam) = (World::new(), who("sam"));
    let d = w.decision(&sam, "Price", "Ten.");
    assert_eq!(w.call(&sam, "docs.draft.drop", doc(&d, json!({"rev": 1})))["gone"], true);
    assert_eq!(w.told().iter().map(|(k, _)| k.clone()).collect::<Vec<_>>(), ["docs.drafted", "docs.removed"]);
    // one that counted is still there: only its draft went
    let d = w.decision(&sam, "Place", "Here.");
    let d = w.call(&sam, "docs.approve", w.yes(&d, d["rev"].clone()));
    let d = w.call(&sam, "docs.write", doc(&d, json!({"text": "There.", "base": d["rev"]})));
    assert_eq!(w.call(&sam, "docs.draft.drop", doc(&d, json!({"rev": d["rev"]})))["gone"], false);
    assert_eq!(w.told().iter().filter(|(k, _)| k == "docs.removed").count(), 1);
}

#[test]
fn everything_can_be_taken_out_also_while_docs_are_off() {
    let (w, sam) = (World::new(), who("sam"));
    for n in 0..25 {
        w.note(&sam, &format!("Note {n}"), "Text.");
    }
    let d = w.decision(&sam, "Both", "First.");
    w.call(&sam, "docs.approve", w.yes(&d, 1));
    w.call(&sam, "docs.write", doc(&d, json!({"text": "Second.", "base": 2})));
    w.1.off.store(true, SeqCst);
    let first = w.call(&sam, "docs.export", json!({"project": "shop"}));
    let second = w.call(&sam, "docs.export", json!({"project": "shop", "after": first["next"]}));
    assert_eq!((first["docs"].as_array().unwrap().len(), second["docs"].as_array().unwrap().len(), &second["next"]), (20, 6, &Value::Null));
    let last = &second["docs"][5];
    assert_eq!((&last["number"], &last["draft"]["text"], &last["versions"][0]["text"], &last["versions"][0]["approved_by"]), (&json!(26), &json!("Second."), &json!("First."), &json!("sam")));
    assert_eq!(w.ask(&sam, "docs.export", json!({"project": "film"})).unwrap_err().category, Category::NotFound);
}

#[test]
fn who_may_see_a_document_is_asked_of_its_project() {
    let (w, sam, kim) = (World::new(), who("sam"), who("kim"));
    let mine = w.note(&sam, "Mine", "Text.");
    let film = w.call(&kim, "docs.write", json!({"project": "film", "kind": "note", "title": "Ending", "text": "Text."}));
    let item = |id: &Value| json!({"type": "docs.doc", "id": id});
    let got = w.call(&sam, "access.may", json!({"items": [item(&mine["id"]), item(&film["id"]), item(&json!("made-up"))]}));
    assert_eq!(got["items"], json!([{"can": ["see", "change", "manage"], "in": {"type": "product.project", "id": "shop"}}, null, null]));
}
