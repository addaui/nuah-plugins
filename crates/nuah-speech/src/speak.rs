// SPDX-License-Identifier: Apache-2.0
use crate::*;

/// How much is read at once, in letters: what the common speech format takes.
pub const LETTERS: usize = 4096;
const POINT: &str = "speak.voice";

/// The words, trimmed, and cut to what is read at once: at a space, not in the middle of a word.
pub fn spoken(text: &str) -> String {
    let t = text.trim();
    if t.chars().count() <= LETTERS {
        return t.into();
    }
    let cut: String = t.chars().take(LETTERS).collect();
    match cut.rfind(char::is_whitespace) {
        Some(i) if i > cut.len() / 2 => cut[..i].trim_end().into(),
        _ => cut,
    }
}

/// Every voice that is set up, each with the operation that reads.
fn voices(tx: &mut Tx) -> Result<Vec<Value>> {
    let mut out = vec![];
    for (plugin, data, said) in ready(tx, POINT)? {
        let id = format!("{plugin}:{}", text(&data, "id"));
        let mut one = json!({"id": id, "title": data["title"], "op": data["op"], "plugin": plugin});
        if said["price"].is_object() {
            one["price"] = said["price"].clone();
        }
        match said["voices"].as_array() {
            None => out.push(one),
            Some(names) => out.extend(names.iter().filter_map(|n| n.as_str()).map(|n| {
                let mut v = one.clone();
                v["id"] = json!(format!("{id}:{n}"));
                v["name"] = json!(n);
                v
            })),
        }
    }
    Ok(out)
}

/// The voice for this person: the one asked for now, else their own, else the administrator's.
fn chosen(tx: &mut Tx, list: &[Value], asked: &str) -> Result<Value> {
    let mut asked = asked.to_string();
    if asked.is_empty() && tx.provider("prefs").is_some() {
        asked = text(&tx.import("prefs", "prefs.get", json!({}))?, "speak.voice").into();
    }
    if asked.is_empty() {
        asked = text(&tx.settings(), "voice").into();
    }
    pick("speak", list, &asked)
}

pub struct Speak;

impl Plugin for Speak {
    fn manifest(&self) -> Manifest {
        let voice = json!({"type": "string", "maxLength": 300});
        let mut imports = nuah_spending::imports();
        imports["prefs"] = json!({"plugin": "@nuah/prefs", "version": ">=0.5, <1", "operations": ["prefs.get"], "optional": true});
        manifest(json!({
            "id": "@nuah/speak", "version": "0.2.0", "name": "Reading aloud", "namespaces": ["speak"],
            "description": "Reads any text aloud, with a voice of whichever plugin has one",
            "requires": {"capabilities": ["call:speak.voice"], "extension_points": ["speak.voice@^1"]},
            "imports": imports,
            "defines": {"extension_points": {"speak.voice": {"policy": "many", "version": "1.1.0", "input": {"type": "object"},
                "description": "Voices that read a text aloud. `op` is the plugin's own outbound operation, stands under `operations` of the entry too, and is for this plugin only (its permission is by default `plugin:@nuah/speak`): it takes {text, voice?}, at most 4096 letters, answers {mime, data (base64)}, and fails with a reason that ends in `.unreachable`, `.refused` or `.bad_answer`. The answer at the point says whether it is set up, and names its voices when it has several; `voice` is one of those. It may name the `price` of one letter, which is then what a reading counts as; an answer with a `cost` ({amount, currency}), as the vendor charged it, goes before that",
                "data": offer_data(),
                "output": {"type": "object", "required": ["ready"], "properties": {"ready": {"type": "boolean"}, "voices": {"type": "array", "maxItems": 100, "items": {"type": "string"}}, "price": price()}}}}},
            "permissions": {"speak.use": {"description": "Have text read aloud", "default": ["admin", "member"]}},
            "settings_schema": {"type": "object", "additionalProperties": false, "properties": {
                "voice": {"type": "string", "maxLength": 300, "title": "Voice for whoever chose none", "description": "The id of a voice, as speak.voices lists it. Needed when several plugins have voices", "x-tier": "owner", "x-apply": "live"}}},
            "person_settings": {"type": "object", "properties": {"speak.voice": {"type": "string", "maxLength": 300, "default": "", "x-group": "behaviour",
                "x-label": {"en": "Voice that reads to you", "ar": "الصوت الذي يقرأ لك"}}}},
            "operations": {
                "speak.voices": {"kind": "query", "permission": "speak.use", "description": "The voices that are set up, and the one you would hear (null when you have to choose, or yours is gone). An empty list means that this server reads nothing: a screen may use the voices of its own device",
                    "input": {"type": "object", "additionalProperties": false},
                    "output": {"type": "object", "required": ["voices", "chosen"], "properties": {"chosen": {"type": ["string", "null"]}, "voices": {"type": "array", "items": {"type": "object", "required": ["id", "title"], "additionalProperties": false, "properties": {"id": {"type": "string"}, "title": {"type": "object"}, "name": {"type": "string"}}}}}}},
                "speak.pick": {"kind": "query", "permission": "speak.use", "description": "Which voice would read for you (used by speak.read)",
                    "input": {"type": "object", "additionalProperties": false, "properties": {"voice": voice}},
                    "output": {"type": "object", "required": ["id", "op"], "properties": {"id": {"type": "string"}, "op": {"type": "string"}, "name": {"type": "string"}}},
                    "reasons": reasons("speak", &[])},
                "speak.read": {"kind": "outbound", "permission": "speak.use", "description": "Read a text aloud. Answers the sound in base64; `cut` when the text was too long and only its beginning was read. Nothing is kept",
                    "input": {"type": "object", "required": ["text"], "additionalProperties": false, "properties": {"text": {"type": "string", "maxLength": 1000000}, "voice": voice}},
                    "output": {"type": "object", "required": ["mime", "data", "cut"], "properties": {"mime": {"type": "string"}, "data": {"type": "string"}, "cut": {"type": "boolean"}}},
                    "effects": {"changes": "Nothing here", "external": "Sends the text to whoever keeps the voice", "cost": "What the voice costs for these letters", "recovery": "irreversible", "retry": "unsafe", "cancel": "finishes", "unknown_outcome": "speak.unreachable"},
                    "reasons": reasons("speak", &[("nothing", "There is nothing to read")])}
            }
        }))
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("speak.voices", |tx, _| {
            let list = voices(tx)?;
            let chosen = match chosen(tx, &list, "") {
                Ok(v) => v["id"].clone(),
                Err(e) if e.reason.as_deref().is_some_and(|r| r.starts_with("speak.")) => Value::Null,
                Err(e) => return Err(e),
            };
            let shown: Vec<Value> = list.into_iter().map(shown).collect();
            Ok(json!({"voices": shown, "chosen": chosen}))
        });
        b.op("speak.pick", |tx, i| {
            let list = voices(tx)?;
            chosen(tx, &list, text(&i, "voice"))
        });
        b.outbound("speak.read", |cx, i| {
            let all = text(&i, "text").trim();
            let words = spoken(all);
            if words.is_empty() {
                return Err(refuse(Category::Invalid, "speak", "nothing", "there is nothing to read"));
            }
            let voice = cx.call("speak.pick", json!({"voice": text(&i, "voice")}))?;
            let mut ask = json!({"text": words});
            if voice["name"].is_string() {
                ask["voice"] = voice["name"].clone();
            }
            let got = work(cx, "speak", &voice, ask, json!({"letters": words.chars().count()}), words.chars().count() as f64, None)?;
            Ok(json!({"mime": got["mime"], "data": got["data"], "cut": words.len() < all.len()}))
        });
    }
}
