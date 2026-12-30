// SPDX-License-Identifier: Apache-2.0
//! One block at a time, by a person who sends blocks and an agent that sends words.
mod common;
use common::*;
use nuah_kernel::*;
use serde_json::{json, Value};

const TEXT: &str = "# Goals\n\nOne _word_.\n\n- a\n- b\n- c\n- d\n\nLast.";

struct Page<'a>(&'a World, Value, Value);
impl<'a> Page<'a> {
    fn new(w: &'a World, text: &str) -> Page<'a> {
        let d = w.decision(&who("sam"), "Plan", text);
        let got = w.blocks(&who("sam"), &d);
        Page(w, d, got)
    }
    fn id(&self, n: usize) -> String {
        ids(&self.2)[n].clone()
    }
    fn try_edit(&self, me: &Identity, more: Value) -> Result<Value> {
        self.0.ask(me, "docs.edit", doc(&self.1, more))
    }
    fn edit(&self, me: &Identity, more: Value) -> Value {
        self.try_edit(me, more).unwrap_or_else(|e| panic!("{e:?}"))
    }
    /// Why it was refused, and what it says about it. Nothing may have changed.
    fn no(&self, me: &Identity, more: Value) -> (String, Value) {
        let kept = ["docs.items", "docs.drafts", "docs.versions"].map(|c| self.0.stored(c));
        let told = self.0.told().len();
        let e = self.try_edit(me, more.clone()).expect_err(&more.to_string());
        assert_eq!(["docs.items", "docs.drafts", "docs.versions"].map(|c| self.0.stored(c)), kept);
        assert_eq!(self.0.told().len(), told);
        (e.reason.unwrap_or(format!("{:?}", e.category)), e.params)
    }
    fn now(&self) -> Value {
        self.0.blocks(&who("sam"), &self.1)
    }
}
fn agent() -> Identity {
    let [a, ..] = others();
    a
}

#[test]
fn the_agent_changes_one_block_while_the_person_writes_another() {
    let (w, sam) = (World::new(), who("sam"));
    let p = Page::new(&w, TEXT);
    let mine = p.edit(&sam, json!({"changes": [{"op": "replace", "id": p.id(3), "rev": 1, "node": {"type": "paragraph", "attrs": {"blockId": p.id(3)}, "content": [{"type": "text", "text": "My end."}]}}]}));
    assert_eq!((&mine["rev"], &mine["touched"], &mine["structure"], &mine["made"]), (&json!(2), &json!({p.id(3): 2}), &json!(1), &json!([])));
    // the agent read before that
    let its = p.edit(&agent(), json!({"changes": [{"op": "replace", "id": p.id(1), "rev": 1, "text": "Two words."}]}));
    assert_eq!((&its["rev"], &its["draft_by_agent"]), (&json!(3), &json!(true)));
    let now = p.now();
    assert_eq!(now["text"], "# Goals\n\nTwo words.\n\n- a\n- b\n- c\n- d\n\nMy end.");
    assert_eq!((ids(&now), &now["digest"]), (ids(&p.2), &its["digest"]));
}

#[test]
fn the_same_block_twice_is_a_conflict_and_names_it() {
    let (w, sam) = (World::new(), who("sam"));
    let p = Page::new(&w, TEXT);
    p.edit(&sam, json!({"changes": [{"op": "change", "id": p.id(3), "rev": 1, "find": "Last", "put": "Final"}]}));
    let (why, about) = p.no(&agent(), json!({"changes": [{"op": "change", "id": p.id(1), "rev": 1, "find": "One", "put": "Two"}, {"op": "replace", "id": p.id(3), "rev": 1, "text": "x"}]}));
    assert_eq!((why.as_str(), about), ("docs.stale", json!({"change": 1, "id": p.id(3), "rev": 2})));
    // two changes of one block in one edit, too: which of them was meant?
    let twice = json!([{"op": "replace", "id": p.id(1), "rev": 1, "text": "x"}, {"op": "remove", "id": p.id(1), "rev": 1}]);
    assert_eq!(p.no(&agent(), json!({"changes": twice, "structure": 1})).0, "docs.twice");
    // several small ones are fine, each sees what the one before did
    let small = json!([{"op": "change", "id": p.id(1), "rev": 1, "find": "One", "put": "Two"}, {"op": "change", "id": p.id(1), "rev": 1, "find": "Two _word_", "put": "Two words"}]);
    p.edit(&agent(), json!({"changes": small}));
    assert!(p.now()["text"].as_str().unwrap().contains("Two words."));
}

#[test]
fn a_block_that_moved_meanwhile_takes_no_insertion() {
    let (w, sam) = (World::new(), who("sam"));
    let p = Page::new(&w, TEXT);
    let moved = p.edit(&sam, json!({"changes": [{"op": "move", "id": p.id(3), "rev": 1, "after": "start"}], "structure": 1}));
    assert_eq!((&moved["structure"], ids(&p.now())), (&json!(2), vec![p.id(3), p.id(0), p.id(1), p.id(2)]));
    for (n, c) in [json!({"op": "insert", "after": p.id(3), "text": "x"}), json!({"op": "remove", "id": p.id(1), "rev": 1}), json!({"op": "move", "id": p.id(1), "rev": 1, "before": "end"})].into_iter().enumerate() {
        for old in [json!({"changes": [c], "structure": 1}), json!({"changes": [c]})] {
            assert_eq!(p.no(&agent(), old).0, "docs.stale", "{n}");
        }
    }
    let made = p.edit(&agent(), json!({"changes": [{"op": "insert", "before": p.id(1), "text": "## New\n\nWords."}, {"op": "insert", "before": "end", "text": "The end."}, {"op": "remove", "id": p.id(0), "rev": 1}], "structure": 2}));
    let new: Vec<String> = made["made"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
    assert_eq!(ids(&p.now()), [p.id(3), new[0].clone(), new[1].clone(), p.id(1), p.id(2), new[2].clone()]);
    assert_eq!(made["touched"], json!({&new[0]: 3, &new[1]: 3, &new[2]: 3}));
}

#[test]
fn one_bad_change_leaves_everything_as_it_was() {
    let w = World::new();
    let p = Page::new(&w, TEXT);
    let good = json!({"op": "change", "id": p.id(1), "rev": 1, "find": "One", "put": "Two"});
    for (bad, why) in [
        (json!({"op": "replace", "id": "b00000000", "rev": 1, "text": "x"}), "docs.no_block"), (json!({"op": "insert", "after": "b00000000", "text": "x"}), "docs.no_block"),
        (json!({"op": "move", "id": p.id(0), "rev": 1, "after": p.id(0)}), "docs.bad_change"), (json!({"op": "insert", "text": "x"}), "docs.bad_change"), (json!({"op": "insert", "after": "start", "before": "end", "text": "x"}), "docs.bad_change"),
        (json!({"op": "replace", "id": p.id(0), "rev": 1}), "docs.bad_change"), (json!({"op": "replace", "id": p.id(0), "rev": 1, "text": "x", "node": {"type": "paragraph"}}), "docs.bad_change"),
        (json!({"op": "change", "id": p.id(0), "rev": 1, "find": "", "put": "x"}), "docs.bad_change"), (json!({"op": "replace", "id": p.id(0), "rev": 1, "node": {"type": "text", "text": "x"}}), "docs.bad_body"),
        (json!({"op": "insert", "after": "start", "text": "  \n"}), "docs.bad_change"), (json!({"op": "insert", "after": "start", "nodes": []}), "docs.bad_change"),
        (json!({"op": "insert", "after": "start", "nodes": [para(&p.id(0), "taken")]}), "docs.bad_change"), (json!({"op": "insert", "after": "start", "text": "x\n\n".repeat(1999)}), "docs.too_big"),
        // what is removed is no place to put something
        (json!({"op": "insert", "after": p.id(2), "text": "x"}), "docs.no_block"),
    ] {
        let first = if why == "docs.no_block" && bad["after"] == json!(p.id(2)) { json!({"op": "remove", "id": p.id(2), "rev": 1}) } else { good.clone() };
        let (got, about) = p.no(&agent(), json!({"changes": [first, bad.clone()], "structure": 1}));
        assert_eq!(got, why, "{bad}");
        assert!(why == "docs.too_big" || about["change"] == 1, "{about}");
    }
    assert_eq!(p.no(&agent(), json!({"changes": []})).0, "Invalid");
}

#[test]
fn the_title_and_the_reason_have_a_number_of_their_own() {
    let (w, sam) = (World::new(), who("sam"));
    let p = Page::new(&w, TEXT);
    let named = p.edit(&sam, json!({"title": "  New plan ", "head": 1}));
    assert_eq!((&named["title"], &named["head"], &named["structure"]), (&json!("New plan"), &json!(2), &json!(1)));
    for bad in [json!({"why": "x", "head": 1}), json!({"why": "x"})] {
        assert_eq!(p.no(&agent(), bad), ("docs.stale".into(), json!({"head": 2})));
    }
    assert_eq!(p.no(&agent(), json!({"title": "  ", "head": 2})).0, "Invalid");
    // writing goes on beside it
    p.edit(&agent(), json!({"changes": [{"op": "change", "id": p.id(1), "rev": 1, "find": "One", "put": "Two"}]}));
    assert_eq!(p.now()["why"], "because");
}

#[test]
fn words_that_stand_twice_are_not_replaced() {
    let w = World::new();
    let p = Page::new(&w, "It is what it is.");
    for (find, times) in [("is", 2), ("was", 0), ("It is what it is. ", 0)] {
        let (why, about) = p.no(&agent(), json!({"changes": [{"op": "change", "id": p.id(0), "rev": 1, "find": find, "put": "x"}]}));
        assert_eq!((why.as_str(), &about["times"]), ("docs.not_found_once", &json!(times)), "{find}");
    }
    p.edit(&agent(), json!({"changes": [{"op": "change", "id": p.id(0), "rev": 1, "find": "It is", "put": "**This** is"}]}));
    assert_eq!(p.now()["text"], "**This** is what it is.");
}

#[test]
fn half_a_list_is_asked_for_twice() {
    let (w, sam) = (World::new(), who("sam"));
    let p = Page::new(&w, &format!("{TEXT}\n\n| h |\n| --- |\n| 1 |\n| 2 |\n| 3 |"));
    let short = json!({"op": "replace", "id": p.id(2), "rev": 1, "text": "- a"});
    let (why, about) = p.no(&agent(), json!({"changes": [short]}));
    assert_eq!((why.as_str(), &about["before"], &about["after"]), ("docs.shorter", &json!(4), &json!(1)));
    assert_eq!(p.no(&agent(), json!({"changes": [{"op": "replace", "id": p.id(4), "rev": 1, "text": "| h |\n| --- |"}]})).0, "docs.shorter");
    assert_eq!(p.no(&agent(), json!({"changes": [{"op": "replace", "id": p.id(2), "rev": 1, "text": "a"}]})).0, "docs.shorter");
    p.edit(&agent(), json!({"changes": [{"op": "replace", "id": p.id(2), "rev": 1, "text": "- a\n- b"}]}));
    let mut sure = json!({"op": "replace", "id": p.id(2), "rev": 2, "text": "- a"});
    sure["shorter"] = json!(true);
    p.edit(&agent(), json!({"changes": [sure]}));
    // the person sees what they do
    p.edit(&sam, json!({"changes": [{"op": "replace", "id": p.id(4), "rev": 1, "node": para("x", "no table")}]}));
}

#[test]
fn one_block_stays_one_block() {
    let w = World::new();
    let p = Page::new(&w, TEXT);
    let (why, about) = p.no(&agent(), json!({"changes": [{"op": "replace", "id": p.id(1), "rev": 1, "text": "One.\n\nTwo."}]}));
    assert_eq!((why.as_str(), &about["blocks"]), ("docs.one_block", &json!(2)));
    assert_eq!(p.no(&agent(), json!({"changes": [{"op": "replace", "id": p.id(1), "rev": 1, "text": " "}]})).1["blocks"], 0);
    assert_eq!(p.no(&agent(), json!({"changes": [{"op": "change", "id": p.id(1), "rev": 1, "find": "One", "put": "One.\n\nTwo"}]})).1["blocks"], 2);
}

#[test]
fn a_replaced_block_keeps_what_words_cannot_say() {
    let (w, sam) = (World::new(), who("sam"));
    let n = w.call(&sam, "docs.write", json!({"project": "shop", "kind": "note", "title": "Rich", "body": body(json!([
        {"type": "paragraph", "attrs": {"blockId": "baaaaaaa1", "align": "center"}, "content": [{"type": "text", "text": "Middle."}]},
        {"type": "element", "attrs": {"blockId": "baaaaaaa2", "kind": "@nuah/mermaid/diagram", "v": 1, "plugin": "@nuah/mermaid", "data": {"source": "flowchart LR\n A-->B", "theme": "forest"}, "fallback": null}},
        {"type": "element", "attrs": {"blockId": "baaaaaaa3", "kind": "@who/knows/thing", "v": 1, "plugin": "@who/knows", "data": {}, "fallback": null}}]))}));
    let edit = |c: Value, rev: i64| w.ask(&agent(), "docs.edit", doc(&n, json!({"changes": [c], "structure": rev})));
    edit(json!({"op": "replace", "id": "baaaaaaa1", "rev": 1, "text": "Still middle."}), 1).unwrap();
    edit(json!({"op": "change", "id": "baaaaaaa2", "rev": 1, "find": "A-->B", "put": "A-->C"}), 1).unwrap();
    assert_eq!(edit(json!({"op": "replace", "id": "baaaaaaa3", "rev": 1, "text": "x"}), 1).unwrap_err().reason.as_deref(), Some("docs.only_whole"));
    let got = w.blocks(&sam, &n);
    assert_eq!((&got["body"]["blocks"][0]["attrs"]["align"], &got["body"]["blocks"][1]["attrs"]["data"]), (&json!("center"), &json!({"source": "flowchart LR\n A-->C", "theme": "forest"})));
    // another kind of block is another thing
    edit(json!({"op": "replace", "id": "baaaaaaa1", "rev": 2, "text": "## Heading"}), 1).unwrap();
    assert_eq!(w.blocks(&sam, &n)["body"]["blocks"][0]["attrs"]["level"], 2);
    edit(json!({"op": "remove", "id": "baaaaaaa3", "rev": 1}), 1).unwrap();
}

#[test]
fn only_the_changed_block_loses_its_exact_source() {
    let w = World::new();
    let p = Page::new(&w, "One _a_.\n\nTwo _b_.\n\nThree _c_.");
    p.edit(&agent(), json!({"changes": [{"op": "replace", "id": p.id(1), "rev": 1, "text": "Two __B__."}, {"op": "remove", "id": p.id(2), "rev": 1}], "structure": 1}));
    let now = p.now();
    assert_eq!(now["text"], "One _a_.\n\nTwo __B__.");
    assert_eq!(now["body"]["sources"].as_object().unwrap().len(), 2, "no source of a block that is gone");
}

#[test]
fn a_document_that_counts_gets_a_draft_from_what_counts() {
    let (w, sam) = (World::new(), who("sam"));
    let p = Page::new(&w, TEXT);
    w.call(&sam, "docs.approve", doc(&p.1, json!({"rev": 1})));
    let row = p.edit(&agent(), json!({"changes": [{"op": "change", "id": p.id(3), "rev": 1, "find": "Last", "put": "New"}]}));
    assert_eq!((&row["draft"], &row["current"]), (&json!(true), &json!(1)));
    assert!(w.call(&sam, "docs.get", doc(&p.1, json!({})))["text"].as_str().unwrap().ends_with("Last."));
    let away = w.note(&sam, "Away", "x");
    w.call(&sam, "docs.archive", doc(&away, json!({})));
    assert_eq!(w.why(&sam, "docs.edit", doc(&away, json!({"title": "y", "head": 1}))), "docs.archived");
}

#[test]
fn blocks_come_whole_and_in_pages() {
    let (w, sam) = (World::new(), who("sam"));
    let text = (0..600).map(|n| format!("Paragraph {n} {}", "word ".repeat(n % 40).trim())).collect::<Vec<_>>().join("\n\n");
    let big = format!("{text}\n\n```\n{}\n```\n\nEnd.", "x".repeat(9000));
    let p = Page::new(&w, &big);
    let (mut seen, mut after, mut larger, mut pages) = (vec![], Value::Null, vec![], 0);
    loop {
        let mut ask = json!({"draft": true, "rev": 1});
        if !after.is_null() {
            ask["after"] = after;
        }
        let got = w.call(&sam, "docs.blocks", doc(&p.1, ask));
        pages += 1;
        let list = got["blocks"].as_array().unwrap();
        assert!(list.iter().map(|b| b["text"].as_str().unwrap().chars().count()).sum::<usize>() <= 7000);
        seen.extend(list.iter().map(|b| b["id"].as_str().unwrap().to_string()));
        if let Some(l) = got.get("larger").filter(|l| !l.is_null()) {
            larger.push(l.clone());
            seen.push(l["id"].as_str().unwrap().to_string());
        }
        after = got["next"].clone();
        if after.is_null() {
            break;
        }
    }
    assert_eq!(seen, ids(&p.2));
    assert_eq!((larger.len(), &larger[0]["characters"], &larger[0]["id"]), (1, &json!(9008), &json!(p.id(600))));
    assert!(pages > 5 && pages < 20, "{pages}");
    // more room, or a look at a slice of it, gives it
    let got = w.call(&sam, "docs.blocks", doc(&p.1, json!({"ids": [p.id(600), p.id(0)], "room": 20000})));
    assert_eq!(got["blocks"].as_array().unwrap().iter().map(|b| b["id"].clone()).collect::<Vec<_>>(), [json!(p.id(0)), json!(p.id(600))]);
    let cut = w.call(&sam, "docs.blocks", doc(&p.1, json!({"ids": [p.id(600)], "from": 6000})));
    assert_eq!((cut["blocks"].as_array().unwrap().len(), &cut["larger"]["from"], cut["larger"]["text"].as_str().unwrap().len()), (0, &json!(6000), 3008));
    p.edit(&sam, json!({"title": "x", "head": 1}));
    assert_eq!(w.why(&sam, "docs.blocks", doc(&p.1, json!({"rev": 1}))), "docs.stale");
}

#[test]
fn a_section_ends_at_the_next_heading_of_its_level() {
    let (w, sam) = (World::new(), who("sam"));
    let p = Page::new(&w, "# One\n\na\n\n## Two\n\nb\n\n### Three\n\nc\n\n## Four\n\nd\n\n# Five\n\ne");
    let section = |n: usize| w.call(&sam, "docs.blocks", doc(&p.1, json!({"section": p.id(n)})))["blocks"].as_array().unwrap().iter().map(|b| b["text"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(section(2), ["## Two", "b", "### Three", "c"]);
    assert_eq!(section(0).len(), 8);
    assert_eq!(section(8), ["# Five", "e"]);
    assert_eq!(w.why(&sam, "docs.blocks", doc(&p.1, json!({"section": p.id(1)}))), "docs.no_block");
    let outline = w.call(&sam, "docs.blocks", doc(&p.1, json!({"outline": true})));
    assert_eq!(outline["blocks"][1], json!({"id": p.id(2), "rev": 1, "kind": "heading", "level": 2, "text": "Two", "characters": 23}));
    assert_eq!((outline["blocks"].as_array().unwrap().len(), &outline["shown"], &outline["kind"], &outline["title"]), (5, &json!("draft"), &json!("decision"), &json!("Plan")));
}

#[test]
fn an_edit_of_a_foreign_project_is_not_there() {
    let (w, sam, kim) = (World::new(), who("sam"), who("kim"));
    w.call(&kim, "docs.write", json!({"project": "film", "kind": "note", "title": "Ending", "text": "He wakes up."}));
    for op in ["docs.edit", "docs.blocks"] {
        let of = |p: &str| {
            let mut i = json!({"project": p, "number": 1});
            if op == "docs.edit" {
                i["title"] = json!("x");
                i["head"] = json!(1);
            }
            w.ask(&sam, op, i).map_err(|e| (e.category, e.reason, e.message)).unwrap_err()
        };
        assert_eq!(of("film"), of("nowhere"));
    }
}
