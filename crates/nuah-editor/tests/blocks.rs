// SPDX-License-Identifier: Apache-2.0
//! A kind's input becomes a block (ADR 0103): cards keep their content apart, content kinds fill a node template.

use nuah_editor::blocks::*;
use serde_json::{json, Value};

fn mermaid() -> Value {
    json!({"kind": "@nuah/mermaid/diagram", "version": 1, "shape": "card", "placement": "block", "state": "text",
        "schema": {"type": "object", "properties": {"theme": {"enum": ["default", "dark"]}}},
        "input": {"schema": {"type": "object", "required": ["source"], "additionalProperties": false, "properties": {
            "source": {"type": "string", "maxLength": 100000}, "theme": {"enum": ["default", "dark"]}}},
            "content": "source", "fallback": "source"}})
}

fn heading() -> Value {
    json!({"kind": "@nuah/editor-basic/heading", "version": 1, "shape": "content", "placement": "block", "nodes": ["heading"],
        "input": {"schema": {"type": "object", "required": ["text"], "properties": {"text": {"type": "string"}, "level": {"enum": [1, 2, 3]}}},
            "node": {"type": "heading", "attrs": {"level": {"$": "level", "default": 1}}, "content": [{"$text": "text"}]}}})
}

fn bullets() -> Value {
    json!({"kind": "@nuah/editor-basic/bullet-list", "version": 1, "shape": "content", "placement": "block", "nodes": ["bulletList", "listItem"],
        "input": {"schema": {"type": "object", "required": ["items"], "properties": {"items": {"type": "array", "items": {"type": "string"}}}},
            "node": {"type": "bulletList", "content": [{"$each": "items", "as": {"type": "listItem", "content": [{"type": "paragraph", "content": [{"$text": "."}]}]}}]}}})
}

fn code() -> Value {
    json!({"kind": "@nuah/editor-basic/code", "version": 1, "shape": "content", "placement": "block", "nodes": ["codeBlock"],
        "input": {"schema": {"type": "object", "required": ["code"], "properties": {"code": {"type": "string"}, "language": {"type": "string"}}},
            "node": {"type": "codeBlock", "attrs": {"language": {"$": "language"}}, "content": [{"$plain": "code"}]}}})
}

#[test]
fn a_card_keeps_its_content_apart_and_its_settings_in_data() {
    let b = build(&mermaid(), &json!({"source": "graph TD; A-->B", "theme": "dark"}), "b1").unwrap();
    assert_eq!(b.node, json!({"type": "element", "attrs": {"blockId": "b1", "kind": "@nuah/mermaid/diagram", "v": 1, "plugin": "@nuah/mermaid",
        "data": {"theme": "dark"}, "fallback": {"text": "graph TD; A-->B"}}}));
    assert_eq!(b.content, Some(json!("graph TD; A-->B")));
}

#[test]
fn a_cards_input_reads_back_from_its_node_and_content() {
    let b = build(&mermaid(), &json!({"source": "graph LR", "theme": "dark"}), "b1").unwrap();
    assert_eq!(read(&mermaid(), &b.node, b.content.as_ref()), json!({"source": "graph LR", "theme": "dark"}));
}

#[test]
fn an_input_that_does_not_fit_is_refused_with_the_schema_it_expected() {
    let e = build(&mermaid(), &json!({"diagram": "x"}), "b1").unwrap_err();
    assert_eq!(e.reason.as_deref(), Some("editor.bad_input"));
    assert!(e.message.contains("source"), "{}", e.message);
}

#[test]
fn a_kind_without_input_cannot_be_built() {
    let mut d = mermaid();
    d.as_object_mut().unwrap().remove("input");
    assert_eq!(build(&d, &json!({"source": "x"}), "b1").unwrap_err().reason.as_deref(), Some("editor.no_input"));
}

#[test]
fn a_content_kind_fills_its_template_with_inline_markdown() {
    let b = build(&heading(), &json!({"text": "Hello **big** world", "level": 2}), "h1").unwrap();
    assert_eq!(b.node, json!({"type": "heading", "attrs": {"blockId": "h1", "level": 2}, "content": [
        {"type": "text", "text": "Hello "}, {"type": "text", "text": "big", "marks": [{"type": "bold"}]}, {"type": "text", "text": " world"}]}));
    assert_eq!(b.content, None);
    // a missing field takes the template's default
    assert_eq!(build(&heading(), &json!({"text": "x"}), "h2").unwrap().node["attrs"]["level"], json!(1));
}

#[test]
fn each_item_of_a_list_becomes_a_node() {
    let b = build(&bullets(), &json!({"items": ["one", "two"]}), "l1").unwrap();
    assert_eq!(b.node["content"].as_array().unwrap().len(), 2);
    assert_eq!(b.node["content"][1], json!({"type": "listItem", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "two"}]}]}));
}

