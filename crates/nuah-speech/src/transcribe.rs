// SPDX-License-Identifier: Apache-2.0
use crate::*;

/// The largest sound, in bytes: one piece of a file.
pub const MAX_BYTES: usize = 4 << 20;
/// The kinds of sound taken, and the end of the name each is sent under.
pub const SOUNDS: [(&str, &str); 6] = [("audio/webm", "webm"), ("audio/ogg", "ogg"), ("audio/mp4", "mp4"), ("audio/mpeg", "mp3"), ("audio/wav", "wav"), ("audio/x-wav", "wav")];
/// The fewest bytes a second of speech takes in any of these kinds: how long a sound is, is not known here, only how long it can be.
const LEAST_A_SECOND: f64 = 750.0;
const POINT: &str = "transcribe.engine";
const NS: &str = "transcribe";

fn engines(tx: &mut Tx) -> Result<Vec<Value>> {
    let mut out = vec![];
    for (plugin, d, said) in ready(tx, POINT)? {
        let id = format!("{plugin}:{}", text(&d, "id"));
        let mut one = json!({"id": id, "title": d["title"], "op": d["op"], "plugin": plugin});
        if said["price"].is_object() {
            one["price"] = said["price"].clone();
        }
        match said["models"].as_array() {
            None => out.push(one),
            Some(names) => out.extend(names.iter().filter_map(|n| n.as_str()).map(|n| {
                let mut e = one.clone();
                e["id"] = json!(format!("{id}:{n}"));
                e["name"] = json!(n);
                e
            })),
        }
    }
    Ok(out)
}

fn chosen(tx: &mut Tx, list: &[Value], asked: &str) -> Result<Value> {
    let set = tx.settings();
    let asked = if asked.is_empty() { text(&set, "engine") } else { asked };
    // chosen when it had one model: the first of those it has now
    let first = list.iter().find(|e| text(e, "id").strip_prefix(asked).is_some_and(|rest| rest.starts_with(':') && rest[1..] == *text(e, "name")));
    pick(NS, list, first.filter(|_| !asked.is_empty()).map_or(asked, |e| text(e, "id")))
}

/// The kind of sound without its details, and the end of its name.
fn sound(mime: &str) -> Result<(&'static str, &'static str)> {
    let plain = mime.split(';').next().unwrap_or("").trim().to_lowercase();
    SOUNDS.into_iter().find(|(m, _)| *m == plain).ok_or_else(not_a_sound)
}
fn not_a_sound() -> Error {
    refuse(Category::Invalid, NS, "not_a_sound", "that is not a sound this can hear")
}

/// How many bytes this base64 holds, or none when it is not base64.
fn size(data: &str) -> Option<usize> {
    let d = data.trim_end_matches('=');
    let fits = data.len() % 4 == 0 && data.len() - d.len() <= 2 && d.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/');
    fits.then_some(d.len() * 3 / 4)
}

fn check(bytes: usize) -> Result<usize> {
    match bytes {
        0 => Err(refuse(Category::Invalid, NS, "nothing", "there is nothing to hear")),
        n if n > MAX_BYTES => Err(refuse(Category::Invalid, NS, "too_big", "a sound is at most 4 MB")),
        n => Ok(n),
    }
}

/// The person's own file, through the plugin that keeps it and with the person's rights.
fn from_file(cx: &Outbound, id: &str) -> Result<Value> {
    if cx.provider("files").is_none() {
        return Err(refuse(Category::Unsupported, NS, "no_files", "no files are kept here; send the sound itself"));
    }
    let about = cx.import("files", "files.info", json!({"id": id}))?;
    sound(text(&about, "type"))?;
    check(about["size"].as_u64().unwrap_or(0) as usize)?;
    cx.import("files", "files.read", json!({"id": id, "index": 0}))
}

pub struct Transcribe;

