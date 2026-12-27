// SPDX-License-Identifier: Apache-2.0
//! Ada has a text read aloud in a product that has no chat. She cannot have it read past the budget, and Sam, who may not use it, cannot at all.
mod common;
use base64::{engine::general_purpose::STANDARD, Engine};
use common::*;
use nuah_prefs::Prefs;
use nuah_speech::*;
use std::sync::Arc;

const COMPAT: &str = "@nuah/speak-compat";

fn with_vendor(v: &Vendor, voice: &str) -> Core {
    start(vec![Arc::new(Speak), Arc::new(SpeakCompat)], &[(COMPAT, set_up(&v.url, json!({"voice": voice})))])
}
fn sound() -> Vendor {
    Vendor::new(200, "audio/mpeg", b"ID3-sound")
}

#[test]
fn a_text_is_read_aloud_with_no_chat() {
    let v = sound();
    let c = with_vendor(&v, "alloy");
    let got = call(&c, "ada", "speak.read", json!({"text": "  Hello there "})).unwrap();
    assert_eq!(got, json!({"mime": "audio/mpeg", "data": STANDARD.encode(b"ID3-sound"), "cut": false}));
    let (line, head, body) = v.last();
    assert_eq!(line, "POST /v1/audio/speech HTTP/1.1");
    assert!(head.to_lowercase().contains(&format!("authorization: bearer {KEY}")), "{head}");
    assert_eq!(serde_json::from_slice::<Value>(&body).unwrap(), json!({"model": "m-1", "input": "Hello there", "voice": "alloy", "response_format": "mp3"}));
}

#[test]
fn who_may_not_use_it_is_refused_and_nobody_reaches_the_vendor_past_it() {
    let v = sound();
    let c = with_vendor(&v, "alloy");
    let guest = Identity::new("sam", "sam", &[]);
    assert_eq!(c.call_as(&guest, "speak.read", json!({"text": "Hi"}), None).unwrap_err().category, Category::Denied);
    for role in ["member", "admin"] {
        let e = c.call_as(&Identity::new("sam", "sam", &[role]), "speak-compat.run", json!({"text": "Hi", "voice": "alloy"}), None).unwrap_err();
        assert_eq!(e.category, Category::Denied, "{role}");
    }
    assert_eq!(v.times(), 0);
}

#[test]
fn alone_it_says_that_no_voice_is_there_so_a_screen_can_use_its_own() {
    let c = start(vec![Arc::new(Speak)], &[]);
    assert_eq!(call(&c, "ada", "speak.voices", json!({})).unwrap(), json!({"voices": [], "chosen": null}));
    assert_eq!(reason(call(&c, "ada", "speak.read", json!({"text": "Hi"}))), "speak.not_set_up");
    let half = start(vec![Arc::new(Speak), Arc::new(SpeakCompat)], &[(COMPAT, json!({"base_url": "https://voice.example/v1"}))]);
    assert_eq!(call(&half, "ada", "speak.voices", json!({})).unwrap()["voices"], json!([]), "half set up is not set up");
}

#[test]
fn what_is_read_is_cut_at_a_space_and_nothing_is_not_read() {
    let v = sound();
    let c = with_vendor(&v, "alloy");
    for t in ["", "  \n "] {
        assert_eq!(reason(call(&c, "ada", "speak.read", json!({"text": t}))), "speak.nothing");
    }
    assert_eq!(v.times(), 0);
    let got = call(&c, "ada", "speak.read", json!({"text": "صوت واحد ".repeat(1000)})).unwrap();
    assert_eq!(got["cut"], true);
    let sent = serde_json::from_slice::<Value>(&v.last().2).unwrap()["input"].as_str().unwrap().to_string();
    assert!(sent.chars().count() <= LETTERS && sent.chars().count() > LETTERS - 10);
    assert!(sent.ends_with("صوت") || sent.ends_with("واحد"), "no word is cut");
    assert_eq!(spoken(&"x".repeat(10_000)).chars().count(), LETTERS);
    assert_eq!(spoken(&"x".repeat(LETTERS)).chars().count(), LETTERS);
}

#[test]
fn a_vendor_that_fails_is_told_plainly_and_without_the_key() {
    let read = |v: &Vendor| call(&with_vendor(v, "alloy"), "ada", "speak.read", json!({"text": "Hi"}));
    let refused = Vendor::new(401, "application/json", format!("{{\"error\": \"bad key {KEY}\"}}").as_bytes());
    assert_eq!(read(&refused).unwrap_err().params["status"], 401);
    assert_eq!(reason(read(&refused)), "speak.refused");
    assert_eq!(reason(read(&Vendor::new(200, "application/json", b"{\"error\": \"later\"}"))), "speak.bad_answer");
    assert_eq!(reason(read(&Vendor::new(200, "audio/mpeg", b""))), "speak.bad_answer");
    assert_eq!(reason(read(&Vendor::new(200, "audio/mpeg", &vec![0; (16 << 20) + 1]))), "speak.bad_answer", "half a sound is not handed out as a whole one");
    // a port that was free a moment ago
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let down = Vendor { url: format!("http://{free}/v1"), asked: Default::default() };
    assert_eq!(reason(read(&down)), "speak.unreachable");
}

