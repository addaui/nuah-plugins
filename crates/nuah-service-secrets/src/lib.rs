// SPDX-License-Identifier: Apache-2.0
//! `@nuah/service-secrets`: a person's keys of other services. Each is for one address, is sealed, and is never shown again.
//!
//! It has one job, to keep them. For a run it lends some to the gate, straight and through no operation, and hands on a ticket and the
//! words that stand in for the values. Only a person who is signed in here writes, changes or removes one: a call that came in with an
//! access key cannot.
use nuah_egress::{Lend, LendOne};
use nuah_kernel::*;
use serde_json::{json, Value};

const KEPT: &str = "service_secrets.kept";
const MOST: usize = 100;
const PLUGIN: &str = "@nuah/service-secrets";

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn refusal(category: Category, why: &str, says: &str) -> Error {
    Error::reason(category, &format!("service_secrets.{why}"), says)
}
fn none(name: &str) -> Error {
    refusal(Category::NotFound, "none", &format!("There is no secret “{name}”")).with_params(json!({"name": name}))
}
fn by_hand(tx: &Tx) -> Result<()> {
    if tx.who().via.is_some() {
        return Err(refusal(Category::Denied, "by_hand", "A secret is written, changed and removed only by its owner on the page, not with an access key"));
    }
    Ok(())
}
/// How code finds it.
fn env(name: &str) -> String {
    format!("{}_KEY", name.to_ascii_uppercase().replace('-', "_"))
}
fn show(name: &str, body: &Value) -> Value {
    json!({"name": name, "address": body["address"], "only_read": body["only_read"], "env": env(name)})
}
fn one(tx: &Tx, name: &str) -> Result<Doc> {
    tx.get(KEPT, name)?.filter(|d| !d.deleted).ok_or_else(|| none(name))
}
/// A value a request can carry, and long enough to be found again in an answer.
fn value(i: &Value) -> Result<&str> {
    let v = text(i, "value").trim();
    if !(nuah_egress::SHORTEST..=nuah_egress::LONGEST).contains(&v.len()) || !v.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(refusal(Category::Invalid, "value", "A secret has 8 to 4096 letters, digits and signs, without spaces"));
    }
    Ok(v)
}

fn add(tx: &mut Tx, i: Value) -> Result<Value> {
    by_hand(tx)?;
    let (name, address) = (text(&i, "name"), text(&i, "address").trim().to_ascii_lowercase());
    let fits = name.starts_with(|c: char| c.is_ascii_lowercase()) && !name.ends_with('-') && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if !fits {
        return Err(refusal(Category::Invalid, "name", "A name has small letters, digits and -, like weather"));
    }
    if !nuah_egress::is_address(&address) {
        return Err(refusal(Category::Invalid, "address", "The address is one name like api.example.com, without https:// and without *"));
    }
    let v = value(&i)?;
    if tx.get(KEPT, name)?.is_some_and(|d| !d.deleted) {
        return Err(refusal(Category::Conflict, "exists", &format!("There is a secret “{name}” already")));
    }
    if tx.count(KEPT, &[])? as usize >= MOST {
        return Err(refusal(Category::Conflict, "full", &format!("At most {MOST} secrets. Remove one that is not needed")));
    }
    let body = json!({"address": address, "only_read": i["only_read"], "made": tx.now()});
    tx.put(KEPT, name, body.clone(), Expect::Any)?;
    tx.set_secret(name, v)?;
    Ok(show(name, &body))
}
fn change(tx: &mut Tx, i: Value) -> Result<Value> {
    by_hand(tx)?;
    let name = text(&i, "name");
    let mut body = one(tx, name)?.body;
    if i.get("value").is_some() {
        tx.set_secret(name, value(&i)?)?;
    }
    if i["only_read"].is_boolean() {
        body["only_read"] = i["only_read"].clone();
    }
    tx.put(KEPT, name, body.clone(), Expect::Any)?;
    Ok(show(name, &body))
}

