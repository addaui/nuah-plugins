// SPDX-License-Identifier: Apache-2.0
//! AI accounts: the services that answer with a model, the keys to them, and one way to ask. A product asks with `aiaccounts.ask` and
//! never meets a key. A person's own account is theirs alone: nobody else, an administrator included, sees it, uses it or learns that it
//! is there. A shared one is looked after by whoever holds `aiaccounts.manage`; everyone else sees its name and its switched-on models.
//!
//! Both kinds of key are sealed by the `secrets` Port. A person's is kept in their name; a shared one in the name of this plugin, so only
//! work this plugin does as itself (`aiaccounts.shared.run`) can open it. No Operation gives a key back.
//!
//! A vendor is a plugin that describes itself at the point `aiaccounts.vendor` and names one of the formats in [`wires`].

#![recursion_limit = "256"]

use nuah_kernel::*;
use serde_json::{json, Value};

pub mod wires;
use wires::{Line, Wire};

const ID: &str = "@nuah/ai-accounts";
const POINT: &str = "aiaccounts.vendor";
const MINE: &str = "aiaccounts.mine";
const SHARED: &str = "aiaccounts.shared";
const MANAGE: &str = "aiaccounts.manage";
const MOST_ACCOUNTS: u64 = 20;

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").trim()
}

fn given<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    Some(text(v, k)).filter(|t| !t.is_empty())
}

fn gone() -> Error {
    Error::reason(Category::NotFound, "aiaccounts.not_found", "There is no such account")
}

fn not_offered() -> Error {
    Error::reason(Category::NotFound, "aiaccounts.not_offered", "This model is not one you can use")
}

fn no_vendor() -> Error {
    Error::reason(Category::Invalid, "aiaccounts.unknown_vendor", "That vendor is not installed here")
}

/// Every vendor that is installed, each with the plugin that described it.
fn vendors(tx: &mut Tx) -> Result<Vec<Value>> {
    let mut out: Vec<Value> = tx.provided(POINT)?.into_iter().map(|p| {
        let mut v = p["data"].clone();
        v["by"] = p["plugin"].clone();
        v
    }).collect();
    out.sort_by_key(|v| (text(v, "id").to_string(), text(v, "by").to_string()));
    Ok(out)
}

/// The vendor for a new account. The order of installation never picks between two of one name.
fn vendor(tx: &mut Tx, id: &str) -> Result<Value> {
    let mut all = vendors(tx)?;
    all.retain(|v| text(v, "id") == id);
    match all.len() {
        0 => Err(no_vendor()),
        1 => Ok(all.remove(0)),
        _ => Err(Error::reason(Category::Conflict, "aiaccounts.two_vendors", "Two plugins describe a vendor of this name. An administrator has to switch one off")),
    }
}

/// The vendor an account was made with.
fn vendor_of(tx: &mut Tx, body: &Value) -> Result<Option<Value>> {
    Ok(vendors(tx)?.into_iter().find(|v| v["id"] == body["vendor"] && v["by"] == body["by"]))
}

fn asks_for<'a>(vendor: &'a Value, field: &str) -> Option<&'a Value> {
    vendor["fields"].as_array().into_iter().flatten().find(|f| f["key"] == field)
}

