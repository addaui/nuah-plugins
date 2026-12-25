// SPDX-License-Identifier: Apache-2.0
//! Pictures kept elsewhere come into the studio: with their ids, as often as one likes, and only by the plugin an operator named.
mod common;
use common::*;
use nuah_files::{Files, FilesDb};
use nuah_kernel::*;
use nuah_pictures::PictureStudio;
use serde_json::{json, Value};
use std::sync::Arc;

/// Kept a person's pictures before, and brings over what the person's screen hands it.
struct Mover;
impl Plugin for Mover {
    fn manifest(&self) -> Manifest {
        let any = json!({"type": "object"});
        serde_json::from_value(json!({"id": "@test/old", "version": "1.0.0", "namespaces": ["old"], "requires": {"capabilities": ["call:@nuah/picture-studio:studio.admit", "call:@nuah/picture-studio:studio.import"]},
            "permissions": {"old.use": {"default": ["member"]}},
            "operations": {"old.move": {"kind": "outbound", "permission": "old.use", "input": any, "output": any}, "old.pass": {"kind": "outbound", "permission": "old.use", "input": any, "output": any}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.outbound("old.pass", |cx, _| cx.call_as_self("studio.admit", json!({})));
        b.outbound("old.move", |cx, i| {
            let pass = cx.call_as_self("studio.admit", json!({}))?["pass"].clone();
            cx.call("studio.import", json!({"pass": pass, "projects": i["projects"]}))
        });
    }
}

fn world(named: &[(&str, &str)]) -> World {
    World::with(vec![Arc::new(Files), Arc::new(FilesDb), Arc::new(PictureStudio), Arc::new(Mover)], &[], named)
}
const NAMED: &[(&str, &str)] = &[("studio.import", "plugin:@test/old")];

fn old(a: &str, b: &str) -> Value {
    json!({"id": "p1", "title": "Holiday", "favourite": true, "created": 1000, "updated": 5000, "revisions": [
        {"id": "r1", "files": [a], "prompt": "a beach", "model": "own/draw", "options": {"shape": "16:9", "seed": 4}, "cost": {"amount": 0.1, "currency": "USD"}, "accepted": a, "created": 1000},
        {"id": "r2", "parent": "r1", "files": [b, "lost"], "from": [a], "prompt": "at night", "model": "own/paint", "created": 5000}]})
}
fn everything(w: &World, n: &str) -> Value {
    let l = w.ok(n, "studio.list", json!({}));
    let all: Vec<Value> = l["projects"].as_array().unwrap().iter().map(|p| w.ok(n, "studio.get", json!({"id": p["id"]}))).collect();
    json!([l, all])
}

#[test]
fn a_project_comes_in_as_it_was_and_a_second_time_changes_nothing() {
    let w = world(NAMED);
    let (a, b) = (w.upload("ada", &png(1)), w.upload("ada", &png(2)));
    let r = w.ok("ada", "old.move", json!({"projects": [old(&a, &b)]}));
    assert_eq!(r, json!({"projects": 1, "revisions": 2, "known": 0, "missing": [{"revision": "r2", "file": "lost"}]}));
    let p = w.ok("ada", "studio.get", json!({"id": "p1"}));
    assert_eq!((&p["title"], &p["favourite"], &p["created"], &p["updated"], &p["cover"], &p["model"]), (&json!("Holiday"), &json!(true), &json!(1000), &json!(5000), &json!(a), &json!("own/paint")));
    assert_eq!(p["revisions"][0], json!({"id": "r1", "project": "p1", "n": 1, "files": [a], "origin": "made", "prompt": "a beach", "model": "own/draw", "options": {"shape": "16:9", "seed": 4}, "cost": {"amount": 0.1, "currency": "USD"}, "accepted": a, "created": 1000}));
    assert_eq!((&p["revisions"][1]["parent"], &p["revisions"][1]["files"], &p["revisions"][1]["n"]), (&json!("r1"), &json!([b]), &json!(2)));
    assert_eq!(why(w.call("ada", "files.delete", json!({"id": b}))), "kernel.still_used", "its pictures are held from now on");

    // the person goes on working, and the move runs again
    w.ok("ada", "studio.rename", json!({"id": "p1", "title": "Sea"}));
    w.ok("ada", "studio.add", json!({"project": "p1", "files": [a]}));
    let before = everything(&w, "ada");
    let r = w.ok("ada", "old.move", json!({"projects": [old(&a, &b)]}));
    assert_eq!((&r["projects"], &r["revisions"], &r["known"]), (&json!(0), &json!(0), &json!(1)));
    assert_eq!(everything(&w, "ada"), before);
    w.ok("ada", "studio.delete", json!({"id": "p1"}));
    w.ok("ada", "old.move", json!({"projects": [old(&a, &b)]}));
    assert_eq!(w.ok("ada", "studio.list", json!({}))["projects"], json!([]), "what was deleted stays away");
}

#[test]
fn a_project_in_pieces_is_seen_when_it_is_whole() {
    let w = world(NAMED);
    let (a, b) = (w.upload("ada", &png(1)), w.upload("ada", &png(2)));
    let (mut one, mut two) = (old(&a, &b), old(&a, &b));
    one["more"] = json!(true);
    one["revisions"].as_array_mut().unwrap().pop();
    two["revisions"].as_array_mut().unwrap().remove(0);
    for _ in 0..2 {
        w.ok("ada", "old.move", json!({"projects": [one]}));
        assert_eq!(w.ok("ada", "studio.list", json!({}))["projects"], json!([]));
        for (op, i) in [("studio.get", json!({"id": "p1"})), ("studio.delete", json!({"id": "p1"})), ("studio.revision", json!({"id": "r1"})), ("studio.add", json!({"project": "p1", "files": [a]}))] {
            assert_eq!(w.call("ada", op, i).unwrap_err().category, Category::NotFound, "{op}");
        }
    }
    w.ok("ada", "old.move", json!({"projects": [two]}));
    let whole = everything(&w, "ada");
    assert_eq!(whole[1][0]["revisions"].as_array().unwrap().iter().map(|r| r["n"].clone()).collect::<Vec<_>>(), [1, 2]);
    w.ok("ada", "old.move", json!({"projects": [one]}));
    assert_eq!(everything(&w, "ada"), whole);
}

#[test]
fn only_the_named_mover_brings_anything_in_and_only_for_who_it_works_for() {
    let nobody = world(&[]);
    assert_eq!(nobody.call("ada", "old.move", json!({"projects": []})).unwrap_err().category, Category::Denied, "until an operator names one");
    let w = world(NAMED);
    let a = w.upload("ada", &png(1));
    let projects = json!([old(&a, &a)]);
    for role in ["member", "admin"] {
        assert_eq!(w.core.call_as(&Identity::new("ada", "ada", &[role]), "studio.admit", json!({}), None).map(|_| ()).unwrap_err().category, Category::Denied);
    }
    assert_eq!(why(w.call("ada", "studio.import", json!({"pass": "x", "projects": projects}))), "studio.not_admitted");
    let pass = w.ok("ada", "old.pass", json!({}))["pass"].clone();
    assert_eq!(why(w.call("sam", "studio.import", json!({"pass": pass, "projects": projects}))), "studio.not_admitted", "a pass for ada is not one for sam");
    w.clock.advance(61 * 60_000);
    assert_eq!(why(w.call("ada", "studio.import", json!({"pass": pass, "projects": projects}))), "studio.not_admitted");
    w.ok("ada", "old.move", json!({"projects": projects}));
    assert_eq!(w.ok("sam", "studio.list", json!({}))["projects"], json!([]));
    let e = w.call("sam", "old.move", json!({"projects": [{"id": "p1", "title": "Mine now", "created": 1, "updated": 1, "revisions": []}]})).unwrap_err();
    assert!(matches!(e.category, Category::Denied | Category::Conflict), "{e:?}");
    assert_eq!(w.ok("ada", "studio.get", json!({"id": "p1"}))["title"], "Holiday");
}
