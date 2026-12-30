// SPDX-License-Identifier: Apache-2.0
//! A picture in a document is a file of the person's, and the document holds on to it.
mod common;
use common::*;
use nuah_adapters::MemoryDb;
use nuah_docs::Docs;
use nuah_files::{Files, FilesDb};
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::Arc;

fn world() -> World {
    World::with(Arc::new(MemoryDb::new()), Arc::new(Docs), vec![Arc::new(Files), Arc::new(FilesDb)]).unwrap_or_else(|p| panic!("start failed: {p:#?}"))
}
fn file(w: &World, me: &Identity, source: Option<&str>) -> String {
    let mut i = json!({"name": "a.png", "data": "iVBORw0KGgoAAAAN"});
    if let Some(s) = source {
        i["source"] = json!({"kind": "chat", "id": s});
    }
    w.call(me, "files.put", i)["id"].as_str().unwrap().to_string()
}
fn shows(id: &str) -> String {
    format!("Look:\n\n![A cat](/files/{id})")
}
fn delete(w: &World, me: &Identity, id: &str) -> std::result::Result<(), String> {
    w.ask(me, "files.delete", json!({"id": id})).map(|_| ()).map_err(|e| e.reason.unwrap_or(format!("{:?}", e.category)))
}

#[test]
fn a_picture_stays_while_any_version_shows_it() {
    let (w, sam) = (world(), who("sam"));
    let id = file(&w, &sam, None);
    let d = w.decision(&sam, "Plan", &shows(&id));
    assert_eq!(delete(&w, &sam, &id), Err("files.in_use".into()), "a draft holds it");
    let d = w.call(&sam, "docs.approve", w.yes(&d, d["rev"].clone()));
    let d = w.call(&sam, "docs.write", doc(&d, json!({"base": d["rev"], "text": "No picture."})));
    assert_eq!(delete(&w, &sam, &id), Err("files.in_use".into()), "the version that counts holds it");
    let d = w.call(&sam, "docs.approve", w.yes(&d, d["rev"].clone()));
    assert_eq!(delete(&w, &sam, &id), Err("files.in_use".into()), "an older version holds it");
    assert_eq!(w.call(&sam, "files.read", json!({"id": id, "index": 0}))["data"], "iVBORw0KGgoAAAAN");
    w.call(&sam, "docs.remove", doc(&d, json!({})));
    assert_eq!(delete(&w, &sam, &id), Ok(()));
}

#[test]
fn a_picture_goes_when_the_only_draft_that_showed_it_does() {
    let (w, sam) = (world(), who("sam"));
    let id = file(&w, &sam, None);
    let d = w.decision(&sam, "Plan", &shows(&id));
    w.call(&sam, "docs.draft.drop", doc(&d, json!({"rev": d["rev"]})));
    assert_eq!(delete(&w, &sam, &id), Ok(()));
}

#[test]
fn a_picture_only_a_recovery_point_shows_stays() {
    let (w, sam) = (world(), who("sam"));
    let id = file(&w, &sam, None);
    let d = w.decision(&sam, "Plan", &shows(&id));
    w.call(&sam, "docs.edit", doc(&d, json!({"changes": [{"op": "remove", "id": ids(&w.blocks(&sam, &d))[1], "rev": 1}], "structure": 1})));
    assert!(w.stored("docs.points").is_empty());
    let id2 = file(&w, &sam, None);
    let d = w.call(&sam, "docs.write", doc(&d, json!({"base": 2, "text": shows(&id2)})));
    w.call(&sam, "docs.write", doc(&d, json!({"base": 3, "text": "None."})));
    assert_eq!((delete(&w, &sam, &id), delete(&w, &sam, &id2)), (Ok(()), Err("files.in_use".into())));
}

#[test]
fn a_chat_goes_and_leaves_the_pictures_a_document_shows() {
    let (w, sam) = (world(), who("sam"));
    let (a, b, c) = (file(&w, &sam, Some("t1")), file(&w, &sam, Some("t1")), file(&w, &sam, Some("t1")));
    w.note(&sam, "Notes", &shows(&b));
    let gone = || w.call(&sam, "files.delete_source", json!({"source": {"kind": "chat", "id": "t1"}}));
    assert_eq!(gone(), json!({"removed": 2, "kept": 1}));
    assert_eq!(gone(), json!({"removed": 0, "kept": 1}));
    for (id, there) in [(a, false), (b, true), (c, false)] {
        assert_eq!(w.ask(&sam, "files.info", json!({"id": id})).is_ok(), there);
    }
}

#[test]
fn nobody_shows_a_picture_that_is_not_theirs() {
    let (w, sam, kim) = (world(), who("sam"), who("kim"));
    let (hers, mine) = (file(&w, &kim, None), file(&w, &sam, None));
    let made = |text: String| w.ask(&sam, "docs.write", json!({"project": "shop", "kind": "note", "title": "x", "text": text})).map_err(|e| (e.category, e.reason, e.message));
    let (foreign, nowhere) = (made(shows(&hers)).unwrap_err(), made(shows("nowhere")).unwrap_err());
    assert_eq!(foreign, nowhere, "a foreign picture is as absent as none");
    assert_eq!(foreign.1.as_deref(), Some("docs.no_picture"));
    assert_eq!(w.list(&sam)["docs"], json!([]), "nothing is kept");
    let d = made(shows(&mine)).unwrap();
    let e = w.ask(&sam, "docs.edit", doc(&d, json!({"changes": [{"op": "insert", "after": "start", "text": format!("![x](/files/{hers})")}], "structure": 1})));
    assert_eq!(e.unwrap_err().reason.as_deref(), Some("docs.no_picture"));
    // one hidden inside a list is found as well
    let deep = json!([{"type": "bulletList", "content": [{"type": "listItem", "content": [{"type": "element", "attrs": {"kind": "@nuah/editor-image/image", "v": 1, "plugin": "@nuah/editor-image", "data": {"file": hers}, "fallback": null}}]}]}]);
    let e = w.ask(&sam, "docs.write", json!({"project": "shop", "kind": "note", "title": "x", "body": body(deep)}));
    assert_eq!(e.unwrap_err().reason.as_deref(), Some("docs.no_picture"));
}

#[test]
fn documents_work_where_there_are_no_files() {
    let (w, sam) = (World::new(), who("sam"));
    w.note(&sam, "Notes", "Words.");
    assert_eq!(w.why(&sam, "docs.write", json!({"project": "shop", "kind": "note", "title": "x", "text": shows("a1")})), "docs.no_picture");
}

#[test]
fn what_a_document_said_of_a_picture_before_the_blocks_holds_nothing() {
    let (w, sam) = (World::new(), who("sam"));
    // inside a sentence a picture is only words
    let d = w.note(&sam, "Notes", "See ![x](/files/a1) here.");
    assert_eq!(w.blocks(&sam, &d)["text"], "See ![x](/files/a1) here.");
    let _: Value = d;
}
