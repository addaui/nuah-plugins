// SPDX-License-Identifier: Apache-2.0
//! Documents from before the blocks: nothing of them is lost or rewritten.
mod common;
use common::*;
use nuah_adapters::MemoryDb;
use nuah_docs::Docs;
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::Arc;

/// The plugin as it was at data version 1, and a way to put its records there.
struct Before;
impl Plugin for Before {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@nuah/docs", "version": "0.1.1", "namespaces": ["docs"],
            "defines": {"extension_points": {"docs.project": {"version": "1.0.0", "policy": "single", "input": {"type": "object"}}}},
            "events": {"docs.drafted": {}, "docs.saved": {}, "docs.approved": {}, "docs.archived": {}, "docs.restored": {}, "docs.removed": {}},
            "permissions": {"docs.write": {"default": ["member"]}}, "requires": {"capabilities": ["emit"]},
            "operations": {"docs.put": {"kind": "command", "permission": "docs.write", "input": {"type": "object"}}},
            "data": {"schema": serde_json::from_str::<Value>(include_str!("docs-1.json")).unwrap()}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.op("docs.put", |tx, i| {
            tx.put(i["c"].as_str().unwrap(), i["id"].as_str().unwrap(), i["body"].clone(), Expect::Any)?;
            Ok(json!({}))
        });
    }
}

/// The present plugin, whose upgrade stops once at its nth batch.
struct Stops(usize, AtomicUsize);
impl Plugin for Stops {
    fn manifest(&self) -> Manifest {
        Docs.manifest()
    }
    fn bind(&self, b: &mut Bindings) {
        Docs.bind(b)
    }
    fn upgrade(&self, to: u32, c: &str, batch: &mut Vec<(String, Value)>, tx: &mut Tx) -> Result<()> {
        Docs.upgrade(to, c, batch, tx)?;
        if self.1.fetch_add(1, SeqCst) + 1 == self.0 { Err(Error::internal("the power went")) } else { Ok(()) }
    }
}

const TEXT: &str = "# Plan\n\nSome *words*  \nand   more,\n\n\n* one\n* two\n\n<b>raw</b> ![x](/files/f1)\n";

fn old_store(more: usize) -> Arc<MemoryDb> {
    let db = Arc::new(MemoryDb::new());
    let w = World::on(db.clone(), Arc::new(Before)).unwrap_or_else(|p| panic!("{p:#?}"));
    let sam = who("sam");
    let put = |c: &str, id: &str, body: Value| w.call(&sam, "docs.put", json!({"c": c, "id": id, "body": body}));
    let item = |id: &str, n: usize, kind: &str, rev: i64, current: Value, draft: Value, archived: bool| {
        put("docs.items", id, json!({"project": "shop", "number": n, "kind": kind, "title": format!("Doc {n}"), "rev": rev, "current": current, "draft": draft, "archived": archived, "replaced_by": null,
            "links": [{"type": "tasks.task", "id": "t1"}], "created": 5, "updated": 1000 + n}))
    };
    let version = |id: &str, n: i64, text: &str, by: Value| {
        put("docs.versions", &format!("{id}.{n}"), json!({"project": "shop", "doc": id, "version": n, "title": format!("{id} {n}"), "text": text, "why": "because", "by": "sam", "by_agent": false, "approved_by": by, "at": 100 + n}))
    };
    item("yes", 1, "decision", 2, json!(1), Value::Null, false);
    version("yes", 1, TEXT, json!("sam"));
    item("draft", 2, "decision", 7, json!(1), json!({"title": "New name", "text": TEXT, "why": "again", "by": "sam", "by_agent": true, "at": 900}), false);
    version("draft", 1, "Old words.", json!("sam"));
    item("note", 3, "note", 3, json!(3), Value::Null, false);
    for n in 1..=3 {
        version("note", n, &format!("Words {n}\n"), Value::Null);
    }
    item("away", 4, "note", 1, json!(1), Value::Null, true);
    version("away", 1, "Archived.", Value::Null);
    put("docs.counters", "shop", json!({"next": 5 + more, "audience": null}));
    for n in 0..more {
        item(&format!("m{n:05}"), 5 + n, "decision", 1, Value::Null, json!({"title": "Many", "text": format!("Draft {n}"), "why": "", "by": "sam", "by_agent": false, "at": 1}), false);
    }
    db
}

