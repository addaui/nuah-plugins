// SPDX-License-Identifier: Apache-2.0
//! A look copied from another product and pasted here: what it would change and what is left out. Nothing is written.
//! The text is `{format: "look/2", theme, scheme, overrides, settings}`; without `format` it is the older `{theme, scheme, overrides}`.

use super::*;
use std::collections::BTreeMap;

/// The most bytes a pasted text may have.
pub const MAX_BYTES: usize = 65536;

/// The parts of a pasted text.
struct Look {
    theme: Option<Value>,
    scheme: Option<Value>,
    overrides: Map<String, Value>,
    settings: Map<String, Value>,
}

fn read(text: &str) -> Result<Look> {
    let no = || Error::reason(Category::Invalid, "appearance.not_a_look", "this text is not a look");
    let Ok(Value::Object(mut look)) = serde_json::from_str::<Value>(text) else { return Err(no()) };
    if look.get("format").is_some_and(|f| f != "look/2") {
        return Err(no());
    }
    let Some(Value::Object(overrides)) = look.remove("overrides") else { return Err(no()) };
    let settings = match look.remove("settings") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(settings)) => settings,
        Some(_) => return Err(no()),
    };
    let mut part = |key: &str| look.remove(key).filter(|v| !v.is_null());
    Ok(Look { theme: part("theme"), scheme: part("scheme"), overrides, settings })
}

/// The name a person's theme is kept by: the id, without `@nuah/theme-`. Another publisher's theme keeps its whole id.
fn theme_name(id: &str) -> &str {
    id.strip_prefix("@nuah/theme-").unwrap_or(id)
}

/// Would `prefs.set` take this value for the declared setting?
fn fits(declaration: &Value, v: &Value) -> bool {
    if schema::validate(declaration, v).is_err() {
        return false;
    }
    match v.as_str() {
        Some(s) if declaration["x-kind"] == "color" => s.is_empty() || is_hex(s),
        Some("") => declaration["default"] == "",
        _ => true,
    }
}

/// Does the Face draw this choice? Only a Face that lists the choices it draws can say no.
fn draws(offers: Option<&FaceOffers>, key: &str, v: &Value) -> bool {
    match offers.and_then(|o| o.settings.as_ref()?.get(key)) {
        Some(Draws::Choices(drawn)) => drawn.iter().any(|d| v == d.as_str()),
        _ => true,
    }
}

pub(crate) fn preview(tx: &mut Tx, i: &Value) -> Result<Value> {
    let text = i["look"].as_str().unwrap_or("");
    // the input schema counts characters; the limit is in bytes
    if text.len() > MAX_BYTES {
        return Err(Error::invalid("look", &format!("must be at most {MAX_BYTES} bytes")));
    }
    let look = read(text)?;
    let (items, _) = supplied(&tx.extension_call("appearance.items", json!({})).unwrap_or(Value::Null));
    let offers = said(tx, i);
    let lock = Lock::read(tx);
    let me = tx.who().subject.clone();
    let present = tx.get(OVERRIDES, &me)?.map(|d| lock.shown(&d.body["overrides"], &items)).unwrap_or_default();

    let all = tokens();
    let used = |key: &str| offers.as_ref().is_none_or(|o| uses(o, key));
    // one reason for a key: a later one replaces an earlier one
    let mut left_out: BTreeMap<String, &str> = BTreeMap::new();
    let mut changes: Vec<(String, Value, Value)> = vec![];
    let mut draft = present.clone();

    // what the pasted look lacks goes back to the theme; the person's picture stays, as none can come with a look
    for (k, from) in &present {
        if k != "backdrop_media" && used(k) && look.overrides.get(k).is_none_or(Value::is_null) {
            draft.remove(k);
            changes.push((k.clone(), from.clone(), Value::Null));
        }
    }
    for (k, v) in look.overrides.iter().filter(|(_, v)| !v.is_null()) {
        let why = if k == "backdrop_media" {
            "picture"
        } else if !declared(&all, &items, k) {
            "unknown"
        } else if !used(k) {
            "not_used"
        } else if lock.holds(k, &items) {
            "locked"
        } else {
            match validate_overrides_with(&json!({ k: v }), &items).ok().and_then(|mut one| one.remove(k)) {
                None => "bad_value",
                Some(v) if k == "texture" && v == "media" => "picture",
                Some(v) if is_choice(&all, &items, k) && !draws(offers.as_ref(), k, &v) => "not_used",
                Some(v) => {
                    if !same(&v, k, present.get(k), &items) {
                        changes.push((k.clone(), present.get(k).cloned().unwrap_or(Value::Null), v.clone()));
                        draft.insert(k.clone(), v);
                    }
                    continue;
                }
            }
        };
        left_out.insert(k.clone(), why);
    }

    let mut out = Map::new();
    let mut settings = Map::new();
    let declarations = tx.person_settings();
    for (k, v) in look.settings {
        let why = match declarations.iter().find(|s| s["key"] == k.as_str()).map(|s| &s["schema"]).filter(|s| s["x-about"] == "looks") {
            None => "unknown",
            Some(s) if offers.as_ref().is_some_and(|o| o.uses(&k, &drawn_by(s)) == Some(false)) => "not_used",
            Some(s) if !fits(s, &v) => "bad_value",
            Some(s) if s.get("enum").is_some() && drawn_by(s) == DrawnBy::Product && !draws(offers.as_ref(), &k, &v) => "not_used",
            Some(_) => {
                settings.insert(k, v);
                continue;
            }
        };
        left_out.insert(k, why);
    }

    if let Some(theme) = &look.theme {
        let installed = |name: &str| tx.theme_ids().iter().any(|id| theme_name(id) == name);
        match theme.as_str().map(theme_name) {
            _ if lock.names("theme") => {
                left_out.insert("theme".into(), "locked");
            }
            Some(name) if installed(name) => {
                out.insert("theme".into(), name.into());
            }
            Some(_) => {
                left_out.insert("theme".into(), "no_such_theme");
            }
            None => {
                left_out.insert("theme".into(), "bad_value");
            }
        }
    }
    if let Some(scheme) = look.scheme {
        if SCHEMES.iter().any(|s| scheme == s.0) {
            out.insert("scheme".into(), scheme);
        } else {
            left_out.insert("scheme".into(), "bad_value");
        }
    }

    changes.sort_by(|a, b| a.0.cmp(&b.0));
    out.insert("overrides".into(), draft.into());
    out.insert("settings".into(), settings.into());
    out.insert("changes".into(), changes.into_iter().map(|(key, from, to)| json!({"key": key, "from": from, "to": to})).collect());
    out.insert("left_out".into(), left_out.into_iter().map(|(key, why)| json!({"key": key, "why": why})).collect());
    Ok(Value::Object(out))
}
