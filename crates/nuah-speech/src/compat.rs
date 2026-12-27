// SPDX-License-Identifier: Apache-2.0
//! Any vendor that speaks the common formats: `/audio/speech` and `/audio/transcriptions`. The address and the key are the administrator's.
use crate::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use url::{Host, Url};

/// The largest answer to reading aloud, in bytes.
const MAX_SOUND: usize = 16 << 20;

fn settings_schema(more: Value) -> Value {
    let mut s = json!({"type": "object", "additionalProperties": false, "properties": {
        "base_url": {"type": "string", "maxLength": 500, "title": "Address", "description": "For example https://api.example.com/v1", "x-tier": "operator", "x-apply": "live"},
        "model": {"type": "string", "maxLength": 200, "title": "Model", "description": "As the vendor names it. Several, with commas between, let people choose; the first is for whoever chose none", "x-tier": "operator", "x-apply": "live"},
        "api_key": {"type": "string", "maxLength": 1000, "x-secret": true, "title": "Key", "description": "The host of the address, a space, and the key: api.example.com sk-1234. It is sent to that host only, so with another address the key is given again. Kept secret", "x-tier": "operator", "x-apply": "live"},
        "timeout_seconds": {"type": "integer", "minimum": 1, "maximum": 600, "default": 120, "title": "Wait at most (seconds)", "x-tier": "operator", "x-apply": "live"}}});
    s["properties"].as_object_mut().expect("properties").extend(more.as_object().cloned().unwrap_or_default());
    s
}

fn is_set(s: &Value, keys: &[&str]) -> bool {
    keys.iter().all(|k| !text(s, k).trim().is_empty())
}

/// Every voice with the model that reads with it: `(name, model, voice)`. The first model's voices need no more than their own name.
fn voices(s: &Value) -> Vec<(String, String, String)> {
    let voices = named(s, "voice");
    let models = named(s, "model").into_iter().enumerate();
    models.flat_map(|(n, m)| voices.iter().map(move |v| (if n == 0 { v.clone() } else { format!("{v} ({m})") }, m.clone(), v.clone())).collect::<Vec<_>>()).take(100).collect()
}

type Origin = (String, Option<u16>);

fn origin(u: &Url) -> Option<Origin> {
    (u.username().is_empty() && u.password().is_none()).then(|| Some((u.host_str()?.to_string(), u.port_or_known_default())))?
}

/// The host an administrator wrote, with its port when it is an unusual one.
fn host_of(host: &str) -> Option<Origin> {
    Url::parse(&format!("https://{host}")).ok().as_ref().and_then(origin)
}

/// The key, empty when there is none. It stands behind the host it was given for and goes to no other: whoever changes the address cannot
/// read the key, and must not be able to have it sent to himself. None when it is for another host, or for none that is named.
fn key_for<'a>(settings: &'a Value, base: &Url) -> Option<&'a str> {
    let said = text(settings, "api_key").trim();
    if said.is_empty() {
        return Some("");
    }
    let (host, key) = said.split_once(char::is_whitespace)?;
    (host_of(host)? == origin(base)?).then_some(key.trim())
}

/// Nobody between here and there can read what is sent: it is encrypted, or it does not leave this machine.
fn closed(u: &Url) -> bool {
    u.scheme() == "https"
        || match u.host() {
            Some(Host::Domain(d)) => d == "localhost",
            Some(Host::Ipv4(a)) => a.is_loopback(),
            Some(Host::Ipv6(a)) => a.is_loopback(),
            None => false,
        }
}