/// The secrets of the person who calls, each only for the address the caller knows it by.
fn lend(cx: &Outbound, i: Value) -> Result<Value> {
    let asked = i["secrets"].as_array().cloned().unwrap_or_default();
    let names: Vec<&Value> = asked.iter().map(|s| &s["name"]).collect();
    let kept = cx.call("service_secrets.known", json!({"names": names}))?["secrets"].as_array().cloned().unwrap_or_default();
    let (mut secrets, mut out) = (vec![], vec![]);
    for (a, k) in asked.iter().zip(&kept) {
        let name = text(a, "name");
        if a["address"] != k["address"] {
            let says = format!("The secret “{name}” is for {} now, not for {} any more", text(k, "address"), text(a, "address"));
            return Err(refusal(Category::Conflict, "moved", &says).with_params(json!({"name": name})));
        }
        let value = cx.secret(name)?.ok_or_else(|| none(name))?;
        secrets.push(LendOne { name: name.into(), value, address: text(k, "address").into(), only_read: k["only_read"] != false });
    }
    let settings = cx.settings();
    let until = i["until"].as_u64().unwrap_or(0);
    let lent = nuah_egress::lend(settings["socket"].as_str(), &Lend { secrets, until }).ok_or_else(|| refusal(Category::Unsupported, "no_gate", "The gate does not answer, so no secret can be used"))?;
    let lent = lent.map_err(|p| refusal(Category::Unsupported, "failed", &p.says))?;
    for s in &lent.stand_ins {
        out.push(json!([env(&s.name), s.stand_in]));
    }
    cx.call("service_secrets.used", json!({"names": names}))?;
    Ok(json!({"ticket": lent.ticket, "env": out}))
}