/// A key goes to this address, so it is a secure one with nothing hidden in it; plain http only to this very machine, and only when `local`.
fn address_ok(address: &str, local: bool) -> bool {
    if address.len() > 300 || address.contains(|c: char| c.is_whitespace() || c.is_control() || "@?#\\".contains(c)) {
        return false;
    }
    let host = |rest: &str| rest.split('/').next().unwrap_or("").to_string();
    if let Some(rest) = address.strip_prefix("https://") {
        return !host(rest).is_empty();
    }
    let Some(host) = address.strip_prefix("http://").map(host).filter(|_| local) else { return false };
    let name = match host.rsplit_once(':') {
        Some((name, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => host.as_str(),
    };
    ["localhost", "127.0.0.1", "[::1]"].contains(&name)
}

/// The account behind an id, if this person may know of it: whether it is shared, and what is kept.
fn find(tx: &Tx, id: &str) -> Result<(bool, Doc)> {
    match tx.get(MINE, id)? {
        Some(d) => Ok((false, d)),
        None => Ok((true, tx.get(SHARED, id)?.ok_or_else(gone)?)),
    }
}

/// The same, for who wants to change it.
fn looked_after(tx: &Tx, id: &str) -> Result<(bool, Doc)> {
    let (shared, d) = find(tx, id)?;
    if shared && !tx.holds(MANAGE)? {
        // one that is switched off is not shown to others, so it is not there for them
        return Err(if d.body["on"] == true { Error::denied(MANAGE) } else { gone() });
    }
    Ok((shared, d))
}

/// What an account will be: its vendor and the address its key goes to. Refuses what must never be kept or sent. `i` holds `vendor` (for a
/// new one), `address` when it was given, and whether a key was.
fn settle(tx: &mut Tx, shared: bool, old: Option<&Value>, i: &Value, has_key: bool) -> Result<(Value, String)> {
    let v = match old {
        Some(b) => vendor_of(tx, b)?.ok_or_else(no_vendor)?,
        None => vendor(tx, text(i, "vendor"))?,
    };
    let bad = || Error::reason(Category::Invalid, "aiaccounts.bad_address", "The address must start with https:// and hold no name, question mark or space");
    let before = old.map(|b| text(b, "address"));
    let address = match (given(i, "address"), before) {
        // the vendor's own address is not the person's to change
        (Some(a), _) if asks_for(&v, "address").is_some() || a == text(&v, "address") || Some(a) == before => a.to_string(),
        (Some(_), _) => return Err(bad()),
        (None, Some(b)) => b.to_string(),
        (None, None) => text(&v, "address").to_string(),
    };
    if !address_ok(&address, shared || tx.holds(MANAGE)?) {
        return Err(bad());
    }
    let needed = asks_for(&v, "key").is_some_and(|f| f["required"] == true);
    if old.is_none() && needed && !has_key {
        return Err(Error::invalid("key", "is needed"));
    }
    if old.is_some_and(|b| b["secret"].is_string()) && before != Some(&address) && !has_key {
        return Err(Error::reason(Category::Invalid, "aiaccounts.key_needed", "A key is only sent to the address it was given for. Give it again for the new one"));
    }
    Ok((v, address))
}

/// Write an account down, its key sealed in the name of whoever this work is done as.
fn keep(tx: &mut Tx, shared: bool, i: &Value) -> Result<Value> {
    let coll = if shared { SHARED } else { MINE };
    let old = given(i, "id").map(|id| tx.get(coll, id)?.ok_or_else(gone)).transpose()?;
    let key = given(i, "key");
    let id = match &old {
        Some(d) => d.id.clone(),
        None if tx.count(coll, &[])? >= MOST_ACCOUNTS => return Err(Error::reason(Category::Invalid, "aiaccounts.too_many", "There are too many accounts already")),
        None => format!("{}-{}", if shared { "s" } else { "m" }, tx.new_id()),
    };
    let mut body = match &old {
        Some(d) => d.body.clone(),
        None => json!({"on": true, "models": [], "secret": null}),
    };
    // a name can change while the vendor is away; an address or a key cannot
    if old.is_none() || key.is_some() || given(i, "address").is_some() {
        let (v, address) = settle(tx, shared, old.as_ref().map(|d| &d.body), i, key.is_some())?;
        body["vendor"] = v["id"].clone();
        body["by"] = v["by"].clone();
        body["address"] = json!(address);
        body["checked"] = json!(tx.now());
        if old.is_none() {
            body["title"] = v["title"].clone();
        }
    }
    if let Some(t) = given(i, "title") {
        body["title"] = json!(t);
    }
    if let Some(k) = key {
        if let Some(before) = body["secret"].as_str() {
            tx.delete_secret(before)?;
        }
        let name = format!("{id}/{}", tx.new_id());
        tx.set_secret(&name, k)?;
        body["secret"] = json!(name);
        // the last four of a short key would tell too much of it
        let n = k.chars().count();
        body["hint"] = json!(if n >= 12 { k.chars().skip(n - 4).collect() } else { String::new() });
    }
    tx.put(coll, &id, body.clone(), old.as_ref().map_or(Expect::Absent, |d| Expect::Rev(d.rev)))?;
    tell(tx, shared, if old.is_some() { "updated" } else { "connected" }, &id, &body)?;
    Ok(json!({"id": id}))
}

fn forget(tx: &mut Tx, shared: bool, id: &str) -> Result<Value> {
    let coll = if shared { SHARED } else { MINE };
    let d = tx.get(coll, id)?.ok_or_else(gone)?;
    if let Some(s) = d.body["secret"].as_str() {
        tx.delete_secret(s)?;
    }
    tx.delete(coll, id)?;
    tell(tx, shared, "removed", id, &d.body)?;
    Ok(json!({}))
}

/// Tell what happened to a shared account. Of a private one nothing is told: an Event reaches every plugin that listens to all of them,
/// whatever its audience, so it would tell others that the account is there.
fn tell(tx: &mut Tx, shared: bool, what: &str, id: &str, body: &Value) -> Result<()> {
    if !shared {
        return Ok(());
    }
    let who = tx.who().acting_for.clone().unwrap_or_else(|| tx.who().subject.clone());
    tx.emit("aiaccounts.changed", Audience::subject(&who), json!({"what": what, "account": {"type": "aiaccounts.account", "id": id}, "title": body["title"], "by": who}))
}

/// Where a call goes, for the plugin's own work. `model`, when given, must be one that is switched on.
fn target(tx: &mut Tx, shared: bool, i: &Value) -> Result<Value> {
    let d = tx.get(if shared { SHARED } else { MINE }, text(i, "id"))?.ok_or_else(gone)?;
    let v = vendor_of(tx, &d.body)?.ok_or_else(no_vendor)?;
    let mut out = json!({"address": d.body["address"], "wire": v["wire"], "secret": d.body["secret"], "price": null});
    if let Some(m) = given(i, "model") {
        out["price"] = switched_on(&d.body, m).ok_or_else(not_offered)?["price"].clone();
    }
    Ok(out)
}

fn switched_on<'a>(body: &'a Value, model: &str) -> Option<&'a Value> {
    body["models"].as_array().filter(|_| body["on"] == true)?.iter().find(|m| m["model"] == model)
}