#[test]
fn nothing_is_lost() {
    let db = old_store(0);
    let w = World::on(db, Arc::new(Docs)).unwrap_or_else(|p| panic!("{p:#?}"));
    let sam = who("sam");
    let before = w.stored("docs.versions");
    let get = |n: i64, more: Value| w.call(&sam, "docs.get", doc(&json!({"number": n}), more));
    let yes = get(1, json!({}));
    assert_eq!((&yes["text"], &yes["approved_by"], &yes["rev"], &yes["links"][0]["id"], &yes["current"], &yes["at"]), (&json!(TEXT), &json!("sam"), &json!(2), &json!("t1"), &json!(1), &json!(101)));
    let draft = get(2, json!({"draft": true}));
    assert_eq!((&draft["text"], &draft["title"], &draft["why"], &draft["by_agent"], &draft["draft_by_agent"], &draft["rev"], &draft["at"]), (&json!(TEXT), &json!("New name"), &json!("again"), &json!(true), &json!(true), &json!(7), &json!(900)));
    assert_eq!(get(2, json!({}))["text"], "Old words.");
    assert_eq!((1..=3).map(|n| get(3, json!({"version": n}))["text"].clone()).collect::<Vec<_>>(), ["Words 1\n", "Words 2\n", "Words 3\n"]);
    assert_eq!((get(3, json!({}))["text"].clone(), get(4, json!({}))["archived"].clone()), (json!("Words 3\n"), json!(true)));
    let out = w.call(&sam, "docs.export", json!({"project": "shop"}));
    assert_eq!(out["docs"].as_array().unwrap().iter().map(|d| d["versions"].as_array().unwrap().len()).collect::<Vec<_>>(), [1, 1, 3, 1]);
    assert_eq!((&out["docs"][1]["draft"]["text"], &out["docs"][0]["draft"]), (&json!(TEXT), &Value::Null));
    // it goes on as before: what binds is approved, and what was there is not written again
    w.call(&sam, "docs.approve", w.yes(&json!({"number": 2}), 7));
    assert_eq!(get(2, json!({}))["text"], TEXT);
    assert!(before.iter().all(|v| w.stored("docs.versions").contains(v)));
}

#[test]
fn an_old_version_reads_as_blocks_and_stays_as_it_is() {
    let w = World::on(old_store(0), Arc::new(Docs)).unwrap_or_else(|p| panic!("{p:#?}"));
    let sam = who("sam");
    let before = (w.stored("docs.versions"), w.stored("docs.items"), w.stored("docs.drafts"));
    let (a, b) = (w.blocks(&sam, &json!({"number": 1})), w.blocks(&sam, &json!({"number": 1})));
    assert_eq!(a["body"], b["body"]);
    assert_eq!(a["text"], TEXT);
    // nobody checked that its pictures are there, so they stay as they were written
    assert_eq!(a["body"]["blocks"].as_array().unwrap().iter().map(|b| b["type"].as_str().unwrap()).collect::<Vec<_>>(), ["heading", "paragraph", "bulletList", "element"]);
    assert_eq!((w.stored("docs.versions"), w.stored("docs.items"), w.stored("docs.drafts")), before);
}

#[test]
fn the_first_change_keeps_the_ids_that_were_shown() {
    let w = World::on(old_store(0), Arc::new(Docs)).unwrap_or_else(|p| panic!("{p:#?}"));
    let sam = who("sam");
    for n in [1, 3] {
        let shown = w.blocks(&sam, &json!({"number": n}));
        let mut b = shown["body"].clone();
        b["blocks"].as_array_mut().unwrap().push(para("bzzzzzzz9", "New."));
        w.call(&sam, "docs.write", doc(&json!({"number": n}), json!({"body": b, "base": shown["rev"]})));
        let now = w.call(&sam, "docs.get", doc(&json!({"number": n}), if n == 1 { json!({"blocks": true, "draft": true}) } else { json!({"blocks": true}) }));
        assert_eq!(ids(&now), [ids(&shown), vec!["bzzzzzzz9".into()]].concat());
        let had = &ids(&shown)[0];
        assert_eq!((&now["touched"][had], &now["touched"]["bzzzzzzz9"]), (&shown["touched"][had], &now["rev"]), "only the new block is new");
        assert!(now["text"].as_str().unwrap().ends_with("\n\nNew."));
    }
}

#[test]
fn a_second_start_changes_nothing() {
    let db = old_store(0);
    let all = |w: &World| ["docs.items", "docs.drafts", "docs.versions", "docs.counters"].map(|c| w.stored(c));
    let first = all(&World::on(db.clone(), Arc::new(Docs)).unwrap_or_else(|p| panic!("{p:#?}")));
    assert_eq!(all(&World::on(db, Arc::new(Docs)).unwrap_or_else(|p| panic!("{p:#?}"))), first);
}