/// Send it and answer what came back whole. Errors say nothing of the address, the key or the vendor's words.
fn post(cx: &Outbound, ns: &str, path: &str, kind: &str, body: Vec<u8>, max_bytes: usize) -> Result<NetResponse> {
    let s = cx.settings();
    let unusable = |message| refuse(Category::Invalid, ns, "not_set_up", message);
    let base = Url::parse(text(&s, "base_url").trim()).ok().filter(|u| matches!(u.scheme(), "http" | "https") && origin(u).is_some()).ok_or_else(|| unusable("the address of the service cannot be used"))?;
    let key = key_for(&s, &base).ok_or_else(|| refuse(Category::Invalid, ns, "key_elsewhere", "the key was not given for this address; an administrator gives it again"))?;
    if !key.is_empty() && !closed(&base) {
        return Err(unusable("the key would travel in the open; the address needs https"));
    }
    let mut req = NetRequest::get(&format!("{}/audio/{path}", base.as_str().trim_end_matches('/'))).header("content-type", kind);
    req.method = "POST".into();
    if !key.is_empty() {
        req = req.header("authorization", &format!("Bearer {key}"));
    }
    // neither the words, the sound nor the key go on to wherever it points
    req.follow = false;
    req.body = Some(body);
    req.timeout_ms = s["timeout_seconds"].as_u64().unwrap_or(120) * 1000;
    req.max_bytes = max_bytes;
    let r = cx.net()?.fetch(&req).map_err(|_| refuse(Category::Internal, ns, "unreachable", "the vendor cannot be reached"))?;
    if !(200..300).contains(&r.status) {
        return Err(refuse(Category::Internal, ns, "refused", "the vendor refused").with_params(json!({"status": r.status})));
    }
    if r.truncated {
        return Err(bad_answer(ns));
    }
    Ok(r)
}

fn bad_answer(ns: &str) -> Error {
    refuse(Category::Internal, ns, "bad_answer", "the vendor answered something unusable")
}

fn failures(ns: &str) -> Value {
    json!({format!("{ns}.not_set_up"): "The address of the service cannot be used", format!("{ns}.key_elsewhere"): "The key was not given for this address", format!("{ns}.unreachable"): "The vendor cannot be reached; it may have done the work", format!("{ns}.refused"): "The vendor refused", format!("{ns}.bad_answer"): "The vendor answered something unusable"})
}

pub struct SpeakCompat;
impl Plugin for SpeakCompat {
    fn manifest(&self) -> Manifest {
        manifest(json!({
            "id": "@nuah/speak-compat", "version": "0.2.0", "name": "Voice (compatible endpoint)", "namespaces": ["speak-compat"],
            "description": "Voices of any vendor that speaks the common speech format",
            "requires": {"capabilities": ["net"], "extension_points": ["speak.voice@^1"]},
            "provides": [{"extension_point": "speak.voice", "operations": ["speak-compat.run"], "data": {"id": "compat", "title": {"en": "Compatible endpoint", "ar": "خدمة متوافقة"}, "op": "speak-compat.run"}}],
            "settings_schema": settings_schema(json!({"voice": {"type": "string", "maxLength": 1000, "title": "Voice", "description": "As the vendor names it (for example alloy). Several, with commas between, let people choose", "x-tier": "operator", "x-apply": "live"}})),
            "permissions": {"speak-compat.run": {"description": "Used by @nuah/speak itself, never by a person", "default": ["plugin:@nuah/speak"]}},
            "operations": {"speak-compat.run": {"kind": "outbound", "permission": "speak-compat.run", "description": "Ask the vendor to read a text",
                "input": {"type": "object", "required": ["text"], "additionalProperties": false, "properties": {"text": {"type": "string"}, "voice": {"type": "string"}}},
                "output": {"type": "object", "required": ["mime", "data"], "properties": {"mime": {"type": "string"}, "data": {"type": "string"}}},
                "effects": {"changes": "Nothing here", "external": "Sends the text to the vendor", "cost": "What the vendor asks for the letters", "recovery": "irreversible", "retry": "unsafe", "cancel": "finishes", "unknown_outcome": "speak-compat.unreachable"},
                "reasons": failures("speak-compat")}}
        }))
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("speak.voice", |tx, _| {
            let s = tx.settings();
            let names: Vec<String> = voices(&s).into_iter().map(|v| v.0).collect();
            Ok(json!({"ready": is_set(&s, &["base_url"]) && !names.is_empty(), "voices": names}))
        });
        b.outbound("speak-compat.run", |cx, i| {
            const NS: &str = "speak-compat";
            let s = cx.settings();
            let (_, model, voice) = voices(&s).into_iter().find(|v| i["voice"] == v.0.as_str()).ok_or_else(|| refuse(Category::Invalid, NS, "not_set_up", "that voice is not here any more"))?;
            let body = json!({"model": model, "input": i["text"], "voice": voice, "response_format": "mp3"});
            let r = post(cx, NS, "speech", "application/json", body.to_string().into_bytes(), MAX_SOUND)?;
            let said = r.header("content-type").unwrap_or("").split(';').next().unwrap_or("").trim().to_lowercase();
            // an answer in words is not a sound, whatever its status; one that names no type is what was asked for
            if r.body.is_empty() || said.starts_with("text/") || said == "application/json" {
                return Err(bad_answer(NS));
            }
            let mime = if said.starts_with("audio/") { said.as_str() } else { "audio/mpeg" };
            Ok(json!({"mime": mime, "data": STANDARD.encode(&r.body)}))
        });
    }
}

