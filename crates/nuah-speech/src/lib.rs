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
use serde_json::{json, Value};

pub(crate) fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

pub(crate) fn manifest(v: Value) -> Manifest {
    serde_json::from_value(v).expect("a valid manifest")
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

/// One of the list as a person sees it.
pub(crate) fn shown(mut v: Value) -> Value {
    v.as_object_mut().map(|o| (o.remove("op"), o.remove("plugin")));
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
        ("unreachable", "The service cannot be reached; it may have done the work"),
        ("refused", "The service refused"),
        ("bad_answer", "The service answered something unusable"),
    ];
    Value::Object(shared.iter().chain(more).map(|(k, v)| (format!("{ns}.{k}"), json!(v))).collect())
}

/// The plugins that may be there: who keeps count, and who sets limits.
pub(crate) fn money_imports() -> [(&'static str, Value); 2] {
    [
        ("usage", json!({"plugin": "@nuah/usage", "version": ">=0.1, <1", "operations": ["usage.record"], "optional": true})),
        // no upper end: a release outside the range would not be asked, without a word, and everything would be allowed
        ("budgets", json!({"plugin": "@nuah/budgets", "version": ">=0.1", "operations": ["budgets.check"], "optional": true})),
    ]
}

/// One paid piece of work at a vendor's plugin: the budget first, then the work, then the count.
pub(crate) fn work(cx: &Outbound, ns: &str, by: &Value, input: Value, units: Value, item: Option<Value>) -> Result<Value> {
    if cx.provider("budgets").is_some() {
        // a limit that cannot be read is not a limit that allows
        let said = cx.import("budgets", "budgets.check", json!({"source": ns})).map_err(|_| refuse(Category::Internal, ns, "budget_unknown", "whether the budget allows this could not be checked"))?;
        if said["allowed"] != true {
            return Err(refuse(Category::Denied, ns, "over_budget", "the budget for this is used up").with_params(json!({"why": said["reason"]})));
        }
    }
    // as this plugin, not as the person: the vendor's operation is for this plugin only, so nobody goes around the budget
    let done = cx.call_as_self(text(by, "op"), input).map_err(|e| told(ns, &e));
    if cx.provider("usage").is_some() {
        // called as this plugin, a vendor can only spend what the administrator set up for everyone
        let mut line = json!({"source": ns, "what": by["id"], "units": units, "ok": done.is_ok(), "shared": true});
        if let Some(item) = item {
            line["item"] = item;
        }
        if let Err(e) = cx.import("usage", "usage.record", line) {
            cx.log(telemetry::Level::Warn, &format!("{ns}.not_counted"), json!({"error": e.key}));
        }
    }
    done
}

/// A vendor's plugin failed: said in this plugin's own words, so nothing of an address, a key or a vendor's text gets through.
fn told(ns: &str, e: &Error) -> Error {
    let code = e.reason.as_deref().and_then(|r| r.rsplit('.').next()).unwrap_or("");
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