impl Plugin for Transcribe {
    fn manifest(&self) -> Manifest {
        let engine = json!({"type": "string", "maxLength": 300});
        let mut imports = nuah_spending::imports();
        imports["files"] = json!({"plugin": "@nuah/files", "version": ">=0.2, <1", "operations": ["files.info", "files.read"], "optional": true});
        manifest(json!({
            "id": "@nuah/transcribe", "version": "0.3.0", "name": "Speech to text", "namespaces": ["transcribe"],
            "description": "Turns a sound into text, with whichever plugin can",
            "requires": {"capabilities": ["call:transcribe.engine"], "extension_points": ["transcribe.engine@^1"]},
            "imports": imports,
            "defines": {"extension_points": {"transcribe.engine": {"policy": "many", "version": "1.2.0", "input": {"type": "object"},
                "description": "Turns a sound into text. `op` is the plugin's own outbound operation, stands under `operations` of the entry too, and is for this plugin only (its permission is by default `plugin:@nuah/transcribe`): it takes {mime, data (base64), name, model?}, at most 4 MB, answers {text}, and fails with a reason that ends in `.unreachable`, `.refused` or `.bad_answer`. The answer at the point says whether it is set up, and names its models when it has several; `model` is one of those. It may name the `price` of one second; an answer with a `cost` ({amount, currency}), as the vendor charged it, goes before that",
                "data": offer_data(),
                "output": {"type": "object", "required": ["ready"], "properties": {"ready": {"type": "boolean"}, "models": {"type": "array", "maxItems": 100, "items": {"type": "string"}}, "price": price()}}}}},
            "permissions": {"transcribe.use": {"description": "Have a sound turned into text", "default": ["admin", "member"]}},
            "settings_schema": {"type": "object", "additionalProperties": false, "properties": {
                "engine": {"type": "string", "maxLength": 300, "title": "Which one to use", "description": "The id of one, as transcribe.engines lists it. Needed when there are several", "x-tier": "owner", "x-apply": "live"}}},
            "operations": {
                "transcribe.engines": {"kind": "query", "permission": "transcribe.use", "description": "What can turn a sound into text here, and which would be used (null when one has to be chosen). An empty list means that nothing is set up",
                    "input": {"type": "object", "additionalProperties": false},
                    "output": {"type": "object", "required": ["engines", "chosen"], "properties": {"chosen": {"type": ["string", "null"]}, "engines": {"type": "array", "items": {"type": "object", "required": ["id", "title"], "additionalProperties": false, "properties": {"id": {"type": "string"}, "title": {"type": "object"}, "name": {"type": "string"}}}}}}},
                "transcribe.pick": {"kind": "query", "permission": "transcribe.use", "description": "Which one would be used (used by transcribe.text)",
                    "input": {"type": "object", "additionalProperties": false, "properties": {"engine": engine}},
                    "output": {"type": "object", "required": ["id", "op"], "properties": {"id": {"type": "string"}, "op": {"type": "string"}, "name": {"type": "string"}}},
                    "reasons": reasons(NS, &[])},
                "transcribe.text": {"kind": "outbound", "permission": "transcribe.use", "description": "Turn a sound into text: one of your files, or the sound itself in base64. At most 4 MB. Nothing is kept",
                    "input": {"type": "object", "additionalProperties": false, "properties": {"file": {"type": "string", "maxLength": 200}, "mime": {"type": "string", "maxLength": 200}, "data": {"type": "string", "maxLength": 8000000}, "engine": engine}},
                    "output": {"type": "object", "required": ["text"], "properties": {"text": {"type": "string"}}},
                    "effects": {"changes": "Nothing here", "external": "Sends the sound to whoever turns it into text", "cost": "What that costs for this sound", "recovery": "irreversible", "retry": "unsafe", "cancel": "finishes", "unknown_outcome": "transcribe.unreachable"},
                    "reasons": reasons(NS, &[("one_sound", "Give a file, or a sound and its type"), ("not_a_sound", "That is not a sound this can hear"), ("too_big", "A sound is at most 4 MB"), ("nothing", "There is nothing to hear"), ("no_files", "No files are kept here")])}
            }
        }))
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("transcribe.engines", |tx, _| {
            let list = engines(tx)?;
            let chosen = chosen(tx, &list, "").map(|e| e["id"].clone()).unwrap_or(Value::Null);
            let shown: Vec<Value> = list.into_iter().map(shown).collect();
            Ok(json!({"engines": shown, "chosen": chosen}))
        });
        b.op("transcribe.pick", |tx, i| {
            let list = engines(tx)?;
            chosen(tx, &list, text(&i, "engine"))
        });
        b.outbound("transcribe.text", |cx, i| {
            let file = i["file"].as_str();
            if file.is_some() == i["data"].is_string() || file.is_some() == i["mime"].is_string() {
                return Err(refuse(Category::Invalid, NS, "one_sound", "give a file, or a sound and its type"));
            }
            let engine = cx.call("transcribe.pick", json!({"engine": text(&i, "engine")}))?;
            let kept = file.map(|id| from_file(cx, id)).transpose()?;
            let (mime, data) = match &kept {
                Some(f) => (text(f, "type"), text(f, "data")),
                None => (text(&i, "mime"), text(&i, "data")),
            };
            let (mime, end) = sound(mime)?;
            let bytes = check(size(data).ok_or_else(not_a_sound)?)?;
            // the name a person gave a file is no business of the vendor's
            let mut ask = json!({"mime": mime, "data": data, "name": format!("sound.{end}")});
            if engine["name"].is_string() {
                ask["model"] = engine["name"].clone();
            }
            let got = work(cx, NS, &engine, ask, json!({"bytes": bytes}), (bytes as f64 / LEAST_A_SECOND).ceil(), file.map(|id| json!({"type": "files.file", "id": id})))?;
            Ok(json!({"text": got["text"]}))
        });
    }
}
