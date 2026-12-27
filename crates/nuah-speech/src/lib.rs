// SPDX-License-Identifier: Apache-2.0
//! Text read aloud ([`Speak`]) and sound turned into text ([`Transcribe`]), for any product. Neither knows a chat, or the other. Who does the
//! work is a plugin of its own, at the points `speak.voice` and `transcribe.engine`: two here ask any vendor that speaks the common format
//! ([`SpeakCompat`], [`TranscribeCompat`]) and two need no network ([`SpeakFake`], [`TranscribeFake`], for trying and for tests).
//!
//! Nothing that is said or heard is kept, and no plugin here has a collection.
mod compat;
mod fake;
mod speak;
mod transcribe;

pub use compat::{SpeakCompat, TranscribeCompat};
pub use fake::{SpeakFake, TranscribeFake};
pub use speak::{spoken, Speak, LETTERS};
pub use transcribe::{Transcribe, MAX_BYTES, SOUNDS};

use nuah_kernel::*;
use nuah_spending::{Most, Spend, Stopped, Used};
use serde_json::{json, Value};

pub(crate) fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

pub(crate) fn manifest(v: Value) -> Manifest {
    serde_json::from_value(v).expect("a valid manifest")
}

/// What one letter or one second costs, as a plugin may say in its answer at either point.
pub(crate) fn price() -> Value {
    json!({"type": "object", "required": ["amount", "currency"], "additionalProperties": false, "properties": {"amount": {"type": "number", "minimum": 0}, "currency": {"type": "string", "maxLength": 3}}})
}

/// What a plugin says about itself at either point, without code.
pub(crate) fn offer_data() -> Value {
    json!({"type": "object", "required": ["id", "title", "op"], "additionalProperties": false, "properties": {
        "id": {"type": "string", "minLength": 1, "maxLength": 60}, "op": {"type": "string"},
        "title": {"type": "object", "required": ["en"], "additionalProperties": false, "properties": {"en": {"type": "string", "maxLength": 100}, "ar": {"type": "string", "maxLength": 100}}}}})
}

/// The plugins that are set up at a point: `(plugin, its data, its answer)`, in the order of the point.
pub(crate) fn ready(tx: &mut Tx, point: &str) -> Result<Vec<(String, Value, Value)>> {
    let offers = tx.provided(point)?;
    let answers = tx.extension_call(point, json!({}))?;
    // both follow the same order, one for each offer
    let both = offers.into_iter().zip(answers.as_array().cloned().unwrap_or_default());
    Ok(both.filter(|(o, a)| o["plugin"] == a["provider"] && a["ok"] == true && a["output"]["ready"] == true).map(|(o, mut a)| (text(&o, "plugin").to_string(), o["data"].clone(), a["output"].take())).collect())
}

/// The one of `list` that does the work: the one asked for, or the only plugin's first. One that was asked for and is gone is not replaced: the
/// words would go to somebody nobody chose.
pub(crate) fn pick(ns: &str, list: &[Value], asked: &str) -> Result<Value> {
    let Some(first) = list.first() else {
        return Err(refuse(Category::Unsupported, ns, "not_set_up", "nothing is set up for this"));
    };
    if !asked.is_empty() {
        return list.iter().find(|v| v["id"] == asked).cloned().ok_or_else(|| refuse(Category::NotFound, ns, "gone", "what was chosen is not here any more; choose another").with_params(json!({"id": asked})));
    }
    if list.iter().any(|v| v["plugin"] != first["plugin"] || v["op"] != first["op"]) {
        return Err(refuse(Category::Conflict, ns, "choose", "there are several; choose one"));
    }
    Ok(first.clone())
}

/// The names somebody wrote with commas between, in their order.
pub(crate) fn named(s: &Value, k: &str) -> Vec<String> {
    text(s, k).split(',').map(str::trim).filter(|v| !v.is_empty()).map(String::from).collect()
}

/// One of the list as a person sees it.
pub(crate) fn shown(mut v: Value) -> Value {
    v.as_object_mut().map(|o| (o.remove("op"), o.remove("plugin"), o.remove("price")));
    v
}

