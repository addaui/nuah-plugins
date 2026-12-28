// SPDX-License-Identifier: Apache-2.0
//! Writing a whole body over another one must always leave exactly the wanted body.

use nuah_live::*;
use serde_json::{json, Value};

/// A small repeatable random source (xorshift), so a failure can be run again.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }

    fn pick<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[self.below(of.len())]
    }
}

fn styles() -> TextStyles {
    TextStyles::from([("link", Expand::None)])
}

fn doc_of(blocks: Vec<Value>) -> Value {
    json!({"type": "doc", "content": blocks})
}

fn para(id: &str, inline: Vec<Value>) -> Value {
    json!({"type": "paragraph", "attrs": {"blockId": id}, "content": inline})
}

fn text(s: &str) -> Value {
    json!({"type": "text", "text": s})
}

/// Marks in name order, and an empty `content` left out, so equal bodies compare equal.
fn norm(v: &Value) -> Value {
    match v {
        Value::Object(m) => Value::Object(
            m.iter()
                .filter(|(k, x)| !(*k == "content" && x.as_array().is_some_and(|a| a.is_empty())))
                .map(|(k, x)| {
                    let mut x = norm(x);
                    if k == "marks" {
                        x.as_array_mut().unwrap().sort_by(|a, b| a["type"].as_str().cmp(&b["type"].as_str()));
                    }
                    (k.clone(), x)
                })
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
        x => x.clone(),
    }
}

/// How `old` reads after `new` was written over it, when that is not `new`.
fn wrong(old: &Value, new: &Value) -> Option<Value> {
    let d = new_doc(&styles());
    write_json(&d, old).unwrap();
    if norm(&to_json(&d)) != norm(old) {
        return Some(to_json(&d));
    }
    if let Err(e) = write_json(&d, new) {
        return Some(json!(format!("{e:?}")));
    }
    let got = to_json(&d);
    (norm(&got) != norm(new)).then_some(got)
}

/// Runs many random pairs and reports how many went wrong, with the first one.
fn check(rounds: usize, mut make: impl FnMut(&mut Rng) -> Value) {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut bad = 0;
    let mut first = String::new();
    for _ in 0..rounds {
        let (old, new) = (make(&mut rng), make(&mut rng));
        if let Some(got) = wrong(&old, &new) {
            if bad == 0 {
                first = format!("old  {old}\nnew  {new}\ngot  {got}");
            }
            bad += 1;
        }
    }
    assert_eq!(bad, 0, "{bad} of {rounds} went wrong, the first:\n{first}");
}

fn rewrite(old: &str, new: &str) -> Value {
    let d = new_doc(&styles());
    write_json(&d, &doc_of(vec![para("a", vec![text(old)])])).unwrap();
    write_json(&d, &doc_of(vec![para("a", vec![text(new)])])).unwrap();
    to_json(&d)["content"][0]["content"][0]["text"].clone()
}

#[test]
fn a_rewritten_sentence_is_stored_as_sent() {
    let new = "No automations in Devbox for the foreseeable future. Pipelines like n8n become a feature of Numas, and call lambdas.";
    assert_eq!(rewrite("For the owner and their people. The protection is a shared part of Nuah.", new), new);
}

#[test]
fn a_rewritten_sentence_with_a_curly_apostrophe_is_stored_as_sent() {
    let new = "Runs serve chats and code blocks in Madar. Lambdas serve work that repeats.";
    assert_eq!(rewrite("The AI’s ways in are replaceable plugins, one for each role.", new), new);
}

const LETTERS: [char; 8] = ['a', 'b', 'c', 'e', ' ', '’', 'م', '👋'];

fn letters(rng: &mut Rng, most: usize) -> Vec<char> {
    (0..1 + rng.below(most)).map(|_| *rng.pick(&LETTERS)).collect()
}

#[test]
fn any_text_over_any_text() {
    check(3000, |rng| doc_of(vec![para("a", vec![text(&letters(rng, 40).iter().collect::<String>())])]));
}

/// Neighbouring pieces always differ in marks, as in a body read back.
fn marked(rng: &mut Rng) -> Vec<Value> {
    let sets = [
        json!([]),
        json!([{"type": "bold"}]),
        json!([{"type": "italic"}]),
        json!([{"type": "bold"}, {"type": "link", "attrs": {"href": "https://a.example"}}]),
        json!([{"type": "link", "attrs": {"href": "https://b.example"}}]),
    ];
    let mut last = usize::MAX;
    let mut out = vec![];
    for _ in 0..1 + rng.below(5) {
        let k = rng.below(sets.len());
        if k == last {
            continue;
        }
        last = k;
        let mut piece = text(&letters(rng, 10).iter().collect::<String>());
        if k > 0 {
            piece["marks"] = sets[k].clone();
        }
        out.push(piece);
    }
    out
}

#[test]
fn any_marked_text_over_any_marked_text() {
    check(3000, |rng| doc_of(vec![para("a", marked(rng))]));
}

#[test]
fn any_blocks_over_any_blocks() {
    check(2000, |rng| {
        // Each id at most once, in any order, as on a page.
        let mut ids: Vec<usize> = (0..12).collect();
        let n = rng.below(ids.len() + 1);
        doc_of((0..n).map(|_| {
            let id = ids.swap_remove(rng.below(ids.len()));
            para(&format!("b{id}"), vec![text(&letters(rng, 6).iter().collect::<String>())])
        }).collect())
    });
}

#[test]
fn any_children_without_ids_over_any_others() {
    check(3000, |rng| {
        let mut inline: Vec<Value> = vec![];
        for _ in 0..rng.below(16) {
            let after_text = inline.last().is_some_and(|n| n["type"] == "text");
            inline.push(match rng.below(4) {
                0 | 1 if !after_text => text(&letters(rng, 4).iter().collect::<String>()),
                2 => json!({"type": "mention", "attrs": {"label": rng.below(3).to_string()}}),
                _ => json!({"type": "hardBreak"}),
            });
        }
        doc_of(vec![para("a", inline)])
    });
}

#[test]
fn a_rewrite_keeps_what_another_person_typed_meanwhile() {
    let a = new_doc(&styles());
    write_json(&a, &doc_of(vec![para("a", vec![text("The AI’s ways in are replaceable plugins, one for each role.")]), para("b", vec![text("hello world")])])).unwrap();
    let b = new_doc(&styles());
    b.import(&a.export(loro::ExportMode::Snapshot).unwrap()).unwrap();
    let new = "Runs serve chats and code blocks in Madar. Lambdas serve work that repeats.";
    write_json(&a, &doc_of(vec![para("a", vec![text(new)]), para("n", vec![text("new")]), para("b", vec![text("hello big world")])])).unwrap();
    write_json(&b, &doc_of(vec![para("a", vec![text("The AI’s ways in are replaceable plugins, one for each role.")]), para("b", vec![text("hello world!")])])).unwrap();
    a.import(&b.export(loro::ExportMode::Snapshot).unwrap()).unwrap();
    b.import(&a.export(loro::ExportMode::Snapshot).unwrap()).unwrap();
    assert_eq!(to_json(&a), to_json(&b));
    assert_eq!(to_json(&a), doc_of(vec![para("a", vec![text(new)]), para("n", vec![text("new")]), para("b", vec![text("hello big world!")])]));
}