/// A form with a model name and one file, as the transcription format wants it.
fn form(boundary: &str, model: &str, name: &str, mime: &str, bytes: &[u8]) -> Vec<u8> {
    let clean = |s: &str| s.replace(['"', '\r', '\n'], "_");
    let mut out = Vec::with_capacity(bytes.len() + 500);
    for (k, v) in [("model", clean(model)), ("response_format", "json".into())] {
        out.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n").as_bytes());
    }
    out.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{}\"\r\nContent-Type: {}\r\n\r\n", clean(name), clean(mime)).as_bytes());
    out.extend_from_slice(bytes);
    out.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    out
}

pub struct TranscribeCompat;
impl Plugin for TranscribeCompat {
    fn manifest(&self) -> Manifest {
        manifest(json!({
            "id": "@nuah/transcribe-compat", "version": "0.2.0", "name": "Speech to text (compatible endpoint)", "namespaces": ["transcribe-compat"],
            "description": "Speech to text by any vendor that speaks the common transcription format",
            "requires": {"capabilities": ["net"], "extension_points": ["transcribe.engine@^1"]},
            "provides": [{"extension_point": "transcribe.engine", "operations": ["transcribe-compat.run"], "data": {"id": "compat", "title": {"en": "Compatible endpoint", "ar": "خدمة متوافقة"}, "op": "transcribe-compat.run"}}],
            "settings_schema": settings_schema(json!({})),
            "permissions": {"transcribe-compat.run": {"description": "Used by @nuah/transcribe itself, never by a person", "default": ["plugin:@nuah/transcribe"]}},
            "operations": {"transcribe-compat.run": {"kind": "outbound", "permission": "transcribe-compat.run", "description": "Ask the vendor for the words in a sound",
                "input": {"type": "object", "required": ["mime", "data", "name"], "additionalProperties": false, "properties": {"mime": {"type": "string"}, "data": {"type": "string"}, "name": {"type": "string"}, "model": {"type": "string"}}},
                "output": {"type": "object", "required": ["text"], "properties": {"text": {"type": "string"}}},
                "effects": {"changes": "Nothing here", "external": "Sends the sound to the vendor", "cost": "What the vendor asks for the sound", "recovery": "irreversible", "retry": "unsafe", "cancel": "finishes", "unknown_outcome": "transcribe-compat.unreachable"},
                "reasons": failures("transcribe-compat")}}
        }))
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("transcribe.engine", |tx, _| {
            let s = tx.settings();
            let models = named(&s, "model");
            let mut out = json!({"ready": is_set(&s, &["base_url"]) && !models.is_empty()});
            if models.len() > 1 {
                out["models"] = json!(models);
            }
            Ok(out)
        });
        b.outbound("transcribe-compat.run", |cx, i| {
            const NS: &str = "transcribe-compat";
            let bytes = STANDARD.decode(text(&i, "data")).map_err(|_| Error::invalid("data", "is not base64"))?;
            let boundary = format!("----nuah{}", cx.new_id());
            let models = named(&cx.settings(), "model");
            let model = models.iter().find(|m| i["model"] == m.as_str()).or(models.first()).ok_or_else(|| refuse(Category::Invalid, NS, "not_set_up", "no model is named"))?;
            let body = form(&boundary, model, text(&i, "name"), text(&i, "mime"), &bytes);
            let r = post(cx, NS, "transcriptions", &format!("multipart/form-data; boundary={boundary}"), body, 1 << 20)?;
            let said: Value = serde_json::from_slice(&r.body).map_err(|_| bad_answer(NS))?;
            let words = said["text"].as_str().ok_or_else(|| bad_answer(NS))?;
            Ok(json!({"text": words.trim()}))
        });
    }
}
