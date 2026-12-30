// SPDX-License-Identifier: Apache-2.0
//! Markdown becomes blocks only where nothing is lost; everything else stays as it was written.
use nuah_richtext::markdown::{read, write, DIAGRAM, IMAGE, RAW};
use serde_json::{json, Value};

fn one(t: &str) -> Value {
    let got = read(t, "s", true);
    assert_eq!(got.len(), 1, "{t}: {got:#?}");
    got[0].node.clone()
}
fn kind(n: &Value) -> &Value {
    &n["attrs"]["kind"]
}
fn text(s: &str) -> Value {
    json!({"type": "text", "text": s})
}
fn letters(s: &str) -> String {
    s.replace("<br>", " ").chars().filter(|c| c.is_alphanumeric()).collect()
}

#[test]
fn every_kind_comes_back_the_same() {
    for t in [
        "## Goals", "###### Six", "- a\n  - b\n- c", "3. x\n4. y", "- [x] done\n- plain", "> quoted", "---",
        "```rust\nlet a = \"```\";\n```", "| a | b |\n| :--- | ---: |\n| 1 \\| 2 | x<br>y |", "```mermaid\nflowchart LR\n  A --> B\n```",
        "> [!warning] Careful\n> Text", "> [!toggle]- More\n> Hidden", "See [the plan](docs/plan.md) and **bold *both***", "==seen== and <u>under</u>",
        "- a\n\n  second part\n\n- b", "1. a\n   ```\n   code\n   ```", "one\\\ntwo", "a `b` c ~~d~~",
    ] {
        let n = one(t);
        assert_ne!(kind(&n), RAW, "{t}");
        assert_eq!(write(&n), t);
        assert_eq!(one(&write(&n)), n, "{t}");
    }
}

#[test]
fn blocks_have_the_shapes_the_editor_knows() {
    assert_eq!(one("- [x] done\n- plain")["content"], json!([
        {"type": "taskItem", "attrs": {"checked": true}, "content": [{"type": "paragraph", "content": [text("done")]}]},
        {"type": "listItem", "content": [{"type": "paragraph", "content": [text("plain")]}]}]));
    assert_eq!(one("| a |\n| ---: |\n| b |")["content"], json!([
        {"type": "tableRow", "content": [{"type": "tableHeader", "attrs": {"align": "right"}, "content": [text("a")]}]},
        {"type": "tableRow", "content": [{"type": "tableCell", "attrs": {"align": "right"}, "content": [text("b")]}]}]));
    let c = one("> [!tip] Good\n> to know");
    assert_eq!((&c["type"], &c["attrs"]["tone"], &c["content"][0]["content"][0]["text"], &c["content"][1]["content"][0]["text"]), (&json!("callout"), &json!("tip"), &json!("Good"), &json!("to know")));
    let d = one("```mermaid\nA\n```");
    assert_eq!((kind(&d), &d["type"], &d["attrs"]["data"]["source"], &d["attrs"]["plugin"]), (&json!(DIAGRAM), &json!("element"), &json!("A"), &json!("@nuah/mermaid")));
}

/// As Obsidian does: a table without a header has an empty one in its text.
#[test]
fn a_table_without_a_header_row_has_an_empty_one_in_its_text() {
    let t = "|  |  |\n| ---: | --- |\n| a | b |";
    let n = one(t);
    assert_eq!(n["content"], json!([{"type": "tableRow", "content": [
        {"type": "tableCell", "attrs": {"align": "right"}, "content": [text("a")]}, {"type": "tableCell", "attrs": {"align": null}, "content": [text("b")]}]}]));
    assert_eq!(write(&n), t);
    // a table that is empty all over keeps its header
    assert_eq!(one("|  |\n| --- |")["content"][0]["content"][0]["type"], "tableHeader");
}

