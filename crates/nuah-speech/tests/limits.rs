// SPDX-License-Identifier: Apache-2.0
//! Reading aloud and writing down beside the real limits: what is wanted and cannot answer stops the work before the vendor hears of it.
mod common;
#[path = "../../nuah-spending/tests/states/mod.rs"]
mod states;
use base64::{engine::general_purpose::STANDARD, Engine};
use common::{json, set_up, Value, Vendor};
use nuah_adapters::NetPublic;
use nuah_speech::*;
use states::*;
use std::sync::Arc;

fn product(v: Vendor, plugins: Vec<Arc<dyn nuah_kernel::Plugin>>, compat: &'static str, op: &'static str, input: Value) -> Product {
    let mut all: Vec<Arc<dyn nuah_kernel::Plugin>> = vec![Arc::new(NetPublic { allow_private: true })];
    all.extend(plugins);
    Product {
        plugins: all,
        settings: vec![(compat, set_up(&v.url, if op == "speak.read" { json!({"voice": "alloy"}) } else { json!({}) }))],
        prepare: Box::new(|_| ()),
        spend: Box::new(move |c| call(c, "ada", op, input.clone())),
        asked: Box::new(move || v.times()),
    }
}
fn speak() -> Product {
    let v = Vendor::new(200, "audio/mpeg", b"ID3-sound");
    product(v, vec![Arc::new(Speak), Arc::new(SpeakCompat)], "@nuah/speak-compat", "speak.read", json!({"text": "Hi"}))
}
fn transcribe() -> Product {
    let v = Vendor::new(200, "application/json", br#"{"text": "Buy milk"}"#);
    let sound = json!({"mime": "audio/webm", "data": STANDARD.encode(b"x")});
    product(v, vec![Arc::new(Transcribe), Arc::new(TranscribeCompat)], "@nuah/transcribe-compat", "transcribe.text", sound)
}

#[test]
fn a_limit_holds_beside_the_real_budgets() {
    a_real_limit_holds("speak", speak, |e| assert!(e.reason.as_deref() == Some("speak.over_budget") && e.params["why"].is_string(), "{e:?}"));
    a_real_limit_holds("transcribe", transcribe, |e| assert_eq!(e.reason.as_deref(), Some("transcribe.over_budget")));
}
#[test]
fn only_limits_somebody_wants_stop_a_voice() {
    only_wanted_limits_stop_the_work("speak", speak);
}
#[test]
fn only_limits_somebody_wants_stop_a_transcript() {
    only_wanted_limits_stop_the_work("transcribe", transcribe);
}
