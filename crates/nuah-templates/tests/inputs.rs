// SPDX-License-Identifier: Apache-2.0
//! What is wrong with the words and numbers for a template is said in words, all at once.
use nuah_templates::inputs::{problems, schema_problems};
use serde_json::{json, Value};

fn report() -> Value {
    json!({"type": "object", "required": ["name", "parts"], "properties": {
        "name": {"type": "string", "maxLength": 10},
        "look": {"type": "string", "enum": ["glass", "fog"]},
        "parts": {"type": "array", "maxItems": 2, "items": {"type": "object", "required": ["tasks"], "properties": {
            "tasks": {"type": "array", "items": {"type": "object", "required": ["title"], "properties": {"title": {"type": "string"}, "done": {"type": "integer"}, "late": {"type": "boolean"}, "size": {"type": "number"}}}}}}}}})
}

#[test]
fn what_is_missing_is_named_by_where_it_is() {
    let d = json!({"name": "One", "parts": [{"tasks": [{"title": "a"}, {"title": "b"}, {"done": 2}]}]});
    assert_eq!(problems(&report(), &d), ["parts 1, tasks 3: title is missing"]);
    assert_eq!(problems(&report(), &json!({"parts": []})), ["name is missing"]);
    assert_eq!(problems(&report(), &json!({"name": "  ", "parts": []})), ["name is missing"], "blank words are none");
    assert!(problems(&report(), &json!({"name": "One", "parts": []})).is_empty());
}

#[test]
fn every_problem_is_told_at_once_and_at_most_ten() {
    let d = json!({"name": "far too long a name", "look": "red", "color": 1, "parts": [{"tasks": [{"title": 4, "done": 1.5, "late": "no", "size": "3"}]}, {}, {}]});
    let all = problems(&report(), &d);
    for w in ["name is longer than 10 characters", "look must be one of glass, fog", "color is not one of the inputs", "parts has more than 2 entries", "parts 1, tasks 1: title must be text",
        "parts 1, tasks 1: done must be a whole number", "parts 1, tasks 1: late must be true or false", "parts 1, tasks 1: size must be a number", "parts 2: tasks is missing"] {
        assert!(all.iter().any(|p| p == w), "{w} in {all:?}");
    }
    let many = json!({"name": "One", "parts": [{"tasks": vec![json!({}); 40]}]});
    let all = problems(&report(), &many);
    assert_eq!(all.len(), 11);
    assert_eq!(all[10], "and 30 more");
    assert_eq!(problems(&report(), &json!([])), ["the inputs must be an object"]);
}

#[test]
fn inputs_that_cannot_be_checked_are_refused_when_a_template_is_saved() {
    assert!(schema_problems(&report()).is_empty());
    for (bad, why) in [
        (json!({"type": "array", "items": {"type": "string"}}), "the inputs must be an object"),
        (json!({"type": "object", "properties": {"a": {"type": "string", "pattern": "x"}}}), "a: pattern is not something an input can say"),
        (json!({"type": "object", "properties": {"a": {"type": "date"}}}), "a: date is not a type"),
        (json!({"type": "object", "properties": {"a": {"type": "array"}}}), "a: says nothing about its items"),
        (json!({"type": "object", "required": ["b"], "properties": {"a": {"type": "string"}}}), "b is required and is not one of the inputs"),
        (json!({"type": "object", "properties": {}}), "there are no inputs"),
    ] {
        assert!(schema_problems(&bad).iter().any(|p| p == why), "{why} in {:?}", schema_problems(&bad));
    }
    let mut deep = json!({"type": "string"});
    for _ in 0..12 {
        deep = json!({"type": "object", "properties": {"a": deep}});
    }
    assert!(schema_problems(&deep).iter().any(|p| p.contains("too deep")));
}
