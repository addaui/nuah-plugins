// SPDX-License-Identifier: Apache-2.0
//! Documents hold blocks; their words are made from them.
mod common;
use common::*;
use nuah_kernel::*;
use serde_json::{json, Value};

fn too_big(w: &World, body: Value) -> (String, Value) {
    let e = w.ask(&who("sam"), "docs.write", json!({"project": "shop", "kind": "note", "title": "Big", "body": body})).expect_err("too big");
    (e.reason.unwrap_or_default(), e.params)
}

#[test]
fn words_and_blocks_are_one_document() {
    let (w, sam) = (World::new(), who("sam"));
    let n = w.call(&sam, "docs.write", json!({"project": "shop", "kind": "note", "title": "Made of blocks", "body": body(json!([
        {"type": "heading", "attrs": {"blockId": "baaaaaaa1", "level": 2}, "content": [{"type": "text", "text": "Goals"}]}, para("baaaaaaa2", "One.")]))}));
    let got = w.blocks(&sam, &n);
    assert_eq!((&got["text"], ids(&got)), (&json!("## Goals\n\nOne."), vec!["baaaaaaa1".to_string(), "baaaaaaa2".into()]));
    assert_eq!((&got["structure"], &got["head"], &got["touched"]), (&json!(1), &json!(1), &json!({"baaaaaaa1": 1, "baaaaaaa2": 1})));
    // without the asking the answer has none of it
    let plain = w.call(&sam, "docs.get", doc(&n, json!({})));
    assert!(["body", "structure", "head", "touched", "digest"].iter().all(|k| plain.get(*k).is_none()), "{plain}");
    let d = w.decision(&sam, "Made of words", "Read *this*.\n\n- [ ] do\n- [x] done");
    let got = w.blocks(&sam, &d);
    assert_eq!(got["text"], "Read *this*.\n\n- [ ] do\n- [x] done");
    assert_eq!(got["body"]["blocks"].as_array().unwrap().iter().map(|b| b["type"].as_str().unwrap()).collect::<Vec<_>>(), ["paragraph", "taskList"]);
    assert_eq!(got["digest"].as_str().unwrap().len(), 64);
}

#[test]
fn both_at_once_are_refused() {
    let (w, sam) = (World::new(), who("sam"));
    let e = w.ask(&sam, "docs.write", json!({"project": "shop", "kind": "note", "title": "Both", "text": "a", "body": body(json!([]))})).unwrap_err();
    assert_eq!(e.category, Category::Invalid);
    // a source that a caller sends counts for nothing: the words are always what the blocks say
    let mut b = body(json!([para("baaaaaaa1", "What it says.")]));
    b["sources"] = json!({"baaaaaaa1": "Something else."});
    let n = w.call(&sam, "docs.write", json!({"project": "shop", "kind": "note", "title": "Tricked", "body": b}));
    assert_eq!(w.blocks(&sam, &n)["text"], "What it says.");
}

#[test]
fn only_a_changed_block_loses_its_exact_source_and_gets_a_new_number() {
    let (w, sam) = (World::new(), who("sam"));
    let d = w.decision(&sam, "Signs", "One _word_.\n\nTwo __words__.\n\nThree.");
    let got = w.blocks(&sam, &d);
    assert_eq!(got["text"], "One _word_.\n\nTwo __words__.\n\nThree.");
    let mut b = got["body"].clone();
    b["blocks"][0]["content"][0]["text"] = json!("First ");
    // what an editor adds to every block is no change
    b["blocks"][1]["attrs"]["align"] = Value::Null;
    b["blocks"][1]["attrs"]["plugin"] = json!("@nuah/editor-basic");
    b["blocks"][1]["attrs"]["v"] = json!(1);
    w.call(&sam, "docs.write", doc(&d, json!({"body": b, "base": 1})));
    let now = w.blocks(&sam, &d);
    let id = ids(&now);
    assert_eq!(id, ids(&got));
    assert_eq!(now["text"], "First *word*.\n\nTwo __words__.\n\nThree.");
    assert_eq!((&now["touched"], &now["structure"], &now["head"]), (&json!({&id[0]: 2, &id[1]: 1, &id[2]: 1}), &json!(1), &json!(1)));
    // words written over it: a block that is there word for word, and only once, is still the same block
    w.call(&sam, "docs.write", doc(&d, json!({"text": "Three.\n\nFour.\n\nFour.", "title": "Signs of text", "base": 2})));
    let words = w.blocks(&sam, &d);
    assert_eq!((&ids(&words)[0], &words["touched"][&id[2]], &words["structure"], &words["head"]), (&id[2], &json!(1), &json!(3), &json!(3)));
    assert!(!id.contains(&ids(&words)[1]) && ids(&words)[1] != ids(&words)[2]);
}

