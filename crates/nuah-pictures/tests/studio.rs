// SPDX-License-Identifier: Apache-2.0
//! The studio: a person's pictures as projects and versions. Nothing is overwritten, nothing is paid for twice, nobody else sees it.
mod common;
use common::*;
use nuah_files::{Files, FilesDb};
use nuah_kernel::*;
use nuah_pictures::PictureStudio;
use serde_json::{json, Value};
use std::sync::Arc;

const MINUTE: i64 = 60_000;

fn id(v: &Value) -> &str {
    v["id"].as_str().unwrap()
}

#[test]
fn ada_makes_a_picture_and_edits_it_and_both_stay() {
    let m = Maker::default();
    let w = World::studio(&m, vec![]);
    let one = w.ok("ada", "studio.make", json!({"prompt": "a lighthouse\nin fog"}));
    let project = one["project"].as_str().unwrap();
    let file = one["revision"]["files"][0].as_str().unwrap();
    m.next(Ok(json!({"pictures": [picture(2)]})));
    w.ok("ada", "studio.make", json!({"project": project, "prompt": "at night", "from": [file], "parent": id(&one["revision"])}));
    assert_eq!(m.asked.lock().unwrap()[1]["from"], json!([picture(1)]));
    let p = w.ok("ada", "studio.get", json!({"id": project}));
    assert_eq!((&p["title"], p["revisions"].as_array().unwrap().len()), (&json!("a lighthouse"), 2));
    let [a, b] = [&p["revisions"][0], &p["revisions"][1]];
    assert_eq!((&a["prompt"], &a["origin"], &a["model"], &a["cost"]["amount"]), (&json!("a lighthouse\nin fog"), &json!("made"), &json!("fake/lab/one"), &json!(0.04)));
    assert_eq!((&b["from"], &b["parent"]), (&json!([file]), &a["id"]));
    assert_ne!(a["files"], b["files"], "a run never writes over an earlier one");
    assert_eq!(w.files("ada"), 2);
}

#[test]
fn sam_cannot_open_adas_project_nor_use_her_picture() {
    let m = Maker::default();
    let w = World::studio(&m, vec![]);
    let one = w.ok("ada", "studio.make", json!({"prompt": "secret plan"}));
    let (project, file, rev) = (one["project"].clone(), one["revision"]["files"][0].clone(), one["revision"]["id"].clone());
    let missing = w.call("sam", "studio.get", json!({"id": "nope"})).unwrap_err();
    assert_eq!(w.call("sam", "studio.get", json!({"id": project})).unwrap_err(), missing, "hers and none at all look the same");
    for (op, i) in [
        ("studio.rename", json!({"id": project, "title": "x"})), ("studio.favourite", json!({"id": project, "on": true})), ("studio.delete", json!({"id": project})),
        ("studio.accept", json!({"revision": rev, "file": file})), ("studio.make", json!({"project": project, "prompt": "x"})), ("studio.make", json!({"prompt": "x", "from": [file]})),
        ("studio.make", json!({"prompt": "x", "parent": rev})), ("studio.add", json!({"files": [file]})),
    ] {
        assert_eq!(w.call("sam", op, i.clone()).unwrap_err().category, Category::NotFound, "{op} {i}");
    }
    assert_eq!(w.ok("sam", "studio.list", json!({"q": "secret"})), json!({"projects": [], "next": null}));
    assert_eq!(w.ok("sam", "studio.runs", json!({}))["runs"], json!([]));
    assert_eq!((m.calls(), w.files("sam")), (1, 0));
    assert_eq!(w.ok("ada", "studio.get", json!({"id": project}))["favourite"], false);
}

