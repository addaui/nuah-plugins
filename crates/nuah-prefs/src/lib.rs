// SPDX-License-Identifier: Apache-2.0
//! Per-person preferences. A plugin that owns a preference declares it in its Manifest (`person_settings`), or, when
//! its code has to work out the choices, answers `prefs.item`; this plugin stores and checks the choices. It knows no
//! product: the items it answers itself are the common ones (language, calendar, avatar colour, confirm before deleting).

use nuah_kernel::*;
use serde_json::{json, Value};

fn manifest(v: Value) -> Manifest {
    serde_json::from_value(v).expect("a valid manifest")
}

// ADR 0021: the plugin knows no preference itself. Every plugin that owns one declares it, or provides `prefs.item`
// (optionally, so it still runs when this plugin is off); this plugin stores and checks the choices.

pub const PREFS: &str = "prefs.prefs";

pub fn lbl(en: &str, ar: &str) -> Value {
    json!({"en": en, "ar": ar})
}

pub fn choices(list: &[(&str, &str, &str)]) -> Value {
    Value::Array(list.iter().map(|(v, en, ar)| json!({"value": v, "label": lbl(en, ar)})).collect())
}

/// What a plugin answers when `prefs.item` is called.
pub fn pref_answer(items: Vec<Value>) -> Value {
    json!({ "items": items })
}

/// One preference of the list.
struct Item {
    shown: Value,
    /// The declaration in the owner's Manifest; `None` for an answer of `prefs.item`.
    declared: Option<Value>,
}

impl Item {
    fn key(&self) -> &str {
        self.shown["key"].as_str().unwrap_or("")
    }

    fn locked(&self) -> bool {
        self.shown["locked"] == true
    }

    fn check(&self, v: &Value) -> Result<()> {
        let (item, key) = (&self.shown, self.key());
        let bad = |why: &str| Err(Error::invalid(key, why));
        let kind = item["type"].as_str().unwrap_or("string");
        if let Some(declaration) = &self.declared {
            if let Err(e) = schema::validate(declaration, v) {
                return bad(e.params["problem"].as_str().unwrap_or("is not allowed"));
            }
            match kind {
                "color" => {}
                "string" if v == "" && item["default"] != "" => return bad("must not be empty"),
                _ => return Ok(()),
            }
        }
        match kind {
            "boolean" if !v.is_boolean() => bad("must be true or false"),
            "integer" => match v.as_i64() {
                Some(n) if n >= item["min"].as_i64().unwrap_or(i64::MIN) && n <= item["max"].as_i64().unwrap_or(i64::MAX) => Ok(()),
                _ => bad("must be a whole number in range"),
            },
            "choice" if !item["choices"].as_array().is_some_and(|c| c.iter().any(|x| &x["value"] == v)) => bad("is not one of the choices"),
            "color" => match v.as_str() {
                Some("") => Ok(()),
                Some(s) if s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit()) => Ok(()),
                _ => bad("must be empty or a colour like #1a2b3c"),
            },
            "string" if self.declared.is_none() && v.as_str().map_or(true, |s| s.is_empty() || s.len() > 60) => bad("must be 1 to 60 characters"),
            _ => Ok(()),
        }
    }
}

/// A declared setting (`{key, plugin, schema}`) as an item of the list.
fn declared_item(setting: &Value) -> Item {
    let s = &setting["schema"];
    let kind = match s["type"].as_str().unwrap_or("") {
        "string" if s.get("enum").is_some() => "choice",
        "string" if s["x-kind"] == "color" => "color",
        other => other,
    };
    let mut shown = json!({"key": setting["key"], "plugin": setting["plugin"], "type": kind, "default": s["default"], "label": s["x-label"],
        "group": s["x-group"].as_str().unwrap_or("other"), "about": s["x-about"].as_str().unwrap_or("behaviour")});
    if let Some(values) = s["enum"].as_array() {
        shown["choices"] = values.iter().map(|v| json!({"value": v, "label": s["x-choices"][v.as_str().unwrap_or("")]})).collect();
    }
    if kind == "integer" {
        shown["min"] = s["minimum"].clone();
        shown["max"] = s["maximum"].clone();
    }
    if kind == "string" && s.get("maxLength").is_some() {
        shown["max_length"] = s["maxLength"].clone();
    }
    Item { shown, declared: Some(s.clone()) }
}

/// Every preference of the enabled plugins: what `prefs.item` answers (a provider that failed is skipped) and what
/// Manifests declare. On the same key the declaration wins.
fn listed(tx: &mut Tx) -> Result<Vec<Item>> {
    let declared = tx.person_settings();
    let answers = tx.extension_call("prefs.item", json!({}))?;
    let mut items = vec![];
    for a in answers.as_array().into_iter().flatten().filter(|a| a["ok"] == true) {
        for shown in a["output"]["items"].as_array().into_iter().flatten() {
            if !declared.iter().any(|d| d["key"] == shown["key"]) {
                items.push(Item { shown: shown.clone(), declared: None });
            }
        }
    }
    items.extend(declared.iter().map(declared_item));
    Ok(items)
}

