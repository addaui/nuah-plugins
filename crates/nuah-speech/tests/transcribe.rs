// SPDX-License-Identifier: Apache-2.0
//! Ada has a sound turned into text in a product that has no chat. Sam cannot have her file read, even when he knows its id.
mod common;
use base64::{engine::general_purpose::STANDARD, Engine};
use common::*;
use nuah_files::{Files, FilesDb};
use nuah_speech::*;
use std::sync::Arc;

const COMPAT: &str = "@nuah/transcribe-compat";

fn hears() -> Vendor {
    Vendor::new(200, "application/json", br#"{"text": " Buy milk. "}"#)
}
fn with_vendor(v: &Vendor, mut more: Vec<Arc<dyn Plugin>>) -> Core {
    more.extend([Arc::new(Transcribe) as Arc<dyn Plugin>, Arc::new(TranscribeCompat)]);
    start(more, &[(COMPAT, set_up(&v.url, json!({})))])
}
fn files() -> Vec<Arc<dyn Plugin>> {
    vec![Arc::new(Files), Arc::new(FilesDb)]
}
fn voice(bytes: &[u8]) -> Value {
    json!({"mime": "audio/webm;codecs=opus", "data": STANDARD.encode(bytes)})
}
fn put(c: &Core, name: &str, mime: &str, bytes: &[u8]) -> String {
    call(c, "ada", "files.put", json!({"name": name, "type": mime, "data": STANDARD.encode(bytes)})).unwrap()["id"].as_str().unwrap().into()
}

#[test]
fn a_sound_becomes_text_with_no_chat_and_no_files() {
    let v = hears();
    let c = with_vendor(&v, vec![]);
    assert_eq!(call(&c, "ada", "transcribe.text", voice(b"\x1aE\xdf\xa3 voice")).unwrap(), json!({"text": "Buy milk."}));
    let (line, head, body) = v.last();
    assert_eq!(line, "POST /v1/audio/transcriptions HTTP/1.1");
    assert!(head.to_lowercase().contains(&format!("authorization: bearer {KEY}")));
    let body = String::from_utf8_lossy(&body);
    for part in ["name=\"model\"\r\n\r\nm-1\r\n", "name=\"response_format\"\r\n\r\njson\r\n", "filename=\"sound.webm\"\r\nContent-Type: audio/webm\r\n\r\n", " voice\r\n--"] {
        assert!(body.contains(part), "{part:?} in {body}");
    }
}

#[test]
fn a_file_is_heard_for_its_owner_and_for_nobody_else() {
    let v = hears();
    let usage = Usage::default();
    let mut all = files();
    all.push(Arc::new(usage.clone()));
    let c = with_vendor(&v, all);
    let id = put(&c, "divorce lawyer.mp3", "audio/mpeg", b"ID3 hello");
    let sam = call(&c, "sam", "transcribe.text", json!({"file": id})).unwrap_err();
    let none = call(&c, "sam", "transcribe.text", json!({"file": "nothing"})).unwrap_err();
    assert_eq!((sam.category, &sam.message, &sam.reason), (Category::NotFound, &none.message, &none.reason), "and he cannot tell that it is there");
    assert_eq!((v.times(), usage.0.lock().unwrap().len()), (0, 0));
    assert_eq!(call(&c, "ada", "transcribe.text", json!({"file": id})).unwrap()["text"], "Buy milk.");
    let body = String::from_utf8_lossy(&v.last().2).to_string();
    assert!(body.contains("filename=\"sound.mp3\"") && body.contains("ID3 hello") && !body.contains("lawyer"), "the vendor does not need its name");
    assert_eq!(*usage.0.lock().unwrap(), [("ada".to_string(), json!({"source": "transcribe", "what": "@nuah/transcribe-compat:compat", "units": {"bytes": 9}, "ok": true, "shared": true, "item": {"type": "files.file", "id": id}}))]);
}

#[test]
fn what_is_no_sound_too_large_or_nothing_is_refused_before_the_vendor() {
    let v = hears();
    let c = with_vendor(&v, files());
    let ask = |i: Value| reason(call(&c, "ada", "transcribe.text", i));
    assert_eq!(ask(json!({"mime": "image/png", "data": "AAAA"})), "transcribe.not_a_sound");
    assert_eq!(ask(json!({"mime": "audio/webm", "data": "not base64!"})), "transcribe.not_a_sound");
    assert_eq!(ask(json!({"mime": "audio/webm", "data": ""})), "transcribe.nothing");
    assert_eq!(ask(voice(&vec![1; MAX_BYTES + 1])), "transcribe.too_big");
    assert_eq!(ask(json!({"file": put(&c, "a.txt", "text/plain", b"words")})), "transcribe.not_a_sound");
    assert_eq!(ask(json!({"file": put(&c, "a.ogg", "audio/ogg", b"")})), "transcribe.nothing");
    let big = call(&c, "ada", "files.start", json!({"name": "a.ogg", "type": "audio/ogg"})).unwrap()["id"].clone();
    for (n, piece) in [vec![1; MAX_BYTES], vec![1]].iter().enumerate() {
        call(&c, "ada", "files.append", json!({"id": big, "index": n, "data": STANDARD.encode(piece)})).unwrap();
    }
    call(&c, "ada", "files.finish", json!({"id": big})).unwrap();
    assert_eq!(ask(json!({"file": big})), "transcribe.too_big");
    for i in [json!({}), json!({"file": "x", "mime": "audio/ogg", "data": "AAAA"}), json!({"mime": "audio/ogg"})] {
        assert_eq!(ask(i), "transcribe.one_sound");
    }
    assert_eq!(v.times(), 0);
    call(&c, "ada", "transcribe.text", voice(&vec![1; MAX_BYTES])).expect("the largest is taken");
    call(&c, "ada", "transcribe.text", json!({"file": put(&c, "a.ogg", "audio/ogg", &vec![1; MAX_BYTES])})).expect("as a file too");
}

#[test]
fn every_kind_of_sound_a_browser_records_is_taken() {
    let v = hears();
    let c = with_vendor(&v, vec![]);
    for mime in ["audio/webm", "audio/ogg", "audio/mp4", "audio/mpeg", "audio/wav", "audio/x-wav", "Audio/OGG; codecs=opus"] {
        call(&c, "ada", "transcribe.text", json!({"mime": mime, "data": "AAAA"})).expect(mime);
    }
}

#[test]
fn alone_it_says_that_nothing_is_set_up_and_a_file_needs_files() {
    let c = start(vec![Arc::new(Transcribe)], &[]);
    assert_eq!(call(&c, "ada", "transcribe.engines", json!({})).unwrap(), json!({"engines": [], "chosen": null}));
    assert_eq!(reason(call(&c, "ada", "transcribe.text", voice(b"x"))), "transcribe.not_set_up");
    let v = hears();
    let c = with_vendor(&v, vec![]);
    assert_eq!(reason(call(&c, "ada", "transcribe.text", json!({"file": "x"}))), "transcribe.no_files");
}

#[test]
fn who_may_not_use_it_is_refused_and_nobody_reaches_the_vendor_past_it() {
    let v = hears();
    let c = with_vendor(&v, vec![]);
    let e = c.call_as(&Identity::new("sam", "sam", &[]), "transcribe.text", voice(b"x"), None).unwrap_err();
    assert_eq!(e.category, Category::Denied);
    assert_eq!(call(&c, "sam", "transcribe-compat.run", json!({"mime": "audio/ogg", "data": "AAAA", "name": "x"})).unwrap_err().category, Category::Denied);
    assert_eq!(v.times(), 0);
}

#[test]
fn a_vendor_that_fails_is_told_plainly_and_counted_as_failed() {
    for (v, why) in [(Vendor::new(500, "text/plain", KEY.as_bytes()), "transcribe.refused"), (Vendor::new(200, "text/html", b"<p>"), "transcribe.bad_answer"), (Vendor::new(200, "application/json", b"{}"), "transcribe.bad_answer")] {
        let usage = Usage::default();
        let c = with_vendor(&v, vec![Arc::new(usage.clone())]);
        assert_eq!(reason(call(&c, "ada", "transcribe.text", voice(b"x"))), why);
        assert_eq!(usage.0.lock().unwrap()[0].1["ok"], false);
    }
}

#[test]
fn a_used_up_budget_stops_it_before_the_vendor() {
    let v = hears();
    let c = with_vendor(&v, vec![Arc::new(Budgets("full", "0.1.0"))]);
    assert_eq!(reason(call(&c, "ada", "transcribe.text", voice(b"x"))), "transcribe.over_budget");
    assert_eq!(v.times(), 0);
}

#[test]
fn between_two_engines_the_administrator_or_the_caller_chooses() {
    let v = hears();
    let both = |settings: Value| start(vec![Arc::new(Transcribe), Arc::new(TranscribeCompat), Arc::new(TranscribeFake)], &[(COMPAT, set_up(&v.url, json!({}))), ("@nuah/transcribe", settings)]);
    let c = both(json!({}));
    assert_eq!(reason(call(&c, "ada", "transcribe.text", voice(b"x"))), "transcribe.choose");
    let mut one = voice(b"four");
    one["engine"] = json!("@nuah/transcribe-fake:pretend");
    assert_eq!(call(&c, "ada", "transcribe.text", one).unwrap()["text"], "this is a sound (4 bytes)");
    let c = both(json!({"engine": "@nuah/transcribe-compat:compat"}));
    assert_eq!(call(&c, "ada", "transcribe.text", voice(b"x")).unwrap()["text"], "Buy milk.");
}

/// Both together keep nothing: neither has a place to.
#[test]
fn nothing_can_be_kept() {
    for m in [Speak.manifest(), Transcribe.manifest(), SpeakCompat.manifest(), TranscribeCompat.manifest()] {
        assert!(m.data.collections.is_empty() && m.events.is_empty(), "{}", m.id);
    }
}

/// An administrator who names several models lets people choose; whoever does not gets the first, also under the name it had alone.
#[test]
fn several_models_of_one_vendor_are_several_to_choose_from() {
    let v = hears();
    let c = start(vec![Arc::new(Transcribe), Arc::new(TranscribeCompat)], &[(COMPAT, set_up(&v.url, json!({"model": "fast-1, exact-2"})))]);
    let all = call(&c, "ada", "transcribe.engines", json!({})).unwrap();
    let ids: Vec<&str> = all["engines"].as_array().unwrap().iter().map(|e| e["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["@nuah/transcribe-compat:compat:fast-1", "@nuah/transcribe-compat:compat:exact-2"]);
    assert_eq!((&all["engines"][1]["name"], &all["chosen"]), (&json!("exact-2"), &json!(ids[0])));
    let asks = |engine: Option<&str>| {
        let mut i = voice(b"x");
        if let Some(e) = engine {
            i["engine"] = json!(e);
        }
        call(&c, "ada", "transcribe.text", i).unwrap();
        String::from_utf8_lossy(&v.last().2).to_string()
    };
    assert!(asks(None).contains("name=\"model\"\r\n\r\nfast-1\r\n"));
    assert!(asks(Some(ids[1])).contains("name=\"model\"\r\n\r\nexact-2\r\n"));
    assert!(asks(Some("@nuah/transcribe-compat:compat")).contains("fast-1"), "what was chosen before there were several still works");
    let mut gone = voice(b"x");
    gone["engine"] = json!("@nuah/transcribe-compat:compat:none");
    assert_eq!(reason(call(&c, "ada", "transcribe.text", gone)), "transcribe.gone");
}