#[test]
fn plain_text_is_kept_as_it_is_and_a_missing_attribute_is_left_out() {
    let b = build(&code(), &json!({"code": "a **b**\nc"}), "c1").unwrap();
    assert_eq!(b.node, json!({"type": "codeBlock", "attrs": {"blockId": "c1"}, "content": [{"type": "text", "text": "a **b**\nc"}]}));
    // empty text gives no text node
    assert_eq!(build(&code(), &json!({"code": ""}), "c2").unwrap().node.get("content"), None);
}

#[test]
fn inline_markdown_gives_marks_links_and_line_breaks() {
    assert_eq!(inline("a *i* `c` ~~s~~ [t](https://x.y) \\*no\\*\nz"), vec![
        json!({"type": "text", "text": "a "}), json!({"type": "text", "text": "i", "marks": [{"type": "italic"}]}),
        json!({"type": "text", "text": " "}), json!({"type": "text", "text": "c", "marks": [{"type": "code"}]}),
        json!({"type": "text", "text": " "}), json!({"type": "text", "text": "s", "marks": [{"type": "strike"}]}),
        json!({"type": "text", "text": " "}), json!({"type": "text", "text": "t", "marks": [{"type": "link", "attrs": {"href": "https://x.y"}}]}),
        json!({"type": "text", "text": " *no*"}), json!({"type": "hardBreak"}), json!({"type": "text", "text": "z"})]);
    // an unsafe address is not a link; nesting keeps both marks
    assert_eq!(inline("[t](javascript:alert(1))")[0]["marks"], Value::Null);
    assert_eq!(inline("**a *b***")[1], json!({"type": "text", "text": "b", "marks": [{"type": "bold"}, {"type": "italic"}]}));
}

#[test]
fn a_node_is_matched_to_its_kind() {
    let kinds = [heading(), mermaid(), bullets()].into_iter().map(|k| (k["kind"].as_str().unwrap().to_string(), k)).collect();
    assert_eq!(kind_of(&json!({"type": "heading"}), &kinds).as_deref(), Some("@nuah/editor-basic/heading"));
    assert_eq!(kind_of(&json!({"type": "element", "attrs": {"kind": "@nuah/mermaid/diagram"}}), &kinds).as_deref(), Some("@nuah/mermaid/diagram"));
    assert_eq!(kind_of(&json!({"type": "nothing"}), &kinds), None);
}

/// A value that fits a schema: its first choice, or a small value of its type with every property filled.
fn sample(s: &Value) -> Value {
    if let Some(e) = s["enum"].as_array() {
        return e[0].clone();
    }
    match s["type"].as_str() {
        Some("string") => json!("x **y**"),
        Some("integer") => json!(s["minimum"].as_i64().unwrap_or(1)),
        Some("number") => json!(s["minimum"].as_f64().unwrap_or(1.0)),
        Some("boolean") => json!(true),
        Some("array") => json!([sample(&s["items"])]),
        _ => Value::Object(s["properties"].as_object().into_iter().flatten().map(|(k, v)| (k.clone(), sample(v))).collect()),
    }
}

#[test]
fn every_first_party_kind_with_an_input_builds_a_block_its_own_checks_accept() {
    let files = [include_str!("../../nuah-editor-basic/browser/kinds.json"), include_str!("../../nuah-mermaid/browser/kinds.json"),
        include_str!("../../nuah-excalidraw/browser/kinds.json"), include_str!("../../nuah-notebook/browser/kinds.json"), include_str!("../../nuah-previews/browser/kinds.json")];
    let kinds: std::collections::BTreeMap<String, Value> = files.iter().flat_map(|f| serde_json::from_str::<Value>(f).unwrap()["kinds"].as_array().unwrap().clone())
        .map(|k| (k["kind"].as_str().unwrap().to_string(), k)).collect();
    let mut built = 0;
    for (name, k) in &kinds {
        if !k["input"].is_object() {
            continue;
        }
        let input = sample(&k["input"]["schema"]);
        let b = build(k, &input, "b1").unwrap_or_else(|e| panic!("{name}: {}", e.message));
        nuah_editor::check_elements(&json!({"type": "doc", "content": [b.node.clone()]}), &kinds).unwrap_or_else(|e| panic!("{name}: {}", e.message));
        assert_eq!(kind_of(&b.node, &kinds).as_deref(), Some(name.as_str()), "{name}");
        if k["shape"] == "card" {
            // a card without content of its own (raw Markdown) keeps all of it in its settings
            assert_eq!(b.content.is_some(), k["input"]["content"].is_string() || k["input"]["entries"].is_object(), "{name} keeps its content");
            assert_eq!(read(k, &b.node, b.content.as_ref()), input, "{name} reads back");
        }
        built += 1;
    }
    assert!(built >= 14, "{built}");
}