#[test]
fn what_cannot_be_kept_stays_as_it_was_written() {
    for t in ["<div>x</div>", "[a]: https://x.y", "text ![p](https://x.y/a.png) text", "[x](javascript:alert(1))", "[x](JaVa&#115;cript:alert(1))",
              "[x](https://x.y \"title\")", "a <span>b</span>", "> [!abstract] Other\n> kind", "1. [ ] box in a numbered list"] {
        let n = one(t);
        assert_eq!((kind(&n), &n["attrs"]["data"]["source"]), (&json!(RAW), &json!(t)), "{t}");
        assert_eq!(write(&n), t);
    }
}

#[test]
fn other_signs_keep_their_exact_source() {
    let got = read("* one\n* two", "s", true);
    assert_eq!((write(&got[0].node).as_str(), got[0].source.as_deref()), ("- one\n- two", Some("* one\n* two")));
    assert_eq!(read("- one\n- two", "s", true)[0].source, None);
    let wrapped = read("one\ntwo", "s", true);
    assert_eq!((wrapped[0].node["content"][0]["text"].as_str(), wrapped[0].source.as_deref()), (Some("one two"), Some("one\ntwo")));
}

#[test]
fn the_same_text_gets_the_same_ids_and_equal_blocks_different_ones() {
    let ids = |seed| read("same\n\nsame", seed, true).iter().map(|r| r.node["attrs"]["blockId"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(ids("d.1"), ids("d.1"));
    assert_ne!(ids("d.1")[0], ids("d.1")[1]);
    assert_ne!(ids("d.1"), ids("d.2"));
    for id in ids("d.1") {
        assert!(id.len() == 9 && id.starts_with('b') && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()), "{id}");
    }
}

#[test]
fn pictures_of_old_documents_stay_raw() {
    assert_eq!(kind(&read("![a](/files/f1)", "s", false)[0].node), RAW);
    let n = one("![a](/files/f1 \"c\")");
    assert_eq!((kind(&n), &n["attrs"]["data"]), (&json!(IMAGE), &json!({"file": "f1", "alt": "a", "caption": "c"})));
    assert_eq!(write(&n), "![a](/files/f1 \"c\")");
    assert_eq!(kind(&one("![a](https://x.y/z.png)")), RAW);
    // what a caption or an alt text holds does not end them
    let odd = json!({"type": "element", "attrs": {"blockId": "b1", "kind": IMAGE, "data": {"file": "f1", "alt": "a [b] c", "caption": "say \"hi\" \\ there"}}});
    assert_eq!(one(&write(&odd))["attrs"]["data"], odd["attrs"]["data"]);
}

/// What a person may type into a block, or give a sign to, that Markdown would read otherwise.
#[test]
fn whatever_a_person_typed_reads_back_as_that() {
    let p = |c: Value| json!({"type": "paragraph", "content": c});
    let m = |s: &str, k: &str| json!({"type": "text", "text": s, "marks": [{"type": k}]});
    for n in [
        p(json!([text("- not a list")])), p(json!([text("1. nor this")])), p(json!([text("# nor a heading")])), p(json!([text("> no quote")])), p(json!([text("| a | b |")])),
        p(json!([text("a *star* and _line_ and `tick` and [x](y) and <b>")])), p(json!([text("c:\\temp\\new and &amp; &lt;")])), p(json!([text("==no== ~~no~~")])),
        p(json!([text("---")])), p(json!([text("===")])), p(json!([text("```")])), p(json!([text("</block>")])),
        p(json!([text("a"), m("b", "bold"), text("c")])), p(json!([text("a"), m("\"b\"", "bold"), text("c")])), p(json!([m("a`b", "code")])), p(json!([m("`", "code")])),
        p(json!([m("a", "bold"), m("b", "italic")])), p(json!([text("a"), {"type": "hardBreak"}, text("- b")])), p(json!([text("end"), {"type": "hardBreak"}])),
        p(json!([m("*", "highlight"), text("="), m("u", "underline")])), p(json!([text("snake_case_name and 2 * 3")])),
        json!({"type": "heading", "attrs": {"level": 2}, "content": [text("ends with ##")]}),
        json!({"type": "codeBlock", "attrs": {"language": null}, "content": [text("a\n\n")]}), json!({"type": "codeBlock", "attrs": {"language": null}}),
        json!({"type": "table", "content": [{"type": "tableRow", "content": [{"type": "tableHeader", "attrs": {"align": null}, "content": [text("a|b"), {"type": "hardBreak"}, m("c|d", "code")]}]},
            {"type": "tableRow", "content": [{"type": "tableCell", "attrs": {"align": null}}]}]}),
        json!({"type": "callout", "attrs": {"tone": "info"}, "content": [{"type": "paragraph"}, p(json!([text("only words")]))]}),
        json!({"type": "toggle", "attrs": {"open": true}, "content": [p(json!([text("t")])), {"type": "bulletList", "content": [{"type": "listItem", "content": [p(json!([text("x")]))]}]}]}),
    ] {
        let mut back = one(&write(&n));
        back["attrs"].as_object_mut().unwrap().remove("blockId");
        if back["attrs"].as_object().unwrap().is_empty() {
            back.as_object_mut().unwrap().remove("attrs");
        }
        assert_eq!(back, n, "\n{}", write(&n));
    }
    // a sign never ends beside a space, so the space goes out of it
    assert_eq!(write(&p(json!([m("bold ", "bold"), text("text")]))), "**bold** text");
    // plain words stay plain to read
    assert_eq!(write(&p(json!([text("snake_case, 2 * 3 and [x]")]))), "snake_case, 2 * 3 and [x]");
}

#[test]
fn an_element_nobody_knows_says_what_it_is() {
    let n = json!({"type": "element", "attrs": {"blockId": "b1", "kind": "@x/y/z", "data": {"a": 1}, "fallback": {"text": "A map"}}});
    assert_eq!(write(&n), "[element @x/y/z: A map]");
}

#[test]
fn nothing_breaks_it() {
    let deep = "> ".repeat(3000) + "x";
    assert_eq!(kind(&one(&deep)), RAW);
    assert!(read("", "s", true).is_empty());
    assert!(read(" \n\n ", "s", true).is_empty());
    assert_eq!(write(&one("a\r\nb")), "a b");
    let long = "word ".repeat(20_000);
    assert_eq!(read(&long, "s", true).len(), 1);
}

#[test]
fn real_documents_lose_no_letter() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut files = 0;
    for f in std::fs::read_dir(dir).unwrap() {
        let path = f.unwrap().path();
        let t = std::fs::read_to_string(&path).unwrap();
        let got = read(&t, "s", true);
        let whole: Vec<String> = got.iter().map(|r| r.source.clone().unwrap_or_else(|| write(&r.node))).collect();
        assert_eq!(letters(&whole.join("\n")), letters(&t), "{path:?}");
        // reading what was written gives the same blocks
        for r in &got {
            assert_eq!(letters(&write(&r.node)), letters(r.source.as_deref().unwrap_or(&write(&r.node))), "{path:?}");
        }
        files += 1;
    }
    assert!(files >= 4);
}

#[test]
fn common_ways_to_write_become_blocks() {
    for t in ["Read [page.md](page.md) first", "**Then**\n6. not a list here"] {
        assert_ne!(kind(&one(t)), RAW, "{t}");
    }
}

#[test]
fn only_notes_about_the_document_are_taken_as_such() {
    let kinds = |t| read(t, "s", true).iter().map(|r| r.node["type"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(kinds("---\ntitle: x\n---\n# A"), ["element", "heading"]);
    assert_eq!(kinds("---\n\nWords\n\n---\n"), ["horizontalRule", "paragraph", "horizontalRule"]);
    assert_eq!(kinds("---\n# A\n\nb: c\n\n---\n"), ["horizontalRule", "heading", "paragraph", "horizontalRule"]);
}

#[test]
fn no_space_stays_beside_a_line_break() {
    assert_eq!(one("a <br>\tb")["content"], json!([text("a"), {"type": "hardBreak"}, text("b")]));
    assert_eq!(write(&one("a <br> b")), "a\\\nb");
}