#[test]
fn an_uploaded_picture_is_kept_with_nothing_that_makes_pictures() {
    let w = World::of(vec![Arc::new(Files), Arc::new(FilesDb), Arc::new(PictureStudio)], &[]);
    let f = w.upload("ada", &png(1));
    let r = w.ok("ada", "studio.add", json!({"title": "Holiday", "files": [f]}));
    assert_eq!((&r["revision"]["origin"], &r["revision"]["files"]), (&json!("added"), &json!([f])));
    let l = w.ok("ada", "studio.list", json!({}));
    assert_eq!((&l["projects"][0]["title"], &l["projects"][0]["cover"], &l["projects"][0]["revisions"]), (&json!("Holiday"), &json!(f), &json!(1)));
    let text = w.ok("ada", "files.put", json!({"name": "a.png", "type": "image/png", "data": b64(b"hello")}));
    assert_eq!(why(w.call("ada", "studio.add", json!({"files": [text["id"]]}))), "studio.not_a_picture");
    assert_eq!(why(w.call("ada", "studio.make", json!({"prompt": "x"}))), "studio.no_maker");
    assert_eq!(w.ok("ada", "studio.runs", json!({}))["runs"], json!([]), "what never started leaves nothing behind");
}

#[test]
fn the_same_request_is_paid_once() {
    let m = Maker::default();
    let w = World::studio(&m, vec![]);
    let ask = json!({"key": "k1", "prompt": "a tree"});
    let one = w.ok("ada", "studio.make", ask.clone());
    let two = w.ok("ada", "studio.make", ask.clone());
    assert_eq!((&two["repeated"], &two["revision"], m.calls()), (&json!(true), &one["revision"], 1));
    assert_eq!(why(w.call("ada", "studio.make", json!({"key": "k1", "prompt": "another"}))), "studio.key_used");
    w.ok("sam", "studio.make", ask);
    assert_eq!(m.calls(), 2, "a key is one person's own");
}

/// Two pictures are paid for and there is room for neither: the person gets them in the answer, makes room, keeps them, and pays once.
#[test]
fn pictures_that_cannot_be_kept_are_handed_over_and_not_paid_again() {
    let m = Maker::default();
    let mut big = png(5);
    big.resize(700 * 1024, 1);
    let made = json!({"mime": "image/png", "data": b64(&big)});
    let w = World::studio_with(&m, vec![], &[("@nuah/files", json!({"max_total_mb": 1}))]);
    let filler = w.upload("ada", &big);
    m.next(Ok(json!({"pictures": [made, made], "cost": {"amount": 3, "currency": "USD"}})));
    let ask = json!({"key": "k", "prompt": "two trees", "count": 2});
    let r = w.ok("ada", "studio.make", ask.clone());
    assert_eq!((&r["kept"], &r["pictures"], &r["why"], &r["cost"]["amount"]), (&json!(false), &json!([made, made]), &json!("files.full"), &json!(3)));
    assert_eq!(w.files("ada"), 1, "no half a file is left");
    assert_eq!(why(w.call("ada", "studio.make", ask.clone())), "studio.not_kept");
    let run = w.ok("ada", "studio.runs", json!({}))["runs"][0].clone();
    assert_eq!((&run["id"], &run["state"], &run["cost"]["amount"]), (&r["run"], &json!("not_kept"), &json!(3)));
    w.ok("ada", "files.delete", json!({"id": filler}));
    let f = w.upload("ada", &big);
    let kept = w.ok("ada", "studio.add", json!({"run": r["run"], "files": [f]}));
    assert_eq!((&kept["revision"]["prompt"], &kept["revision"]["origin"], &kept["revision"]["cost"]["amount"]), (&json!("two trees"), &json!("made"), &json!(3)));
    assert_eq!(w.ok("ada", "studio.make", ask)["revision"], kept["revision"]);
    assert_eq!(m.calls(), 1);
}