fn view(tx: &mut Tx, d: &Doc, shared: bool, full: bool) -> Result<Value> {
    let b = &d.body;
    let models: Vec<Value> = b["models"].as_array().into_iter().flatten().map(|m| {
        let mut v = m.clone();
        v["key"] = json!(format!("{}:{}", d.id, text(m, "model")));
        if !full {
            v.as_object_mut().map(|o| o.remove("price"));
        }
        v
    }).collect();
    let mut out = json!({"id": d.id, "title": b["title"], "shared": shared, "on": b["on"], "available": vendor_of(tx, b)?.is_some(), "can_edit": full, "models": models});
    if full {
        for k in ["vendor", "address", "hint", "checked"] {
            out[k] = b[k].clone();
        }
        out["has_key"] = json!(b["secret"].is_string());
    }
    Ok(out)
}

/// The one place a key is opened: a person's own in their name, a shared one while this plugin works as itself.
fn work(cx: &Outbound, shared: bool, i: &Value) -> Result<Value> {
    let model = given(i, "model");
    let t = cx.call(if shared { "aiaccounts.shared.target" } else { "aiaccounts.mine.target" }, json!({"id": i["id"], "model": model.unwrap_or("")}))?;
    let changed = || Error::reason(Category::Conflict, "aiaccounts.changed", "The account was changed just now. Try again");
    let key = t["secret"].as_str().map(|s| cx.secret(s)?.ok_or_else(changed)).transpose()?;
    let line = Line { net: cx.net()?, wire: Wire::named(text(&t, "wire")).ok_or_else(no_vendor)?, address: text(&t, "address"), key: key.as_deref(), tell: !shared };
    let Some(model) = model else { return Ok(json!({"models": line.models()?})) };
    let mut a = line.ask(model, i["messages"].as_array().map_or(&[], |m| m.as_slice()), i["max"].as_u64())?;
    // what the service says it charged, else what its tokens cost, else nothing: a cost is never made up
    let p = &t["price"];
    let charged = a.as_object_mut().and_then(|o| o.remove("charged")).and_then(|c| c.as_f64());
    let of = |tokens: &str, price: &str| Some(a["usage"][tokens].as_f64()? * p[price].as_f64()? / 1e6);
    if let Some(c) = charged {
        a["cost"] = json!({"amount": c, "currency": "USD"});
    } else if let (Some(x), Some(y)) = (of("input", "input"), of("output", "output")) {
        a["cost"] = json!({"amount": ((x + y) * 1e9).round() / 1e9, "currency": p["currency"]});
    }
    Ok(a)
}

fn reach(cx: &Outbound, shared: bool, i: Value) -> Result<Value> {
    if shared {
        cx.call_as_self("aiaccounts.shared.run", i)
    } else {
        work(cx, false, &i)
    }
}