pub(crate) fn refuse(category: Category, ns: &str, code: &str, message: &str) -> Error {
    Error::reason(category, &format!("{ns}.{code}"), message)
}

/// The reasons both plugins have, for their manifests.
pub(crate) fn reasons(ns: &str, more: &[(&str, &str)]) -> Value {
    let shared = [
        ("not_set_up", "Nothing is set up for this"),
        ("gone", "What was chosen is not here any more"),
        ("choose", "There are several; choose one"),
        ("over_budget", "The budget for this is used up"),
        ("budget_unknown", "Whether the budget allows this could not be checked"),
        ("key_elsewhere", "The key was not given for this address"),
        ("unreachable", "The service cannot be reached; it may have done the work"),
        ("refused", "The service refused"),
        ("bad_answer", "The service answered something unusable"),
    ];
    Value::Object(shared.iter().chain(more).map(|(k, v)| (format!("{ns}.{k}"), json!(v))).collect())
}

/// One paid piece of work at a vendor's plugin: the money is kept aside, then the work, then what became of it. `times` is how many letters or
/// seconds it can be at most. A vendor's plugin that knows no price leaves it to the one an administrator gave, or limits that stop say no.
pub(crate) fn work(cx: &Outbound, ns: &str, by: &Value, input: Value, units: Value, times: f64, item: Option<Value>) -> Result<Value> {
    let item = item.as_ref().map(|i| (text(i, "type"), text(i, "id")));
    let most = match (by["price"]["amount"].as_f64(), by["price"]["currency"].as_str()) {
        (Some(one), Some(currency)) => Most::UpTo { amount: one * times, currency },
        _ => Most::Unknown,
    };
    let kept = match nuah_spending::reserve(cx, Spend { source: ns, what: text(by, "id"), times: 1, item, most }) {
        Ok(kept) => kept,
        Err(Stopped::Refused { reason, .. }) => return Err(refuse(Category::Denied, ns, "over_budget", "the budget for this is used up").with_params(json!({"why": reason}))),
        Err(Stopped::Unknown) => return Err(nuah_spending::unknown(ns)),
    };
    // as this plugin, not as the person: the vendor's operation is for this plugin only, so nobody goes around the budget
    let done = cx.call_as_self(text(by, "op"), input);
    if done.as_ref().is_err_and(clearly_refused) {
        kept.nothing_spent(cx);
    } else {
        // called as this plugin, a vendor can only spend what the administrator set up for everyone
        kept.spent(cx, Used { units, cost: done.as_ref().ok().map(|d| d["cost"].clone()).filter(Value::is_object), ok: done.is_ok(), shared: true });
    }
    done.map_err(|e| told(ns, &e))
}

/// Nothing was done: it was never sent, or the vendor refused or pointed elsewhere. After a timeout, a failure of its own or an answer nobody
/// can read it may have been paid.
fn clearly_refused(e: &Error) -> bool {
    let is = |end: &str| e.reason.as_deref().is_some_and(|r| r.ends_with(end));
    is(".key_elsewhere") || is(".not_set_up") || is(".refused") && e.params["status"].as_u64().is_some_and(|s| (300..500).contains(&s) && s != 408)
}

/// A vendor's plugin failed: said in this plugin's own words, so nothing of an address, a key or a vendor's text gets through.
fn told(ns: &str, e: &Error) -> Error {
    let code = e.reason.as_deref().and_then(|r| r.rsplit('.').next()).unwrap_or("");
    // the two that only an administrator can mend keep their own words
    if matches!(code, "key_elsewhere" | "not_set_up") {
        return refuse(Category::Invalid, ns, code, &e.message);
    }
    let (code, message) = match code {
        "unreachable" => (code, "the service cannot be reached"),
        "refused" => (code, "the service refused"),
        _ => ("bad_answer", "the service answered something unusable"),
    };
    let said = refuse(Category::Internal, ns, code, message);
    match e.params["status"].as_u64() {
        Some(status) => said.with_params(json!({"status": status})),
        None => said,
    }
}