#[test]
fn the_list_never_loads_a_draft() {
    let (w, sam) = (World::new(), who("sam"));
    let long = "Many words here. ".repeat(6000);
    for n in 0..200 {
        w.call(&sam, "docs.write", json!({"project": "shop", "kind": "decision", "title": format!("Draft {n}"), "body": body(json!([para("baaaaaaa1", &long[..99_999])]))}));
    }
    let t = std::time::Instant::now();
    let got = w.list(&sam);
    assert_eq!(got["docs"].as_array().unwrap().len(), 200);
    assert!(got.to_string().len() < 100_000 && got["docs"][0]["draft"] == true, "{}", got.to_string().len());
    assert!(t.elapsed().as_millis() < 500, "{:?}", t.elapsed());
    // nor does the store give them to it
    assert!(w.stored("docs.items").iter().all(|(_, b)| b.to_string().len() < 1000));
}

#[test]
fn an_empty_document_is_the_persons_to_make_and_nobody_approves_one() {
    let (w, sam, [agent, ..]) = (World::new(), who("sam"), others());
    let new = json!({"project": "shop", "kind": "decision", "title": "Later", "body": body(json!([]))});
    let d = w.call(&sam, "docs.write", new.clone());
    assert_eq!(w.blocks(&sam, &d)["text"], "");
    assert_eq!(w.why(&sam, "docs.approve", doc(&d, json!({"rev": 1}))), "docs.empty");
    assert_eq!(w.ask(&agent, "docs.write", new).unwrap_err().category, Category::Invalid);
    // empty lines are no words either
    w.call(&sam, "docs.write", doc(&d, json!({"body": body(json!([{"type": "paragraph", "attrs": {"blockId": "baaaaaaa1"}}])), "base": 1})));
    assert_eq!(w.why(&sam, "docs.approve", doc(&d, json!({"rev": 2}))), "docs.empty");
}

#[test]
fn every_limit_is_refused_with_its_name() {
    let w = World::new();
    let many = |n: usize| Value::Array((0..n).map(|i| para(&format!("b{i:08}"), "x")).collect());
    assert_eq!(too_big(&w, body(many(2001))), ("docs.too_big".into(), json!({"limit": "blocks", "most": 2000, "is": 2001})));
    let (why, p) = too_big(&w, body(json!([para("baaaaaaa1", &"x".repeat(100_001))])));
    assert_eq!((why.as_str(), &p["limit"], &p["most"], &p["is"]), ("docs.too_big", &json!("characters"), &json!(100_000), &json!(100_001)));
    let heavy = json!({"type": "element", "attrs": {"blockId": "baaaaaaa1", "kind": "@x/y/z", "v": 1, "plugin": "@x/y", "data": {"rows": "x".repeat(1_000_001)}, "fallback": null}});
    let (why, p) = too_big(&w, body(json!([heavy])));
    assert_eq!((why.as_str(), &p["limit"], &p["most"]), ("docs.too_big", &json!("bytes"), &json!(1_000_000)));
    let mut deep = json!({"type": "paragraph"});
    for _ in 0..25 {
        deep = json!({"type": "blockquote", "content": [deep]});
    }
    assert!(!w.ask(&who("sam"), "docs.write", json!({"project": "shop", "kind": "note", "title": "Deep", "body": body(json!([deep]))})).unwrap_err().message.is_empty());
    for bad in [json!({}), json!({"format": 2, "blocks": []}), json!({"format": 1}), body(json!(["x"])), body(json!([{"type": "text", "text": "loose"}])),
        body(json!([{"type": "paragraph", "content": [{"type": "text", "text": "go", "marks": [{"type": "link", "attrs": {"href": "javascript:alert(1)"}}]}]}]))] {
        assert_eq!(too_big(&w, bad.clone()).0, "docs.bad_body", "{bad}");
    }
    assert_eq!(w.list(&who("sam"))["docs"], json!([]));
    // words are measured the same way
    let e = w.ask(&who("sam"), "docs.write", json!({"project": "shop", "kind": "note", "title": "Lines", "text": "x\n\n".repeat(2001)})).unwrap_err();
    assert_eq!(e.reason.as_deref(), Some("docs.too_big"));
}