/// Before anything leaves. No Budgets plugin means no limit; one that is there and cannot answer means no call.
fn afford(cx: &Outbound) -> Result<()> {
    if cx.provider("budgets").is_none() {
        return Ok(());
    }
    let b = cx.import("budgets", "budgets.check", json!({"source": "aiaccounts"}))
        .map_err(|_| Error::reason(Category::Internal, "aiaccounts.budget_unknown", "The budget could not be asked, so nothing was sent"))?;
    if b["allowed"] == true {
        return Ok(());
    }
    Err(Error::reason(Category::Denied, "aiaccounts.budget", "A budget stops this").with_params(json!({"reason": b["reason"]})))
}

/// Tell Usage. A record is the person's alone unless it says `shared`. That of a private account does not name the account either, so
/// nobody who comes by it learns which one it was.
fn note(cx: &Outbound, shared: bool, id: &str, model: &str, answer: Option<&Value>) {
    if cx.provider("usage").is_none() {
        return;
    }
    let mut r = json!({"source": "aiaccounts", "what": model, "units": {"calls": 1}, "ok": answer.is_some()});
    if shared {
        r["shared"] = json!(true);
        r["item"] = json!({"type": "aiaccounts.account", "id": id});
    }
    if let Some(a) = answer {
        r["units"]["input_tokens"] = a["usage"]["input"].clone();
        r["units"]["output_tokens"] = a["usage"]["output"].clone();
        if a["cost"].is_object() {
            r["cost"] = a["cost"].clone();
        }
    }
    // the answer is there and paid for: it is not lost for a book that cannot be written
    if let Err(e) = cx.import("usage", "usage.record", r) {
        cx.log(Level::Warn, "aiaccounts.use_not_recorded", json!({"reason": e.reason, "category": e.category}));
    }
}

/// Ask the service for its models with this address and key, which nobody has written down yet.
fn try_out(cx: &Outbound, p: &Value, key: Option<&str>) -> Result<Vec<Value>> {
    Line { net: cx.net()?, wire: Wire::named(text(p, "wire")).ok_or_else(no_vendor)?, address: text(p, "address"), key, tell: true }.models()
}

/// Write down what was tried out. The person's right to is looked at again: the service may have taken its time.
fn save(cx: &Outbound, shared: bool, prepared: &Value, i: Value) -> Result<Value> {
    cx.call("aiaccounts.prepare", prepared.clone())?;
    if shared {
        cx.call_as_self("aiaccounts.shared.keep", i)
    } else {
        cx.call("aiaccounts.mine.keep", i)
    }
}

fn reasons() -> Value {
    json!({
        "aiaccounts.not_found": "There is no such account", "aiaccounts.not_offered": "This model is not one you can use", "aiaccounts.unknown_vendor": "That vendor is not installed here",
        "aiaccounts.two_vendors": "Two plugins describe a vendor of this name", "aiaccounts.bad_address": "The address is not a safe one to send a key to", "aiaccounts.key_needed": "A new address needs the key again",
        "aiaccounts.too_many": "There are too many accounts already", "aiaccounts.changed": "The account was changed just now", "aiaccounts.budget": "A budget stops this", "aiaccounts.budget_unknown": "The budget could not be asked",
        "aiaccounts.no_answer": "The service did not answer; after a question the outcome is unknown", "aiaccounts.moved": "The service sent the request on to another address", "aiaccounts.bad_answer": "The service answered in another format",
        "aiaccounts.key_refused": "The service did not accept the key", "aiaccounts.not_covered": "The key does not cover this use", "aiaccounts.not_there": "The service has no such address or model",
        "aiaccounts.busy": "The service takes no more for now", "aiaccounts.refused": "The service refused the request", "aiaccounts.failed": "The service failed"})
}

pub struct AiAccounts;