#[test]
fn what_there_is_room_for_is_kept_and_the_rest_handed_over() {
    let m = Maker::default();
    let mut big = png(5);
    big.resize(700 * 1024, 1);
    let made = json!({"mime": "image/png", "data": b64(&big)});
    let w = World::studio_with(&m, vec![], &[("@nuah/files", json!({"max_total_mb": 1}))]);
    m.next(Ok(json!({"pictures": [made, made]})));
    let r = w.ok("ada", "studio.make", json!({"prompt": "x", "count": 2}));
    assert_eq!((&r["kept"], r["revision"]["files"].as_array().unwrap().len(), r["pictures"].as_array().unwrap().len()), (&json!(false), 1, 1));
}

#[test]
fn an_unknown_outcome_is_not_repeated_and_a_sure_refusal_is() {
    let m = Maker::default();
    let w = World::studio(&m, vec![]);
    let ask = json!({"key": "k", "prompt": "x"});
    m.next(Err(Error::reason(Category::Invalid, "fake.busy", "busy").with_params(json!({"charged": false}))));
    assert_eq!(why(w.call("ada", "studio.make", ask.clone())), "fake.busy");
    m.next(Err(Error::internal("the line went dead")));
    assert_eq!(w.call("ada", "studio.make", ask.clone()).unwrap_err().params["charged"], "unknown");
    assert_eq!(m.calls(), 2, "a refusal that cost nothing may be tried again under its key");
    assert_eq!(why(w.call("ada", "studio.make", ask)), "studio.maybe_paid");
    assert_eq!(m.calls(), 2);
    assert_eq!(w.ok("ada", "studio.runs", json!({}))["runs"][0]["state"], "maybe_paid");
}

/// The server stopped in the middle. What had reached the person's files is found again; what had not is said to be unknown.
#[test]
fn a_run_that_was_cut_off_is_looked_up_before_anything_is_made_again() {
    let m = Maker::default();
    let w = World::studio(&m, vec![]);
    let asked = json!({"prompt": "x"});
    let run = w.ok("ada", "studio.begin", json!({"key": "k", "asked": asked}))["run"].as_str().unwrap().to_string();
    let again = || w.call("ada", "studio.make", json!({"key": "k", "prompt": "x"}));
    assert_eq!(why(again()), "studio.running");
    w.clock.advance(16 * MINUTE);
    assert_eq!(why(again()), "studio.maybe_paid");
    let f = w.ok("ada", "files.put", json!({"name": "a.png", "data": b64(&png(3)), "source": {"kind": "studio.run", "id": run}}));
    assert_eq!(again().unwrap()["revision"]["files"], json!([f["id"]]));
    assert_eq!(m.calls(), 0);
}

#[test]
fn a_project_deleted_while_its_picture_was_made_loses_nothing() {
    let m = Maker::default();
    let w = World::studio(&m, vec![]);
    let p = w.ok("ada", "studio.create", json!({"title": "Short lived"}));
    let run = w.ok("ada", "studio.begin", json!({"asked": {"prompt": "late", "project": p["id"]}}))["run"].clone();
    w.ok("ada", "studio.delete", json!({"id": p["id"]}));
    let f = w.upload("ada", &png(1));
    let r = w.ok("ada", "studio.add", json!({"run": run, "files": [f]}));
    assert_ne!(r["project"], p["id"]);
    assert_eq!(w.ok("ada", "studio.get", json!({"id": r["project"]}))["title"], "late");
}