pub struct ServiceSecrets;
impl Plugin for ServiceSecrets {
    fn manifest(&self) -> Manifest {
        let obj = |p: Value, r: &[&str]| json!({"type": "object", "additionalProperties": false, "properties": p, "required": r});
        let (text, yes) = (json!({"type": "string"}), json!({"type": "boolean"}));
        let int = json!({"type": "integer", "minimum": 0, "maximum": 9_007_199_254_740_991u64});
        let name = json!({"type": "string", "minLength": 1, "maxLength": 40, "description": "Small letters, digits and -"});
        let value = json!({"type": "string", "minLength": 1, "maxLength": 5000, "x-secret": true, "description": "Sealed at once. Nobody can read it back"});
        let address = json!({"type": "string", "minLength": 1, "maxLength": 260, "description": "The one address it is for, like api.example.com"});
        let only_read = json!({"type": "boolean", "description": "Only requests that read (GET and HEAD) are let through"});
        let names = json!({"type": "array", "maxItems": 20, "items": name});
        let shape = json!({"name": name, "address": text, "only_read": yes, "env": {"type": "string", "description": "Where code finds the word that stands in for it"}});
        let shown = obj(shape.clone(), &["name", "address", "only_read", "env"]);
        let mut listed = shape;
        (listed["ends"], listed["made"], listed["used"]) = (json!({"type": "string", "description": "Its last four characters"}), int.clone(), int.clone());
        let listed = obj(listed, &["name", "address", "only_read", "env", "ends", "made"]);
        let all = [
            ("none", "There is no such secret"),
            ("by_hand", "Only its owner on the page does this, not a call with an access key"),
            ("name", "The name is not possible"),
            ("address", "The address is not one name like api.example.com"),
            ("value", "The value is too short, too long, or holds a space"),
            ("exists", "There is one of this name already"),
            ("full", "There are too many"),
            ("moved", "The secret is for another address now"),
            ("no_gate", "The gate does not answer"),
            ("failed", "The gate did not take it"),
        ];
        let reasons = |of: &[&str]| -> Value { all.iter().filter(|w| of.contains(&w.0)).map(|w| (format!("service_secrets.{}", w.0), json!(w.1))).collect::<serde_json::Map<_, _>>().into() };
        let writes = |about: &str| json!({"changes": about, "recovery": "irreversible", "retry": "safe"});
        serde_json::from_value(json!({
            "manifest": 2, "id": PLUGIN, "publisher": "nuah", "version": "0.1.0", "name": "Secrets of services", "namespaces": ["service_secrets"],
            "description": "Keeps a person's keys of other services, sealed, each for one address. Code that uses one never sees it: the gate puts it in on the way out",
            "requires": {"capabilities": ["secrets"]},
            "settings_schema": obj(json!({"socket": {"type": "string", "default": nuah_egress::SOCKET, "title": "Socket of the gate", "x-tier": "operator", "x-apply": "live"}}), &[]),
            "permissions": {"service_secrets.use": {"description": "Keep secrets of your own, and use them in your own runs", "default": ["admin", "member"]}},
            "data": {"schema": {"version": 1, "collections": {KEPT: {"type": "object", "x-refs": "complete", "per_subject": true, "description": "What is known of a secret, without its value", "required": ["address", "only_read", "made"],
                "properties": {"address": {"type": "string"}, "only_read": {"type": "boolean"}, "made": {"type": "integer"}, "used": {"type": "integer", "description": "When a run got it last"}}}}}},
            "operations": {
                "service_secrets.list": {"kind": "query", "permission": "service_secrets.use", "description": "Your secrets: name, address and the last four characters, never the value", "input": obj(json!({}), &[]),
                    "output": obj(json!({"secrets": {"type": "array", "items": listed}}), &["secrets"])},
                "service_secrets.add": {"kind": "command", "permission": "service_secrets.use", "description": "Keep a key of another service. Only its owner on the page can",
                    "input": obj(json!({"name": name, "value": value, "address": address, "only_read": only_read}), &["name", "value", "address", "only_read"]), "output": shown,
                    "effects": writes("Keeps a new secret"), "reasons": reasons(&["by_hand", "name", "address", "value", "exists", "full"])},
                "service_secrets.change": {"kind": "command", "permission": "service_secrets.use", "description": "Give it a new value, or let it only read or not. Another address is another secret",
                    "input": obj(json!({"name": name, "value": value, "only_read": only_read}), &["name"]), "output": shown,
                    "effects": writes("The value or what it may do"), "reasons": reasons(&["none", "by_hand", "value"])},
                "service_secrets.remove": {"kind": "command", "permission": "service_secrets.use", "description": "Forget a secret. What uses it stops working", "input": obj(json!({"name": name}), &["name"]), "output": obj(json!({}), &[]),
                    "effects": writes("Deletes the secret"), "reasons": reasons(&["none", "by_hand"])},
                "service_secrets.known": {"kind": "query", "permission": "service_secrets.use", "description": "The address of each of these secrets, and where code finds its stand-in, in the same order", "input": obj(json!({"names": names}), &["names"]),
                    "output": obj(json!({"secrets": {"type": "array", "items": shown}}), &["secrets"]), "reasons": reasons(&["none"])},
                "service_secrets.used": {"kind": "command", "permission": "service_secrets.use", "description": "Write down that a run got these (used by service_secrets.lend)", "input": obj(json!({"names": names}), &["names"]), "output": obj(json!({}), &[]),
                    "effects": writes("When they were used last")},
                "service_secrets.lend": {"kind": "outbound", "permission": "service_secrets.use", "description": "Lend secrets to the gate for one room. The ticket is worth something only to who may open a way out, once and until its time; `env` holds the words that stand in for the values",
                    "input": obj(json!({"secrets": {"type": "array", "minItems": 1, "maxItems": 20, "items": obj(json!({"name": name, "address": text}), &["name", "address"])}, "until": int}), &["secrets", "until"]),
                    "output": obj(json!({"ticket": text, "env": {"type": "array", "items": {"type": "array", "items": text}}}), &["ticket", "env"]),
                    "effects": {"changes": "When they were used last", "external": "Gives the values to the gate, which keeps them in memory until the time or the end of the room", "recovery": "irreversible", "retry": "unsafe", "cancel": "finishes"},
                    "reasons": reasons(&["none", "moved", "no_gate", "failed"])}
            }
        }))
        .expect("a valid manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("service_secrets.list", |tx, _| {
            let mut out = vec![];
            for d in tx.query(KEPT, &Query::new().limit(MOST))?.items {
                let mut s = show(&d.id, &d.body);
                (s["ends"], s["made"]) = (json!(tx.secret_hint(&d.id)?.unwrap_or_default()), d.body["made"].clone());
                if let Some(u) = d.body.get("used") {
                    s["used"] = u.clone();
                }
                out.push(s);
            }
            out.sort_by_key(|s| text(s, "name").to_string());
            Ok(json!({"secrets": out}))
        });
        b.op("service_secrets.add", add);
        b.op("service_secrets.change", change);
        b.op("service_secrets.remove", |tx, i| {
            by_hand(tx)?;
            let name = text(&i, "name");
            one(tx, name)?;
            tx.delete_secret(name)?;
            tx.delete(KEPT, name)?;
            Ok(json!({}))
        });
        b.op("service_secrets.known", |tx, i| {
            let names = i["names"].as_array().into_iter().flatten().filter_map(Value::as_str);
            let all = names.map(|n| one(tx, n).map(|d| show(n, &d.body))).collect::<Result<Vec<_>>>()?;
            Ok(json!({"secrets": all}))
        });
        b.op("service_secrets.used", |tx, i| {
            for n in i["names"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                let mut body = one(tx, n)?.body;
                body["used"] = json!(tx.now());
                tx.put(KEPT, n, body, Expect::Any)?;
            }
            Ok(json!({}))
        });
        b.outbound("service_secrets.lend", |cx, i| lend(cx, i));
    }
}