#[test]
fn an_unknown_element_is_kept_untouched() {
    let (w, sam) = (World::new(), who("sam"));
    let odd = json!({"type": "element", "attrs": {"blockId": "baaaaaaa1", "kind": "@who/knows/thing", "v": 7, "plugin": "@who/knows", "data": {"a": [1, {"b": null}], "source": "x"}, "fallback": {"text": "A thing"}}});
    let n = w.call(&sam, "docs.write", json!({"project": "shop", "kind": "note", "title": "Odd", "body": body(json!([odd]))}));
    let got = w.blocks(&sam, &n);
    assert_eq!((&got["body"]["blocks"][0], &got["text"]), (&odd, &json!("[element @who/knows/thing: A thing]")));
}

#[test]
fn repeated_ids_are_made_new() {
    let (w, sam) = (World::new(), who("sam"));
    let mut bare = para("", "four");
    bare.as_object_mut().unwrap().remove("attrs");
    let n = w.call(&sam, "docs.write", json!({"project": "shop", "kind": "note", "title": "Twice", "body": body(json!([para("baaaaaaa1", "one"), para("baaaaaaa1", "two"), para("Not An Id", "three"), bare]))}));
    let id = ids(&w.blocks(&sam, &n));
    assert_eq!(id[0], "baaaaaaa1");
    assert!(id.iter().all(|i| i.len() == 9 && i.starts_with('b')) && id.iter().collect::<std::collections::BTreeSet<_>>().len() == 4, "{id:?}");
}

#[test]
fn a_version_keeps_the_blocks_and_what_was_approved() {
    let (w, sam) = (World::new(), who("sam"));
    let d = w.decision(&sam, "Host", "On our server.");
    let draft = w.blocks(&sam, &d);
    w.call(&sam, "docs.approve", doc(&d, json!({"rev": 1})));
    let got = w.blocks(&sam, &d);
    assert_eq!((&got["shown"], &got["body"], &got["digest"], &got["touched"]), (&json!("current"), &draft["body"], &draft["digest"], &draft["touched"]));
    let v = &w.stored("docs.versions")[0].1;
    assert_eq!((&v["digest"], &v["rev"], &v["auto"]), (&draft["digest"], &json!(1), &json!(false)));
    // the next draft goes on from there: same blocks, and a changed one has a number nobody has read
    let mut b = got["body"].clone();
    b["blocks"][0]["content"][0]["text"] = json!("Elsewhere.");
    w.call(&sam, "docs.write", doc(&d, json!({"body": b, "base": 2})));
    let next = w.blocks(&sam, &json!({"number": d["number"]}));
    assert_eq!(next["text"], "On our server.", "what counts is still the version");
    let next = w.call(&sam, "docs.get", doc(&d, json!({"blocks": true, "draft": true})));
    assert_eq!((ids(&next), &next["touched"][&ids(&next)[0]]), (ids(&draft), &json!(3)));
}