/// Another plugin with a voice, which says what it was asked for.
struct Parrot;
impl Plugin for Parrot {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/parrot", "version": "1", "namespaces": ["parrot"], "requires": {"extension_points": ["speak.voice@^1"]},
            "provides": [{"extension_point": "speak.voice", "operations": ["parrot.run"], "data": {"id": "polly", "title": {"en": "Polly"}, "op": "parrot.run"}}],
            "permissions": {"parrot.run": {"default": ["plugin:@nuah/speak"]}},
            "operations": {"parrot.run": {"kind": "outbound", "permission": "parrot.run", "input": {"type": "object"}, "output": {"type": "object"}}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("speak.voice", |_, _| Ok(json!({"ready": true})));
        b.outbound("parrot.run", |cx, _| {
            assert_eq!(cx.who().acting_for.as_deref(), Some("ada"), "it can tell for whom");
            Ok(json!({"mime": "audio/ogg", "data": ""}))
        });
    }
}
const ALLOY: &str = "@nuah/speak-compat:compat:alloy";
const ECHO: &str = "@nuah/speak-compat:compat:echo";
const POLLY: &str = "@test/parrot:polly";

#[test]
fn a_person_keeps_a_voice_and_is_told_when_it_is_gone() {
    let v = sound();
    let c = start(vec![Arc::new(Speak), Arc::new(SpeakCompat), Arc::new(Parrot), Arc::new(Prefs)], &[(COMPAT, set_up(&v.url, json!({"voice": "alloy, echo"})))]);
    let list = call(&c, "ada", "speak.voices", json!({})).unwrap();
    assert_eq!(list, json!({"chosen": null, "voices": [
        {"id": ALLOY, "title": {"en": "Compatible endpoint", "ar": "خدمة متوافقة"}, "name": "alloy"}, {"id": ECHO, "title": {"en": "Compatible endpoint", "ar": "خدمة متوافقة"}, "name": "echo"}, {"id": POLLY, "title": {"en": "Polly"}}]}));
    let read = |who: &str, more: Value| {
        let mut i = json!({"text": "Hi"});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        call(&c, who, "speak.read", i)
    };
    assert_eq!(reason(read("ada", json!({}))), "speak.choose", "no order chooses between two plugins");
    assert_eq!(v.times(), 0);
    call(&c, "ada", "prefs.set", json!({"speak.voice": ECHO})).unwrap();
    assert_eq!(call(&c, "ada", "speak.voices", json!({})).unwrap()["chosen"], ECHO);
    assert_eq!(call(&c, "sam", "speak.voices", json!({})).unwrap()["chosen"], Value::Null, "her choice is hers");
    read("ada", json!({})).unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&v.last().2).unwrap()["voice"], "echo");
    assert_eq!(read("ada", json!({"voice": POLLY})).unwrap()["mime"], "audio/ogg", "for once another");
    call(&c, "ada", "prefs.set", json!({"speak.voice": "@test/owl:hoot"})).unwrap();
    assert_eq!(reason(read("ada", json!({}))), "speak.gone", "her words go to nobody she did not choose");
    assert_eq!(v.times(), 1);
}

#[test]
fn the_administrator_chooses_for_whoever_did_not() {
    let v = sound();
    let all: Vec<Arc<dyn Plugin>> = vec![Arc::new(Speak), Arc::new(SpeakCompat), Arc::new(Parrot)];
    let c = start(all, &[(COMPAT, set_up(&v.url, json!({"voice": "alloy"}))), ("@nuah/speak", json!({"voice": ALLOY}))]);
    assert_eq!(call(&c, "ada", "speak.voices", json!({})).unwrap()["chosen"], ALLOY);
    call(&c, "ada", "speak.read", json!({"text": "Hi"})).unwrap();
    assert_eq!(v.times(), 1);
}

#[test]
fn it_is_counted_for_the_person_without_a_word_of_the_text() {
    let (v, usage) = (sound(), Usage::default());
    let c = start(vec![Arc::new(Speak), Arc::new(SpeakCompat), Arc::new(usage.clone())], &[(COMPAT, set_up(&v.url, json!({"voice": "alloy"})))]);
    call(&c, "ada", "speak.read", json!({"text": "secret"})).unwrap();
    assert_eq!(*usage.0.lock().unwrap(), [("ada".to_string(), json!({"source": "speak", "what": ALLOY, "units": {"letters": 6}, "ok": true, "shared": true}))]);
}