#[test]
fn one_is_chosen_starred_named_and_found_again() {
    let m = Maker::default();
    let w = World::studio(&m, vec![]);
    m.next(Ok(json!({"pictures": [picture(1), picture(2)]})));
    let a = w.ok("ada", "studio.make", json!({"prompt": "a red fox", "count": 2}));
    w.clock.advance(MINUTE);
    let b = w.ok("ada", "studio.make", json!({"prompt": "a boat"}));
    let second = &a["revision"]["files"][1];
    assert_eq!(why(w.call("ada", "studio.accept", json!({"revision": a["revision"]["id"], "file": b["revision"]["files"][0]}))), "studio.not_in_revision");
    w.clock.advance(MINUTE);
    w.ok("ada", "studio.accept", json!({"revision": a["revision"]["id"], "file": second}));
    w.ok("ada", "studio.rename", json!({"id": a["project"], "title": "Animals"}));
    w.ok("ada", "studio.favourite", json!({"id": a["project"], "on": true}));
    let ids = |i: Value| -> Vec<Value> { w.ok("ada", "studio.list", i)["projects"].as_array().unwrap().iter().map(|p| p["id"].clone()).collect() };
    assert_eq!(ids(json!({})), [a["project"].clone(), b["project"].clone()], "the newest work first");
    assert_eq!(ids(json!({"favourites": true})), [a["project"].clone()]);
    assert_eq!(ids(json!({"q": "RED fox"})), [a["project"].clone()], "found by what was asked for");
    assert_eq!(ids(json!({"q": "animals"})), [a["project"].clone()]);
    let page = w.ok("ada", "studio.list", json!({"limit": 1}));
    assert_eq!(page["projects"][0]["cover"], *second, "the chosen one is shown");
    assert_eq!(ids(json!({"limit": 1, "after": page["next"]})), [b["project"].clone()]);
}

#[test]
fn deleting_a_project_leaves_its_pictures_among_the_files() {
    let m = Maker::default();
    let w = World::studio(&m, vec![]);
    let a = w.ok("ada", "studio.make", json!({"prompt": "x"}));
    let file = a["revision"]["files"][0].clone();
    assert_eq!(why(w.call("ada", "files.delete", json!({"id": file}))), "kernel.still_used");
    w.ok("ada", "studio.delete", json!({"id": a["project"]}));
    assert_eq!(w.call("ada", "studio.get", json!({"id": a["project"]})).unwrap_err().category, Category::NotFound);
    w.ok("ada", "files.info", json!({"id": file}));
    w.ok("ada", "files.delete", json!({"id": file}));
}

/// DATA-04 and DATA-05: one picture, in the studio and on a page.
#[test]
fn a_picture_used_twice_stays_until_both_let_go_and_is_never_cleaned_up_by_itself() {
    let m = Maker::default();
    let w = World::studio(&m, vec![Arc::new(Pages), Arc::new(Keeper)]);
    let a = w.ok("ada", "studio.make", json!({"prompt": "x"}));
    let file = a["revision"]["files"][0].clone();
    let page = w.ok("ada", "pages.show", json!({"file": file}));
    assert_eq!(w.call("sam", "pages.show", json!({"file": file})).unwrap_err().category, Category::NotFound);
    w.ok("ada", "studio.delete", json!({"id": a["project"]}));
    assert_eq!(why(w.call("ada", "files.delete", json!({"id": file}))), "kernel.still_used");
    w.ok("ada", "pages.drop", json!({"id": page["id"]}));
    let plan = w.core.call_as(&Identity::new("root", "root", &["admin"]), "keeper.plan", json!({"what": "unused", "collection": "files.files"}), None).unwrap().output;
    assert_eq!(plan["candidates"], json!([]), "nobody needs it now, and still it is the person's");
    let unknown = plan["unknown"].to_string();
    assert!(unknown.contains("files.files") && !unknown.contains("studio."), "{unknown}");
    w.ok("ada", "files.delete", json!({"id": file}));
}

/// A chat's file that is also in the studio outlives the chat.
#[test]
fn a_picture_from_elsewhere_stays_when_its_source_is_cleared() {
    let w = World::of(vec![Arc::new(Files), Arc::new(FilesDb), Arc::new(PictureStudio)], &[]);
    let put = |n: u8| w.ok("ada", "files.put", json!({"name": "a.png", "data": b64(&png(n)), "source": {"kind": "chat", "id": "c1"}}))["id"].clone();
    let (used, _loose) = (put(1), put(2));
    w.ok("ada", "studio.add", json!({"files": [used]}));
    // today the whole request is refused, the file nobody needs included
    assert_eq!(why(w.call("ada", "files.delete_source", json!({"source": {"kind": "chat", "id": "c1"}}))), "kernel.still_used");
    assert_eq!(w.files("ada"), 2);
}