impl Plugin for AiAccounts {
    fn manifest(&self) -> Manifest {
        let id = json!({"type": "string", "minLength": 1, "maxLength": 80});
        let word = |n: u32| json!({"type": "string", "maxLength": n});
        let price = json!({"type": "object", "required": ["input", "output", "currency"], "additionalProperties": false, "description": "For a million tokens",
            "properties": {"input": {"type": "number", "minimum": 0}, "output": {"type": "number", "minimum": 0}, "currency": {"type": "string", "minLength": 3, "maxLength": 3}}});
        let model = json!({"type": "object", "required": ["model"], "additionalProperties": false, "properties": {"model": {"type": "string", "minLength": 1, "maxLength": 200}, "name": word(200),
            "context": {"type": "integer", "minimum": 1, "maximum": 100_000_000}, "price": price}});
        let models = json!({"type": "array", "maxItems": 2000, "items": model});
        let chosen = json!({"type": "array", "maxItems": 100, "items": model});
        let messages = json!({"type": "array", "minItems": 1, "maxItems": 1000, "items": {"type": "object", "required": ["role", "content"], "additionalProperties": false,
            "properties": {"role": {"type": "string", "enum": ["system", "user", "assistant"]}, "content": {"type": "string", "minLength": 1, "maxLength": 2_000_000}}}});
        let max = json!({"type": "integer", "minimum": 1, "maximum": 1_000_000, "description": "The most tokens the answer may have"});
        let mut secret = word(500);
        secret["x-secret"] = json!(true);
        let fields = json!({"type": "object", "additionalProperties": false, "properties": {"address": word(300), "key": secret}});
        let answer = json!({"type": "object", "required": ["text", "usage"], "properties": {"text": {"type": "string"}, "cut": {"type": "boolean", "description": "The answer stopped at the limit"},
            "usage": {"type": "object", "required": ["input", "output"], "properties": {"input": {"type": "integer"}, "output": {"type": "integer"}}},
            "cost": {"type": "object", "required": ["amount", "currency"], "properties": {"amount": {"type": "number"}, "currency": {"type": "string"}}}}});
        let only_id = json!({"type": "object", "required": ["id"], "additionalProperties": false, "properties": {"id": id}});
        let listed = json!({"type": "object", "required": ["models"], "properties": {"models": models}});
        let connected = json!({"type": "object", "required": ["id"], "properties": {"id": id, "models": models}});
        let done = json!({"type": "object"});
        let why = reasons();
        let op = |kind: &str, permission: &str, description: &str, input: &Value, output: &Value| json!({"kind": kind, "permission": permission, "description": description, "input": input, "output": output, "reasons": why});
        // a guard may look at which model is asked and refuse; the words are not its business
        let mut ask = op("outbound", "aiaccounts.use", "Ask a model and wait for the whole answer. `model` is a `key` of the list. Asking again asks twice, and may be charged twice", &json!({"type": "object", "required": ["model", "messages"], "additionalProperties": false,
            "properties": {"model": word(300), "messages": messages, "max": max}}), &answer);
        ask["hooks"] = json!({"before": {"reads": ["model", "max"], "veto": true}});
        let keep = json!({"type": "object", "additionalProperties": false, "properties": {"id": id, "vendor": word(40), "title": word(80), "address": word(300), "key": secret}});
        let aim = json!({"type": "object", "required": ["id"], "additionalProperties": false, "properties": {"id": id, "model": word(200)}});
        let aimed = json!({"type": "object", "required": ["address", "wire"]});
        serde_json::from_value(json!({
            "id": ID, "version": "0.1.0", "name": "AI accounts", "namespaces": ["aiaccounts"],
            "description": "Accounts with AI services: your own, or shared by an administrator. Any product can ask a model through them without ever seeing a key",
            "requires": {"capabilities": ["net", "secrets", "emit"], "ports": ["secrets", "net"], "extension_points": ["aiaccounts.vendor@^1"]},
            "imports": {
                "usage": {"plugin": "@nuah/usage", "version": "^0", "operations": ["usage.record"], "optional": true},
                "budgets": {"plugin": "@nuah/budgets", "version": "^0", "operations": ["budgets.check"], "optional": true}},
            "defines": {"extension_points": {"aiaccounts.vendor": {"policy": "many", "version": "1.0.0", "input": {"type": "object"},
                "description": "A service accounts can be made with, described by data alone. `wire` is the format it speaks. `address` is where it is; with a field `address` the person may give another. A field `key` is the secret",
                "data": {"type": "object", "required": ["id", "title", "wire", "fields"], "additionalProperties": false, "properties": {
                    "id": {"type": "string", "minLength": 1, "maxLength": 40}, "title": {"type": "string", "minLength": 1, "maxLength": 80}, "description": word(300), "wire": {"type": "string", "enum": wires::NAMES}, "address": word(300),
                    "fields": {"type": "array", "maxItems": 2, "items": {"type": "object", "required": ["key", "title", "kind", "required"], "additionalProperties": false, "properties": {
                        "key": {"type": "string", "enum": ["address", "key"]}, "title": word(80), "kind": {"type": "string", "enum": ["text", "secret"]}, "required": {"type": "boolean"}, "hint": word(300)}}}}}}}},
            "provides": [{"extension_point": POINT, "data": {"id": "compatible", "title": "Any compatible service", "wire": "openai", "description": "Any service or model server that speaks the common chat format",
                "fields": [{"key": "address", "title": "Address", "kind": "text", "required": true, "hint": "For example https://api.example.com/v1"},
                    {"key": "key", "title": "Key", "kind": "secret", "required": false, "hint": "Kept sealed and never shown again"}]}}],
            "permissions": {
                "aiaccounts.use": {"description": "Ask the models you are offered, and keep accounts of your own", "default": ["admin", "member"]},
                "aiaccounts.manage": {"description": "Look after the accounts everyone shares, and point an account at a server on this machine", "default": ["admin"]},
                "aiaccounts.self": {"description": "Open a shared key and write shared accounts down (only this plugin itself, after it has checked who asks)", "default": [format!("plugin:{ID}")]}},
            "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/aiaccounts.json")).expect("the schema file is JSON")},
            "events": {"aiaccounts.changed": {"description": "A shared account was connected, updated, switched on or off, given other models, or removed. Of a private account nothing is told",
                "data": {"type": "object", "required": ["what", "account", "title", "by"], "properties": {"what": {"type": "string"}, "account": {"type": "object"}, "title": {"type": "string"}, "by": {"type": "string"}}}}},
            "operations": {
                "aiaccounts.kinds": op("query", "aiaccounts.use", "The vendors an account can be made with, and what each asks for", &json!({"type": "object", "additionalProperties": false}), &json!({"type": "object", "required": ["kinds"], "properties": {"kinds": {"type": "array", "items": {"type": "object"}}}})),
                "aiaccounts.list": op("query", "aiaccounts.use", "Your own accounts and the shared ones, with the models that are switched on. Ask one by its `key`", &json!({"type": "object", "additionalProperties": false}), &json!({"type": "object", "required": ["accounts"], "properties": {"accounts": {"type": "array", "items": {"type": "object"}}}})),
                "aiaccounts.connect": op("outbound", "aiaccounts.use", "Connect an account, once the service has accepted its key. Answers the models it offers; none is switched on yet", &json!({"type": "object", "required": ["vendor", "fields"], "additionalProperties": false,
                    "properties": {"vendor": word(40), "title": word(80), "shared": {"type": "boolean", "description": "For everyone, not only you"}, "fields": fields}}), &connected),
                "aiaccounts.check": op("outbound", "aiaccounts.use", "See whether the service still accepts the account", &only_id, &json!({"type": "object", "required": ["working"], "properties": {"working": {"type": "boolean"}}})),
                "aiaccounts.update": op("outbound", "aiaccounts.use", "Change the name, the key or the address. A new address needs the key again", &json!({"type": "object", "required": ["id"], "additionalProperties": false, "properties": {"id": id, "title": word(80), "fields": fields}}), &connected),
                "aiaccounts.enable": op("command", "aiaccounts.use", "Switch an account on or off. Switched off it keeps everything and offers nothing", &json!({"type": "object", "required": ["id", "on"], "additionalProperties": false, "properties": {"id": id, "on": {"type": "boolean"}}}), &done),
                "aiaccounts.models": op("outbound", "aiaccounts.use", "The models the service offers this account now", &only_id, &listed),
                "aiaccounts.choose": op("command", "aiaccounts.use", "Choose the models that are switched on: exactly these", &json!({"type": "object", "required": ["id", "models"], "additionalProperties": false, "properties": {"id": id, "models": chosen}}), &done),
                "aiaccounts.remove": op("outbound", "aiaccounts.use", "Remove an account and its key", &only_id, &done),
                "aiaccounts.ask": ask,
                "aiaccounts.pick": op("query", "aiaccounts.use", "Whether you may use a model now, and whose account it is (used by ask)", &json!({"type": "object", "required": ["model"], "additionalProperties": false, "properties": {"model": word(300)}}), &json!({"type": "object", "required": ["id", "shared", "model"]})),
                "aiaccounts.prepare": op("query", "aiaccounts.use", "Whether you may make or change an account like this, and where its key would go (used before anything is sent)", &json!({"type": "object", "additionalProperties": false,
                    "properties": {"id": id, "vendor": word(40), "shared": {"type": "boolean"}, "address": word(300), "has_key": {"type": "boolean"}}}), &json!({"type": "object", "required": ["shared"]})),
                "aiaccounts.mine.keep": op("command", "aiaccounts.use", "Write your own account down (used once the service has accepted it)", &keep, &connected),
                "aiaccounts.mine.forget": op("command", "aiaccounts.use", "Forget your own account and its key", &only_id, &done),
                "aiaccounts.mine.target": op("query", "aiaccounts.use", "Where a call on your own account goes", &aim, &aimed),
                "aiaccounts.shared.keep": op("command", "aiaccounts.self", "Write a shared account down", &keep, &connected),
                "aiaccounts.shared.forget": op("command", "aiaccounts.self", "Forget a shared account and its key", &only_id, &done),
                "aiaccounts.shared.target": op("query", "aiaccounts.self", "Where a call on a shared account goes", &aim, &aimed),
                "aiaccounts.shared.run": op("outbound", "aiaccounts.self", "Make a call with a shared key", &json!({"type": "object", "required": ["id"], "additionalProperties": false, "properties": {"id": id, "model": word(200), "messages": messages, "max": max}}), &done)
            }
        }))
        .expect("a valid manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.provide(POINT, |_, _| Ok(json!({})));
        b.op("aiaccounts.kinds", |tx, _| {
            let mut all = vendors(tx)?;
            for v in &mut all {
                v.as_object_mut().map(|o| o.remove("wire"));
            }
            Ok(json!({"kinds": all}))
        });
        b.op("aiaccounts.list", |tx, _| {
            let manages = tx.holds(MANAGE)?;
            let mut out = vec![];
            for (coll, shared) in [(MINE, false), (SHARED, true)] {
                let mut docs = tx.query(coll, &Query::new().limit(100))?.items;
                docs.sort_by(|a, b| (text(&a.body, "title"), &a.id).cmp(&(text(&b.body, "title"), &b.id)));
                for d in docs {
                    let v = view(tx, &d, shared, !shared || manages)?;
                    if v["can_edit"] == true || (v["on"] == true && v["available"] == true) {
                        out.push(v);
                    }
                }
            }
            Ok(json!({"accounts": out}))
        });
        b.op("aiaccounts.pick", |tx, i| {
            let (id, model) = text(&i, "model").split_once(':').ok_or_else(not_offered)?;
            let (shared, d) = find(tx, id).map_err(|e| if e.category == Category::NotFound { not_offered() } else { e })?;
            if switched_on(&d.body, model).is_none() || vendor_of(tx, &d.body)?.is_none() {
                return Err(not_offered());
            }
            Ok(json!({"id": id, "shared": shared, "model": model}))
        });
        b.op("aiaccounts.prepare", |tx, i| {
            let old = given(&i, "id").map(|id| looked_after(tx, id)).transpose()?;
            let shared = old.as_ref().map_or(i["shared"] == true, |(s, _)| *s);
            if shared && !tx.holds(MANAGE)? {
                return Err(Error::denied(MANAGE));
            }
            // only the right to, for work that changes neither key nor address
            if old.is_some() && given(&i, "address").is_none() && i["has_key"] != true {
                return Ok(json!({"shared": shared}));
            }
            let (v, address) = settle(tx, shared, old.as_ref().map(|(_, d)| &d.body), &i, i["has_key"] == true)?;
            Ok(json!({"shared": shared, "address": address, "wire": v["wire"]}))
        });
        b.outbound("aiaccounts.connect", |cx, i| {
            let (f, key) = (&i["fields"], given(&i["fields"], "key"));
            let asked = json!({"vendor": i["vendor"], "shared": i["shared"] == true, "address": text(f, "address"), "has_key": key.is_some()});
            let p = cx.call("aiaccounts.prepare", asked.clone())?;
            let models = try_out(cx, &p, key)?;
            let kept = save(cx, p["shared"] == true, &asked, json!({"vendor": i["vendor"], "title": text(&i, "title"), "address": p["address"], "key": key.unwrap_or("")}))?;
            Ok(json!({"id": kept["id"], "models": models}))
        });
        b.outbound("aiaccounts.update", |cx, i| {
            let (f, key) = (&i["fields"], given(&i["fields"], "key"));
            let asked = json!({"id": i["id"], "address": text(f, "address"), "has_key": key.is_some()});
            let p = cx.call("aiaccounts.prepare", asked.clone())?;
            let mut keep = json!({"id": i["id"], "title": text(&i, "title")});
            let mut out = json!({"id": i["id"]});
            // the same address given again changes nothing, and has nothing to try without its key
            if let Some(k) = key {
                out["models"] = json!(try_out(cx, &p, key)?);
                // address and key are written together, so two changes at once never mix them
                keep["address"] = p["address"].clone();
                keep["key"] = json!(k);
            } else if p["address"].is_string() {
                keep["address"] = p["address"].clone();
            }
            save(cx, p["shared"] == true, &asked, keep)?;
            Ok(out)
        });
        b.outbound("aiaccounts.check", |cx, i| {
            let p = cx.call("aiaccounts.prepare", json!({"id": i["id"]}))?;
            reach(cx, p["shared"] == true, json!({"id": i["id"]}))?;
            Ok(json!({"working": true}))
        });
        b.outbound("aiaccounts.models", |cx, i| {
            let p = cx.call("aiaccounts.prepare", json!({"id": i["id"]}))?;
            reach(cx, p["shared"] == true, json!({"id": i["id"]}))
        });
        b.outbound("aiaccounts.remove", |cx, i| {
            // a shared key was sealed in this plugin's name, so only the plugin as itself can take it away
            let p = cx.call("aiaccounts.prepare", json!({"id": i["id"]}))?;
            if p["shared"] == true {
                cx.call_as_self("aiaccounts.shared.forget", json!({"id": i["id"]}))
            } else {
                cx.call("aiaccounts.mine.forget", json!({"id": i["id"]}))
            }
        });
        b.op("aiaccounts.enable", |tx, i| {
            let (shared, d) = looked_after(tx, text(&i, "id"))?;
            let mut body = d.body;
            body["on"] = i["on"].clone();
            tx.put(if shared { SHARED } else { MINE }, &d.id, body.clone(), Expect::Rev(d.rev))?;
            tell(tx, shared, if body["on"] == true { "on" } else { "off" }, &d.id, &body)?;
            Ok(json!({}))
        });
        b.op("aiaccounts.choose", |tx, i| {
            let (shared, d) = looked_after(tx, text(&i, "id"))?;
            let mut models: Vec<Value> = vec![];
            for m in i["models"].as_array().into_iter().flatten() {
                if !models.iter().any(|x| x["model"] == m["model"]) {
                    models.push(m.clone());
                }
            }
            let mut body = d.body;
            body["models"] = json!(models);
            tx.put(if shared { SHARED } else { MINE }, &d.id, body.clone(), Expect::Rev(d.rev))?;
            tell(tx, shared, "models", &d.id, &body)?;
            Ok(json!({}))
        });
        b.outbound("aiaccounts.ask", |cx, i| {
            let p = cx.call("aiaccounts.pick", json!({"model": i["model"]}))?;
            afford(cx)?;
            let mut run = json!({"id": p["id"], "model": p["model"], "messages": i["messages"]});
            if !i["max"].is_null() {
                run["max"] = i["max"].clone();
            }
            let a = reach(cx, p["shared"] == true, run);
            note(cx, p["shared"] == true, text(&p, "id"), text(&p, "model"), a.as_ref().ok());
            a
        });
        b.op("aiaccounts.mine.keep", |tx, i| keep(tx, false, &i));
        b.op("aiaccounts.shared.keep", |tx, i| keep(tx, true, &i));
        b.op("aiaccounts.mine.forget", |tx, i| forget(tx, false, text(&i, "id")));
        b.op("aiaccounts.shared.forget", |tx, i| forget(tx, true, text(&i, "id")));
        b.op("aiaccounts.mine.target", |tx, i| target(tx, false, &i));
        b.op("aiaccounts.shared.target", |tx, i| target(tx, true, &i));
        b.outbound("aiaccounts.shared.run", |cx, i| work(cx, true, &i));
    }
}

/// Anthropic, at its own address: a vendor is only this description.
pub struct VendorAnthropic;

impl Plugin for VendorAnthropic {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({
            "id": "@nuah/ai-vendor-anthropic", "version": "0.1.0", "name": "Anthropic",
            "description": "Anthropic as a vendor for AI accounts",
            "requires": {"extension_points": ["aiaccounts.vendor@^1"]},
            "provides": [{"extension_point": POINT, "data": {"id": "anthropic", "title": "Anthropic", "wire": "anthropic", "address": "https://api.anthropic.com/v1",
                "fields": [{"key": "key", "title": "Key", "kind": "secret", "required": true, "hint": "Kept sealed and never shown again"}]}}]
        }))
        .expect("a valid manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.provide(POINT, |_, _| Ok(json!({})));
    }
}