#[test]
fn an_upgrade_that_stops_half_way_goes_on() {
    let (db, whole) = (old_store(600), old_store(600));
    let docs = Arc::new(Stops(3, AtomicUsize::new(0)));
    assert!(World::on(db.clone(), docs.clone()).is_err());
    let w = World::on(db, docs).unwrap_or_else(|p| panic!("{p:#?}"));
    let other = World::on(whole, Arc::new(Docs)).unwrap_or_else(|p| panic!("{p:#?}"));
    for c in ["docs.items", "docs.drafts", "docs.versions"] {
        assert_eq!(w.stored(c), other.stored(c), "{c}");
    }
    assert_eq!(w.stored("docs.drafts").len(), 601);
}

#[test]
fn what_was_before_the_upgrade_is_never_cleared() {
    let sam = who("sam");
    let w = World::on(old_store(0), Arc::new(Docs)).unwrap_or_else(|p| panic!("{p:#?}"));
    let n = json!({"number": 3});
    for i in 0..60 {
        w.call(&sam, "docs.write", doc(&n, json!({"base": 3 + i, "text": format!("New {i}")})));
    }
    let left: Vec<i64> = w.call(&sam, "docs.versions", doc(&n, json!({})))["versions"].as_array().unwrap().iter().map(|v| v["version"].as_i64().unwrap()).collect();
    assert_eq!((left.len(), &left[50..]), (53, &[3, 2, 1][..]));
    assert_eq!(w.call(&sam, "docs.get", doc(&n, json!({"version": 1})))["text"], "Words 1\n");
}

/// A note from before the blocks, of more of them than a document may have now.
fn long_note(blocks: usize) -> World {
    let db = Arc::new(MemoryDb::new());
    let w = World::on(db.clone(), Arc::new(Before)).unwrap_or_else(|p| panic!("{p:#?}"));
    let text = (0..blocks).map(|n| format!("Line {n}")).collect::<Vec<_>>().join("\n\n");
    let put = |c: &str, id: &str, body: Value| w.call(&who("sam"), "docs.put", json!({"c": c, "id": id, "body": body}));
    put("docs.items", "long", json!({"project": "shop", "number": 1, "kind": "note", "title": "Long", "rev": 1, "current": 1, "draft": null, "archived": false, "replaced_by": null, "links": [], "created": 5, "updated": 5}));
    put("docs.versions", "long.1", json!({"project": "shop", "doc": "long", "version": 1, "title": "Long", "text": text, "why": "", "by": "sam", "by_agent": false, "approved_by": null, "at": 5}));
    put("docs.counters", "shop", json!({"next": 2, "audience": null}));
    World::on(db, Arc::new(Docs)).unwrap_or_else(|p| panic!("{p:#?}"))
}

#[test]
fn a_document_that_was_too_long_before_can_be_changed_but_not_grow() {
    let (w, sam, n) = (long_note(2500), who("sam"), json!({"number": 1}));
    let shown = w.blocks(&sam, &n);
    let all = ids(&shown);
    assert_eq!(all.len(), 2500);
    // one word of it, and one block less
    let d = w.call(&sam, "docs.edit", doc(&n, json!({"changes": [{"op": "change", "id": all[7], "rev": shown["touched"][&all[7]], "find": "Line 7", "put": "A much longer line than before"}]})));
    let d = w.call(&sam, "docs.edit", doc(&n, json!({"changes": [{"op": "remove", "id": all[9], "rev": shown["touched"][&all[9]]}], "structure": d["structure"]})));
    // as a whole too
    let mut now = w.blocks(&sam, &n);
    assert_eq!((ids(&now).len(), now["text"].as_str().unwrap().contains("A much longer line than before")), (2499, true));
    now["body"]["blocks"].as_array_mut().unwrap().pop();
    let d2 = w.call(&sam, "docs.write", doc(&n, json!({"body": now["body"], "base": d["rev"]})));
    // what it lost it does not get back
    let more = json!({"changes": [{"op": "insert", "after": "start", "text": "One more"}], "structure": w.blocks(&sam, &n)["structure"]});
    let e = w.ask(&sam, "docs.edit", doc(&n, more)).unwrap_err();
    assert_eq!((e.reason.as_deref(), e.params["is"].clone()), (Some("docs.too_big"), json!(2499)));
    assert_eq!(w.why(&sam, "docs.write", doc(&n, json!({"text": "x\n\n".repeat(2499), "base": d2["rev"]}))), "docs.too_big");
}