#[test]
fn asked_twice_at_the_same_moment_it_is_made_once() {
    let m = Maker::default();
    let w = World::studio(&m, vec![]);
    let answers: Vec<Result<Value>> = std::thread::scope(|s| {
        let all: Vec<_> = (0..8).map(|_| s.spawn(|| w.call("ada", "studio.make", json!({"key": "k", "prompt": "x"})))).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    assert_eq!(m.calls(), 1);
    assert!(answers.into_iter().all(|a| a.is_ok() || why(a) == "studio.running"));
}

fn rich(m: &Maker) {
    let options = json!({"shape": {"values": ["1:1", "16:9"]}, "quality": {"values": ["low", "high"]}});
    *m.models.lock().unwrap() = Some(json!([{"id": "a", "max_count": 8, "max_from": 2, "mask": true, "marks": true, "sizes": ["big"], "options": options}, {"id": "b", "max_from": 2}]));
}

#[test]
fn a_later_version_keeps_the_model_and_its_options_until_others_are_named() {
    let m = Maker::default();
    rich(&m);
    let w = World::studio(&m, vec![]);
    let one = w.ok("ada", "studio.make", json!({"prompt": "x", "model": "fake/a", "size": "big", "options": {"shape": "16:9"}}));
    let next = |more: Value| {
        let mut i = json!({"project": one["project"], "parent": one["revision"]["id"], "prompt": "y"});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let r = w.ok("ada", "studio.make", i)["revision"].clone();
        let sent = m.asked.lock().unwrap().last().unwrap().clone();
        assert_eq!((&r["options"], &r["size"]), (&sent["options"], &sent["size"]), "what is kept is what was sent");
        (sent["model"].clone(), sent["size"].clone(), sent["options"].clone())
    };
    assert_eq!(next(json!({})), (json!("a"), json!("big"), json!({"shape": "16:9"})));
    assert_eq!(next(json!({"options": {"quality": "low"}})), (json!("a"), Value::Null, json!({"quality": "low"})), "others named: only those");
    assert_eq!(next(json!({"model": "fake/b"})), (json!("b"), Value::Null, Value::Null), "options belong to their model");
}

#[test]
fn a_part_of_a_picture_is_changed_with_a_mask_among_the_files() {
    let m = Maker::default();
    rich(&m);
    let w = World::studio(&m, vec![]);
    let (f, mask, marks) = (w.upload("ada", &png(1)), w.upload("ada", &png(2)), w.upload("ada", &png(3)));
    let r = w.ok("ada", "studio.make", json!({"prompt": "x", "model": "fake/a", "from": [f], "mask": mask, "marks": marks}));
    let sent = m.asked.lock().unwrap()[0].clone();
    assert_eq!((&sent["from"], &sent["mask"], &sent["marks"]), (&json!([picture(1)]), &picture(2), &picture(3)));
    assert_eq!((&r["revision"]["mask"], &r["revision"]["marks"]), (&json!(mask), &json!(marks)));
    assert_eq!(w.call("sam", "studio.make", json!({"prompt": "x", "mask": mask})).unwrap_err().category, Category::NotFound);
}

#[test]
fn nothing_is_paid_for_a_place_that_is_not_there() {
    let m = Maker::default();
    let w = World::studio(&m, vec![]);
    let gone = w.ok("ada", "studio.make", json!({"prompt": "x"}));
    w.ok("ada", "studio.delete", json!({"id": gone["project"]}));
    for i in [json!({"prompt": "x", "project": "nope"}), json!({"prompt": "x", "project": gone["project"]}), json!({"prompt": "x", "parent": gone["revision"]["id"]}), json!({"prompt": "x", "from": ["nope"]})] {
        assert_eq!(w.call("ada", "studio.make", i.clone()).unwrap_err().category, Category::NotFound, "{i}");
    }
    assert_eq!((m.calls(), w.ok("ada", "studio.runs", json!({}))["runs"].clone()), (1, json!([])));
}

#[test]
fn many_at_once_are_made_once_the_person_said_yes() {
    let m = Maker::default();
    rich(&m);
    let w = World::studio(&m, vec![]);
    let ask = |more: Value| {
        let mut i = json!({"key": "k", "prompt": "x", "model": "fake/a", "count": 6});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        w.call("ada", "studio.make", i)
    };
    for no in [json!({}), json!({"confirm": false})] {
        let e = ask(no).unwrap_err();
        assert_eq!((e.reason.as_deref(), &e.params["count"], &e.params["charged"]), (Some("studio.confirm"), &json!(6), &json!(false)));
    }
    assert_eq!(m.calls(), 0);
    m.next(Ok(json!({"pictures": (1..=6).map(picture).collect::<Vec<_>>()})));
    let r = ask(json!({"confirm": true})).unwrap();
    assert_eq!((r["revision"]["files"].as_array().unwrap().len(), &m.asked.lock().unwrap()[0]["count"]), (6, &json!(6)));
    assert_eq!(ask(json!({"confirm": true})).unwrap()["revision"], r["revision"]);
    assert_eq!(m.calls(), 1);
    let w = World::studio_with(&m, vec![], &[("@nuah/picture-studio", json!({"confirm_from": 2}))]);
    assert_eq!(why(w.call("ada", "studio.make", json!({"prompt": "x", "model": "fake/a", "count": 2}))), "studio.confirm");
}

/// What may have been paid is made again only when asked for by name, and then once, however often that is asked.
#[test]
fn a_lost_picture_is_made_again_once() {
    let m = Maker::default();
    let w = World::studio(&m, vec![]);
    m.next(Err(Error::internal("the line went dead")));
    let ask = json!({"key": "k", "prompt": "x"});
    w.call("ada", "studio.make", ask.clone()).unwrap_err();
    let run = w.ok("ada", "studio.runs", json!({}))["runs"][0]["id"].clone();
    assert_eq!(w.call("sam", "studio.again", json!({"run": run})).unwrap_err().category, Category::NotFound);
    // a try that cost nothing leaves the first one open
    m.next(Err(Error::reason(Category::Invalid, "fake.busy", "busy").with_params(json!({"charged": false}))));
    assert_eq!(why(w.call("ada", "studio.again", json!({"run": run}))), "fake.busy");
    assert_eq!(w.ok("ada", "studio.runs", json!({}))["runs"][0]["id"], run);
    let answers: Vec<Result<Value>> = std::thread::scope(|s| {
        let all: Vec<_> = (0..8).map(|_| s.spawn(|| w.call("ada", "studio.again", json!({"run": run})))).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    assert_eq!(m.calls(), 3);
    assert!(answers.into_iter().all(|a| a.is_ok() || why(a) == "studio.running"));
    let r = w.ok("ada", "studio.again", json!({"run": run}));
    assert_eq!((&r["repeated"], w.ok("ada", "studio.make", ask)["revision"].clone(), m.calls()), (&json!(true), r["revision"].clone(), 3), "and its first key leads to it");
    assert_eq!(w.ok("ada", "studio.runs", json!({}))["runs"], json!([]));
    assert_eq!(w.ok("ada", "studio.list", json!({}))["projects"].as_array().unwrap().len(), 1);
}

#[test]
fn projects_are_found_by_the_model_that_made_them() {
    let m = Maker::default();
    rich(&m);
    let w = World::studio(&m, vec![]);
    let made = |model: &str| w.ok("ada", "studio.make", json!({"prompt": "a fox", "model": model}))["project"].clone();
    let (a, b) = (made("fake/a"), made("fake/b"));
    let ids = |i: Value| -> Vec<Value> { w.ok("ada", "studio.list", i)["projects"].as_array().unwrap().iter().map(|p| p["id"].clone()).collect() };
    assert_eq!((ids(json!({"model": "fake/a"})), ids(json!({"model": "fake/b", "q": "fox"}))), (vec![a], vec![b]));
    assert!(ids(json!({"model": "fake/c"})).is_empty());
}

/// Put away is out of sight for good, and changes nothing about the money: the key still leads to what may have been paid.
#[test]
fn an_unfinished_run_is_put_away_for_good_and_never_paid_again_for_that() {
    let m = Maker::default();
    let w = World::studio(&m, vec![]);
    m.next(Err(Error::internal("the line went dead")));
    let ask = json!({"key": "k", "prompt": "x"});
    w.call("ada", "studio.make", ask.clone()).unwrap_err();
    let runs = |who: &str| w.ok(who, "studio.runs", json!({}))["runs"].as_array().unwrap().clone();
    let run = runs("ada")[0]["id"].clone();
    assert_eq!(w.call("sam", "studio.dismiss", json!({"run": run})).unwrap_err().category, Category::NotFound);
    assert_eq!(runs("ada").len(), 1);
    for _ in 0..2 {
        assert_eq!(w.ok("ada", "studio.dismiss", json!({"run": run})), json!({}), "twice is once");
    }
    assert!(runs("ada").is_empty());
    let e = w.call("ada", "studio.make", ask).unwrap_err();
    assert_eq!((e.reason.as_deref(), &e.params["run"], m.calls()), (Some("studio.maybe_paid"), &run, 1));
    // an old screen that still shows it starts nothing
    assert_eq!(w.call("ada", "studio.again", json!({"run": run})).unwrap_err().category, Category::NotFound);
    assert_eq!(m.calls(), 1);
}

#[test]
fn only_what_has_ended_badly_is_put_away() {
    let m = Maker::default();
    let w = World::studio(&m, vec![]);
    let done = w.ok("ada", "studio.make", json!({"prompt": "x"}));
    assert_eq!(why(w.call("ada", "studio.dismiss", json!({"run": done["run"]}))), "studio.already_kept");
    let run = w.ok("ada", "studio.begin", json!({"asked": {"prompt": "slow"}}))["run"].clone();
    assert_eq!(why(w.call("ada", "studio.dismiss", json!({"run": run}))), "studio.running");
    w.clock.advance(16 * MINUTE);
    w.ok("ada", "studio.dismiss", json!({"run": run}));
    assert_eq!(w.ok("ada", "studio.runs", json!({}))["runs"], json!([]));
    // its pictures came after all: they are kept as ever
    let f = w.upload("ada", &png(1));
    assert_eq!(w.ok("ada", "studio.add", json!({"run": run, "files": [f]}))["revision"]["prompt"], "slow");
}

/// A second try took the place of the first. Put away, neither comes back, also when the second turns out to have cost nothing.
#[test]
fn what_a_run_stood_in_for_goes_away_with_it() {
    let m = Maker::default();
    let w = World::studio(&m, vec![]);
    m.next(Err(Error::internal("the line went dead")));
    w.call("ada", "studio.make", json!({"prompt": "x"})).unwrap_err();
    let first = w.ok("ada", "studio.runs", json!({}))["runs"][0]["id"].clone();
    let second = w.ok("ada", "studio.begin", json!({"again": first}))["run"].clone();
    w.clock.advance(16 * MINUTE);
    w.ok("ada", "studio.dismiss", json!({"run": second}));
    w.ok("ada", "studio.note", json!({"run": second, "state": "free"}));
    assert_eq!(w.ok("ada", "studio.runs", json!({}))["runs"], json!([]));
}