#[test]
fn a_used_up_or_unreadable_budget_stops_it_before_the_vendor() {
    for (word, why) in [("month is full", "speak.over_budget"), ("broken", "speak.budget_unknown")] {
        let v = sound();
        let c = start(vec![Arc::new(Speak), Arc::new(SpeakCompat), Arc::new(Budgets(word, "0.1.0"))], &[(COMPAT, set_up(&v.url, json!({"voice": "alloy"})))]);
        assert_eq!(reason(call(&c, "ada", "speak.read", json!({"text": "Hi"}))), why);
        assert_eq!(v.times(), 0);
    }
}

#[test]
fn budgets_that_were_not_granted_stop_it_too() {
    let v = sound();
    let c = start_without(vec![Arc::new(Speak), Arc::new(SpeakCompat), Arc::new(Budgets("allowed", "0.1.0"))], &[(COMPAT, set_up(&v.url, json!({"voice": "alloy"})))], &["call:@nuah/budgets:budgets.reserve"]);
    assert_eq!(reason(call(&c, "ada", "speak.read", json!({"text": "Hi"}))), "speak.budget_unknown");
}

/// Whether limits of a later release still mean the same is not known, so nothing is spent on a guess.
#[test]
fn budgets_of_a_later_release_stop_it_until_somebody_has_looked() {
    let v = sound();
    let c = start(vec![Arc::new(Speak), Arc::new(SpeakCompat), Arc::new(Budgets("full", "7.0.0"))], &[(COMPAT, set_up(&v.url, json!({"voice": "alloy"})))]);
    assert_eq!(reason(call(&c, "ada", "speak.read", json!({"text": "Hi"}))), "speak.budget_unknown");
}

#[test]
fn both_plugins_live_together_and_the_log_holds_nothing_that_was_said() {
    let (says, hears, diary) = (sound(), Vendor::new(500, "text/plain", b"I heard: pineapple"), Diary::default());
    let c = start(vec![Arc::new(Speak), Arc::new(SpeakCompat), Arc::new(Transcribe), Arc::new(TranscribeCompat), Arc::new(diary.clone())], &[(COMPAT, set_up(&says.url, json!({"voice": "alloy"}))), ("@nuah/transcribe-compat", set_up(&hears.url, json!({})))]);
    call(&c, "ada", "speak.read", json!({"text": "pineapple"})).unwrap();
    assert_eq!(reason(call(&c, "ada", "transcribe.text", json!({"mime": "audio/ogg", "data": STANDARD.encode("pineapple")}))), "transcribe.refused");
    // the log is written on a thread of its own, in order; the last line is this failure
    let written = || diary.0.lock().unwrap().join("\n");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !written().contains("\"transcribe.text\"") && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let log = written();
    assert!(log.contains("\"transcribe.text\""), "the failure is in the log: {log}");
    for word in ["pineapple", &STANDARD.encode("pineapple"), KEY, "127.0.0.1"] {
        assert!(!log.contains(word), "{word} in {log}");
    }
}

#[test]
fn the_pretend_voice_needs_no_network() {
    let c = start(vec![Arc::new(Speak), Arc::new(SpeakFake)], &[]);
    let got = call(&c, "ada", "speak.read", json!({"text": "Hi"})).unwrap();
    assert_eq!(got["mime"], "audio/wav");
    let wav = STANDARD.decode(got["data"].as_str().unwrap()).unwrap();
    assert_eq!((wav.len(), &wav[..4], &wav[36..40]), (44, &b"RIFF"[..], &b"data"[..]));
}

/// Each model of a vendor reads with each of its voices. The first model's voices keep the names they had alone.
#[test]
fn several_models_of_one_vendor_give_more_voices() {
    let v = sound();
    let c = start(vec![Arc::new(Speak), Arc::new(SpeakCompat)], &[("@nuah/speak-compat", set_up(&v.url, json!({"model": "tts-1, tts-hd", "voice": "alloy, nova"})))]);
    let all = call(&c, "ada", "speak.voices", json!({})).unwrap();
    let names: Vec<&str> = all["voices"].as_array().unwrap().iter().map(|e| e["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["alloy", "nova", "alloy (tts-hd)", "nova (tts-hd)"]);
    call(&c, "ada", "speak.read", json!({"text": "Hi", "voice": all["voices"][3]["id"]})).unwrap();
    let said: Value = serde_json::from_slice(&v.last().2).unwrap();
    assert_eq!((&said["model"], &said["voice"]), (&json!("tts-hd"), &json!("nova")));
    call(&c, "ada", "speak.read", json!({"text": "Hi", "voice": all["voices"][0]["id"]})).unwrap();
    let said: Value = serde_json::from_slice(&v.last().2).unwrap();
    assert_eq!((&said["model"], &said["voice"]), (&json!("tts-1"), &json!("alloy")));
}
