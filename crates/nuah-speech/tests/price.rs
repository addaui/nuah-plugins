// SPDX-License-Identifier: Apache-2.0
//! What a sound costs: a plugin that knows the price of a letter or a second says so, and one that is told what was charged passes it on.
mod common;
use base64::{engine::general_purpose::STANDARD, Engine};
use common::*;
use nuah_speech::*;
use std::sync::Arc;

/// Reads and hears with one price; hearing also learns what was charged, when `told`.
struct Shop {
    told: bool,
}
impl Plugin for Shop {
    fn manifest(&self) -> Manifest {
        let op = |by: &str| json!({"kind": "outbound", "permission": "shop.run", "input": {"type": "object"}, "output": {"type": "object"}, "description": by});
        serde_json::from_value(json!({"id": "@test/shop", "version": "1", "namespaces": ["shop"], "requires": {"extension_points": ["speak.voice@^1", "transcribe.engine@^1"]},
            "provides": [{"extension_point": "speak.voice", "operations": ["shop.read"], "data": {"id": "s", "title": {"en": "Shop"}, "op": "shop.read"}},
                {"extension_point": "transcribe.engine", "operations": ["shop.hear"], "data": {"id": "s", "title": {"en": "Shop"}, "op": "shop.hear"}}],
            "permissions": {"shop.run": {"default": ["plugin:@nuah/speak", "plugin:@nuah/transcribe"]}},
            "operations": {"shop.read": op("reads"), "shop.hear": op("hears")}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let told = self.told;
        b.provide("speak.voice", |_, _| Ok(json!({"ready": true, "voices": ["eve"], "price": {"amount": 0.5, "currency": "USD"}})));
        b.provide("transcribe.engine", |_, _| Ok(json!({"ready": true, "price": {"amount": 0.25, "currency": "USD"}})));
        b.outbound("shop.read", |_, _| Ok(json!({"mime": "audio/mpeg", "data": ""})));
        b.outbound("shop.hear", move |_, _| Ok(if told { json!({"text": "Milk", "cost": {"amount": 0.125, "currency": "USD"}}) } else { json!({"text": "Milk"}) }));
    }
}
fn with(told: bool) -> (Core, Usage) {
    let usage = Usage::default();
    (start(vec![Arc::new(Speak), Arc::new(Transcribe), Arc::new(Shop { told }), Arc::new(usage.clone())], &[]), usage)
}
fn hear(c: &Core, bytes: usize) -> Value {
    call(c, "ada", "transcribe.text", json!({"mime": "audio/webm", "data": STANDARD.encode(vec![0; bytes])})).unwrap()
}

#[test]
fn a_known_price_for_a_letter_is_counted_for_the_letters() {
    let (c, usage) = with(false);
    call(&c, "ada", "speak.read", json!({"text": "مرحبا"})).unwrap();
    let u = usage.0.lock().unwrap()[0].1.clone();
    assert_eq!((u["cost"].clone(), u["estimated"].clone()), (json!({"amount": 2.5, "currency": "USD"}), json!(true)), "five letters, not their bytes");
}

#[test]
fn what_was_charged_for_hearing_stands_and_is_not_told_to_the_person() {
    let (c, usage) = with(true);
    assert_eq!(hear(&c, 750), json!({"text": "Milk"}));
    let u = usage.0.lock().unwrap()[0].1.clone();
    assert_eq!((u["cost"].clone(), u["estimated"].clone()), (json!({"amount": 0.125, "currency": "USD"}), Value::Null));
}

#[test]
fn without_a_word_of_it_the_longest_the_sound_can_be_is_counted() {
    let (c, usage) = with(false);
    hear(&c, 1500);
    assert_eq!(usage.0.lock().unwrap()[0].1["cost"], json!({"amount": 0.5, "currency": "USD"}), "two seconds at most");
}

#[test]
fn a_price_is_no_business_of_the_list() {
    let (c, _) = with(false);
    assert_eq!(call(&c, "ada", "speak.voices", json!({})).unwrap()["voices"], json!([{"id": "@test/shop:s:eve", "title": {"en": "Shop"}, "name": "eve"}]));
    assert_eq!(call(&c, "ada", "transcribe.engines", json!({})).unwrap()["engines"], json!([{"id": "@test/shop:s", "title": {"en": "Shop"}}]));
}
