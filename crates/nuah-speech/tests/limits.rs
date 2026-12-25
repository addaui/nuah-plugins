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
    speaks(200)
}
fn speaks(status: u16) -> Product {
    let v = Vendor::new(status, "audio/mpeg", b"ID3-sound");
    product(v, vec![Arc::new(Speak), Arc::new(SpeakCompat)], "@nuah/speak-compat", "speak.read", json!({"text": "Hi"}))
}
fn transcribe() -> Product {
    hears(200)
}
fn hears(status: u16) -> Product {
    let v = Vendor::new(status, "application/json", br#"{"text": "Buy milk"}"#);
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
#[test]
fn of_two_at_once_with_money_for_one_one_is_sent() {
    two_at_once_with_money_for_one("speak", 2.0, speak, |e| assert_eq!(e.reason.as_deref(), Some("speak.over_budget")));
    two_at_once_with_money_for_one("transcribe", 2.0, transcribe, |e| assert_eq!(e.reason.as_deref(), Some("transcribe.over_budget")));
}
#[test]
fn an_end_nobody_knows_counts_in_full_and_a_clear_refusal_not_at_all() {
    for status in [500, 408] {
        an_unknown_end_counts_in_full("speak", 2.0, || speaks(status));
        an_unknown_end_counts_in_full("transcribe", 2.0, || hears(status));
    }
    a_clear_refusal_costs_nothing("speak", 2.0, || speaks(401));
    a_clear_refusal_costs_nothing("transcribe", 2.0, || hears(429));
}
/// It takes the words and never answers.
#[test]
fn a_timeout_counts_in_full() {
    let silent = || {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let (url, times) = (format!("http://{}/v1", l.local_addr().unwrap()), Arc::new(std::sync::atomic::AtomicUsize::new(0)));
        let seen = times.clone();
        std::thread::spawn(move || {
            let mut open = vec![];
            for s in l.incoming() {
                seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                open.push(s);
            }
        });
        let mut p = speak();
        (p.settings[0].1["api_key"], p.settings[0].1["base_url"], p.settings[0].1["timeout_seconds"]) = (json!(common::key_of(&url)), json!(url), json!(1));
        p.asked = Box::new(move || times.load(std::sync::atomic::Ordering::SeqCst));
        p
    };
    an_unknown_end_counts_in_full("speak", 2.0, silent);
}