/// Says on each item whether the Face `face` uses it, when that Face said what it uses.
fn mark_used(tx: &mut Tx, face: &str, items: &mut [Item]) {
    let Some(offers) = tx.face_offers(face) else { return };
    if offers.settings.is_none() {
        return;
    }
    for it in items {
        let used = match &it.declared {
            Some(declaration) => offers.uses(it.key(), &drawn_by(declaration)) == Some(true),
            None => true,
        };
        it.shown["used"] = used.into();
    }
}

/// Every listed key with the person's value, or the default when there is none, it no longer fits, or the item is locked.
fn values(items: &[Item], mine: &Value) -> Value {
    let pick = |it: &Item| mine.get(it.key()).filter(|v| !it.locked() && it.check(v).is_ok()).unwrap_or(&it.shown["default"]).clone();
    Value::Object(items.iter().map(|it| (it.key().to_string(), pick(it))).collect())
}

pub struct Prefs;
impl Plugin for Prefs {
    fn manifest(&self) -> Manifest {
        manifest(json!({
            "id": "@nuah/prefs", "version": "0.5.0", "name": "Preferences", "namespaces": ["prefs"],
            "description": "Per-person choices; each plugin declares its own (person_settings, or prefs.item) and this one stores and checks them",
            "requires": {"capabilities": ["emit"], "extension_points": ["prefs.item"]},
            "defines": {"extension_points": {"prefs.item": {"policy": "many",
                "description": "A plugin answers with the preferences it owns: {items: [{key, label, group, type, default, choices?, min?, max?, about?, locked?}]}",
                "input": {"type":"object"}}}},
            "provides": [{"extension_point": "prefs.item"}],
            "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/prefs.json")).expect("the schema file is JSON")},
            "events": {"prefs.changed": {}},
            "operations": {
                "prefs.schema": {"kind": "query", "description": "Every preference the enabled plugins declare, to build a settings window; with a Face name, each says whether that Face uses it",
                    "input": {"type":"object","properties":{"face":{"type":"string"}}},
                    "output": {"type":"object","required":["items"]}},
                "prefs.get": {"kind": "query", "description": "Your preferences: every declared key with your value or its default", "output": {"type":"object","required":["language"]}},
                "prefs.set": {"kind": "command", "description": "Change some of your preferences; each key must be declared and its value valid",
                    "input": {"type":"object","maxProperties":40},
                    "output": {"type":"object","required":["language"]},
                    "reasons": {"prefs.locked": "This preference is locked and cannot be changed"}}
            }
        }))
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("prefs.item", |_tx, _i| {
            Ok(pref_answer(vec![
                json!({"key": "language", "group": "appearance", "type": "choice", "default": "en", "label": lbl("Language", "اللغة"), "choices": choices(&[("en", "English", "English"), ("ar", "Arabic", "العربية")])}),
                json!({"key": "calendar", "group": "appearance", "type": "choice", "default": "gregorian", "label": lbl("Calendar", "التقويم"), "choices": choices(&[("gregorian", "Gregorian", "ميلادي"), ("hijri", "Hijri", "هجري"), ("both", "Both", "كلاهما")])}),
                json!({"key": "avatar_color", "group": "account", "type": "color", "default": "", "label": lbl("Avatar colour", "لون الصورة الرمزية")}),
                json!({"key": "confirm_before_delete", "group": "behaviour", "type": "boolean", "default": true, "label": lbl("Confirm before deleting", "تأكيد قبل الحذف")}),
            ]))
        });
        b.op("prefs.schema", |tx, i| {
            let mut items = listed(tx)?;
            if let Some(face) = i["face"].as_str() {
                mark_used(tx, face, &mut items);
            }
            Ok(json!({"items": items.into_iter().map(|it| it.shown).collect::<Vec<_>>()}))
        });
        b.op("prefs.get", |tx, _| {
            let items = listed(tx)?;
            let mine = tx.get(PREFS, &tx.who().subject)?.map(|d| d.body).unwrap_or(json!({}));
            Ok(values(&items, &mine))
        });
        b.op("prefs.set", |tx, i| {
            let items = listed(tx)?;
            let me = tx.who().subject.clone();
            let cur = tx.get(PREFS, &me)?;
            let mut body = cur.as_ref().map(|d| d.body.clone()).unwrap_or(json!({}));
            for (k, v) in i.as_object().cloned().unwrap_or_default() {
                let Some(it) = items.iter().find(|x| x.key() == k) else { return Err(Error::invalid(&k, "is not a preference")) };
                if it.locked() {
                    return Err(Error::reason(Category::Denied, "prefs.locked", &format!("{k} is locked")));
                }
                it.check(&v)?;
                body[&k] = v;
            }
            tx.put(PREFS, &me, body, cur.map(|d| Expect::Rev(d.rev)).unwrap_or(Expect::Absent))?;
            let mine = tx.get(PREFS, &me)?.map(|d| d.body).unwrap_or(json!({}));
            let out = values(&items, &mine);
            tx.emit("prefs.changed", Audience::subject(&me), out.clone())?;
            Ok(out)
        });
    }
}