fn sketch() -> Value {
    let kinds: Value = serde_json::from_str(include_str!("../../nuah-excalidraw/browser/kinds.json")).unwrap();
    kinds["kinds"][0].clone()
}

/// A drawing is given as one list, and kept shape by shape: that is how the browser reads it, and how two people can draw at once.
#[test]
fn a_drawing_given_as_a_list_is_kept_shape_by_shape() {
    let scene = json!({"type": "excalidraw", "version": 2, "appState": {}, "files": {}, "elements": [
        {"id": "b", "type": "rectangle", "x": 0}, {"id": "a", "type": "text", "text": "Login"}, {"type": "ellipse"}]});
    let built = build(&sketch(), &json!({"scene": scene, "height": 300}), "s1").unwrap();
    let kept = built.content.unwrap();
    assert_eq!(kept.as_object().unwrap().len(), 3, "the shapes and nothing else: {kept}");
    assert_eq!(kept["b"]["type"], "rectangle");
    assert_eq!(kept["a"]["text"], "Login");
    // read back, it is what was given, in the same order; a shape without an id got one
    let back = read(&sketch(), &built.node, Some(&kept));
    let types: Vec<&str> = back["scene"]["elements"].as_array().unwrap().iter().map(|e| e["type"].as_str().unwrap()).collect();
    assert_eq!(types, ["rectangle", "text", "ellipse"]);
    assert!(back["scene"]["elements"][2]["id"].as_str().is_some_and(|i| !i.is_empty()));
    assert_eq!(back["height"], 300);
    // and given again as it was read, it is the same drawing
    assert_eq!(build(&sketch(), &back, "s1").unwrap().content.unwrap(), kept);
}

#[test]
fn a_long_drawing_keeps_its_order_and_an_order_it_came_with() {
    let many: Vec<Value> = (0..5000).map(|i| json!({"id": format!("s{}", 5000 - i), "type": "line", "n": i})).collect();
    let kept = build(&sketch(), &json!({"scene": {"elements": many}}), "s1").unwrap();
    let back = read(&sketch(), &kept.node, kept.content.as_ref());
    assert!(back["scene"]["elements"].as_array().unwrap().iter().enumerate().all(|(i, e)| e["n"] == i));
    let own = json!({"elements": [{"id": "x", "type": "line", "index": "a5"}, {"id": "y", "type": "line", "index": "a7"}]});
    let kept = build(&sketch(), &json!({"scene": own}), "s1").unwrap().content.unwrap();
    assert_eq!((&kept["x"]["index"], &kept["y"]["index"]), (&json!("a5"), &json!("a7")));
}

#[test]
fn a_drawing_that_is_not_a_list_of_shapes_is_refused_and_an_older_one_still_reads() {
    for wrong in [json!({"elements": "no"}), json!({"elements": [1]}), json!({"elements": [{"id": "a", "type": "line"}, {"id": "a", "type": "line"}]})] {
        assert_eq!(build(&sketch(), &json!({"scene": wrong}), "s1").unwrap_err().reason.as_deref(), Some("editor.bad_input"));
    }
    // written before this: the list was kept whole
    let node = build(&sketch(), &json!({}), "s1").unwrap().node;
    let back = read(&sketch(), &node, Some(&json!({"elements": [{"id": "a", "type": "line"}], "appState": {}, "files": {}})));
    assert_eq!(back["scene"], json!({"elements": [{"id": "a", "type": "line"}]}));
    // and one given shape by shape stays as it is
    let by_id = json!({"a": {"id": "a", "type": "line", "version": 1}});
    assert_eq!(build(&sketch(), &json!({"scene": by_id}), "s1").unwrap().content.unwrap(), by_id);
}

/// The engine and, beside it, what only a live page loads (ADR 0095): the first asks for the second by this name.
#[test]
fn the_live_part_is_served_beside_the_host() {
    use nuah_kernel::Plugin;
    let files = nuah_editor::Editor.browser_files().iter().map(|f| f.0).collect::<Vec<_>>();
    assert_eq!(files, ["host.js", "live.js"]);
}

#[test]
fn a_link_may_lead_to_a_file_beside_the_page_never_to_code() {
    let href = |t: &str| nuah_editor::blocks::inline(t)[0]["marks"][0]["attrs"]["href"].clone();
    assert_eq!(href("[a](docs/a.md)"), "docs/a.md");
    assert_eq!(href("[a](java\tscript:x)"), serde_json::Value::Null);
    assert_eq!(href("[a](data:text/html,x)"), serde_json::Value::Null);
}
