// SPDX-License-Identifier: Apache-2.0
//! The key belongs to the host it was given for: whoever changes the address must not be able to have it sent to himself.
mod common;
use common::*;
use nuah_speech::*;
use std::sync::Arc;

const SPEAK: &str = "@nuah/speak-compat";
const HEARS: &str = "@nuah/transcribe-compat";

/// Both kinds of work with the same address and key.
fn both(url: &str, key: &str, usage: &Usage) -> Core {
    let s = |more: Value| {
        let mut s = set_up(url, more);
        s["api_key"] = json!(key);
        s
    };
    start(vec![Arc::new(Speak), Arc::new(SpeakCompat), Arc::new(Transcribe), Arc::new(TranscribeCompat), Arc::new(usage.clone())], &[(SPEAK, s(json!({"voice": "alloy"}))), (HEARS, s(json!({})))])
}
fn work(c: &Core) -> [(&'static str, Result<Value>); 2] {
    [("speak", call(c, "ada", "speak.read", json!({"text": "Hi"}))), ("transcribe", call(c, "ada", "transcribe.text", json!({"mime": "audio/ogg", "data": "AAAA"})))]
}
/// Answers both: words in a sound's clothes would be refused by one of them.
fn answers() -> Vendor {
    Vendor::new(200, "audio/mpeg", br#"{"text": "hi"}"#)
}
fn refused(v: &Vendor, key: &str, why: &str) {
    let usage = Usage::default();
    for (ns, got) in work(&both(&v.url, key, &usage)) {
        let said = got.as_ref().expect_err("it should be refused").message.clone();
        assert!(said.contains("the key was not given for this address"), "{said}");
        assert_eq!(reason(got), format!("{ns}.{why}"));
    }
    assert_eq!(v.times(), 0, "nothing is sent");
    assert!(usage.0.lock().unwrap().is_empty(), "nothing was spent");
}

#[test]
fn at_the_host_it_was_given_for_the_key_goes_along() {
    let v = answers();
    for (ns, got) in work(&both(&v.url, &key_of(&v.url), &Usage::default())) {
        assert!(got.is_ok(), "{ns}: {got:?}");
        assert!(v.last().1.to_lowercase().contains(&format!("authorization: bearer {KEY}")), "{}", v.last().1);
    }
    assert_eq!(v.times(), 2);
}

#[test]
fn another_address_with_the_old_key_is_sent_nothing() {
    let (old, new) = (answers(), answers());
    refused(&new, &key_of(&old.url), "key_elsewhere");
    assert_eq!(old.times(), 0);
}

#[test]
fn a_key_that_names_no_host_is_refused_in_words() {
    refused(&answers(), KEY, "key_elsewhere");
    refused(&answers(), &format!("Bearer {KEY}"), "key_elsewhere");
}

#[test]
fn a_service_without_a_key_needs_no_host() {
    let v = answers();
    for (ns, got) in work(&both(&v.url, "", &Usage::default())) {
        assert!(got.is_ok(), "{ns}: {got:?}");
        assert!(!v.last().1.to_lowercase().contains("authorization"));
    }
}

#[test]
fn a_key_does_not_travel_in_the_open_to_another_machine() {
    let usage = Usage::default();
    for (ns, got) in work(&both("http://voice.example/v1", &format!("voice.example:80 {KEY}"), &usage)) {
        assert_eq!(reason(got), format!("{ns}.not_set_up"));
    }
    assert!(usage.0.lock().unwrap().is_empty());
}

#[test]
fn a_redirect_is_not_followed() {
    let target = answers();
    for status in [301, 302, 303, 307, 308] {
        let v = Vendor::moved(status, &format!("{}/audio/speech", target.url));
        let usage = Usage::default();
        for (ns, got) in work(&both(&v.url, &key_of(&v.url), &usage)) {
            assert_eq!(got.as_ref().unwrap_err().params["status"], status);
            assert_eq!(reason(got), format!("{ns}.refused"));
        }
        assert_eq!(v.times(), 2);
        assert!(usage.0.lock().unwrap().is_empty(), "nothing was spent");
    }
    assert_eq!(target.times(), 0, "neither the words, the sound nor the key go on");
}
