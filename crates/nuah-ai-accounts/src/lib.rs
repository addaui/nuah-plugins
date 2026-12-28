// SPDX-License-Identifier: Apache-2.0
//! AI accounts: the services that answer with a model, the keys to them, and one way to ask. A product asks with `aiaccounts.ask` and
//! never meets a key. A person's own account is theirs alone: nobody else, an administrator included, sees it, uses it or learns that it
//! is there. A shared one is looked after by whoever holds `aiaccounts.manage`; everyone else sees its name and its switched-on models.
//!
//! Both kinds of key are sealed by the `secrets` Port. A person's is kept in their name; a shared one in the name of this plugin, so only
//! work this plugin does as itself (`aiaccounts.shared.run`) can open it. No Operation gives a key back.
//!
//! A vendor is a plugin that describes itself at the point `aiaccounts.vendor` and names one of the formats in [`wires`].
//!
//! An answer can be followed while it is written: a product names what it is for (`item`), and the plugin that follows things of that type
//! at `aiaccounts.follower` hears each piece and says whether to go on.

#![recursion_limit = "256"]

use nuah_kernel::*;
use nuah_spending::{Most, Reserved, Spend, Stopped, Used};
use serde_json::{json, Value};

mod lines;
pub mod vendors;
pub mod wires;
pub use vendors::*;
use wires::{Line, Wire};

const ID: &str = "@nuah/ai-accounts";
const POINT: &str = "aiaccounts.vendor";
const FOLLOWER: &str = "aiaccounts.follower";
const MINE: &str = "aiaccounts.mine";
const SHARED: &str = "aiaccounts.shared";
const PERMITS: &str = "aiaccounts.permits";
const OWED: &str = "aiaccounts.owed";
const MANAGE: &str = "aiaccounts.manage";
const USE: &str = "aiaccounts.use";
const CALL: &str = "aiaccounts.call";
const MOST_ACCOUNTS: u64 = 20;
/// How long a service is asked again what a piece of work cost.
const OWED_FOR: i64 = 24 * 60 * 60_000;
const MOST_OWED: u64 = 500;
/// How long a mover has to use a permit.
const PERMIT: i64 = 5 * 60_000;
/// Of a vendor's description, what a call needs to know.
const WAYS: [&str; 7] = ["key_in", "max_as", "cache_marks", "cache_for", "charges", "charge_path", "session_header"];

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

fn not_confirmed() -> Error {
    Error::reason(Category::Invalid, "aiaccounts.confirm", "This vendor asks you to confirm something first, and nothing is sent before you did")
}

fn no_vendor() -> Error {
    Error::reason(Category::Invalid, "aiaccounts.unknown_vendor", "That vendor is not installed here")
}

/// Every vendor that is installed, each with the plugin that described it.
fn installed(tx: &mut Tx) -> Result<Vec<Value>> {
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
    let mut all = installed(tx)?;
    all.retain(|v| text(v, "id") == id);
    match all.len() {
        0 => Err(no_vendor()),
        1 => Ok(all.remove(0)),
        _ => Err(Error::reason(Category::Conflict, "aiaccounts.two_vendors", "Two plugins describe a vendor of this name. An administrator has to switch one off")),
    }
}

/// The vendor an account was made with.
fn vendor_of(tx: &mut Tx, body: &Value) -> Result<Option<Value>> {
    Ok(installed(tx)?.into_iter().find(|v| v["id"] == body["vendor"] && v["by"] == body["by"]))
}

fn asks_for<'a>(vendor: &'a Value, field: &str) -> Option<&'a Value> {
    vendor["fields"].as_array().into_iter().flatten().find(|f| f["key"] == field)
}

/// What the person chose for the header the key goes in, if that is one the vendor offers. The address stays the same, so a key that is kept
/// already may go on in another header.
fn key_in<'a>(vendor: &Value, i: &'a Value) -> Result<Option<&'a str>> {
    let Some(way) = given(i, "key_in") else { return Ok(None) };
    let offered = asks_for(vendor, "key_in").and_then(|f| f["options"].as_array()).into_iter().flatten().any(|o| o["value"] == way);
    offered.then_some(Some(way)).ok_or_else(|| Error::invalid("key_in", "is not a way this vendor offers"))
}
/// The header it goes in: as chosen, else as the vendor says, else the first of those it offers. Null is the usual one of the format.
fn header_of(vendor: &Value, chosen: &Value) -> Value {
    let first = asks_for(vendor, "key_in").map_or(&Value::Null, |f| &f["options"][0]["value"]);
    [chosen, &vendor["key_in"], first].into_iter().find(|v| !v.is_null()).cloned().unwrap_or(Value::Null)
}

/// A key goes to this address, so it is a secure one with nothing hidden in it; plain http only to this very machine, and only when `local`.
fn address_ok(address: &str, local: bool) -> bool {
    if address.len() > 300 || address.contains(|c: char| c.is_whitespace() || c.is_control() || "@?#%\\".contains(c)) || address.split('/').any(|s| s == "." || s == "..") {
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
    // a vendor with something to confirm is not reached around it, under another vendor's name
    let places = |o: &Value| std::iter::once(&o["address"]).chain(o["also"].as_array().into_iter().flatten()).filter_map(Value::as_str).any(|p| wires::within(&address, p));
    if let Some(o) = installed(tx)?.iter().find(|o| asks_for(o, "confirmed").is_some() && (&o["id"], &o["by"]) != (&v["id"], &v["by"]) && places(o)) {
        return Err(Error::reason(Category::Invalid, "aiaccounts.other_vendor", &format!("This address belongs to {}. Choose that vendor", text(o, "title"))));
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

/// Seal a key and write its name in the account, in place of the one before.
fn seal(tx: &mut Tx, id: &str, body: &mut Value, k: &str) -> Result<()> {
    if let Some(before) = body["secret"].as_str() {
        tx.delete_secret(before)?;
    }
    let name = format!("{id}/{}", tx.new_id());
    tx.set_secret(&name, k)?;
    body["secret"] = json!(name);
    // the last four of a short key would tell too much of it
    let n = k.chars().count();
    body["hint"] = json!(if n >= 12 { k.chars().skip(n - 4).collect() } else { String::new() });
    Ok(())
}

fn too_many() -> Error {
    Error::reason(Category::Invalid, "aiaccounts.too_many", "There are too many accounts already")
}

/// Write an account down, its key sealed in the name of whoever this work is done as.
fn keep(tx: &mut Tx, shared: bool, i: &Value) -> Result<Value> {
    let coll = if shared { SHARED } else { MINE };
    let old = given(i, "id").map(|id| tx.get(coll, id)?.ok_or_else(gone)).transpose()?;
    let key = given(i, "key");
    let id = match &old {
        Some(d) => d.id.clone(),
        None if tx.count(coll, &[])? >= MOST_ACCOUNTS => return Err(too_many()),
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
        // another key is another account at the vendor
        if key.is_some() && asks_for(&v, "confirmed").is_some() && i["confirmed"] != true {
            return Err(not_confirmed());
        }
        if old.is_none() {
            body["title"] = v["title"].clone();
        }
    }
    if given(i, "key_in").is_some() {
        let v = vendor_of(tx, &body)?.ok_or_else(no_vendor)?;
        body["key_in"] = json!(key_in(&v, i)?);
    }
    if let Some(t) = given(i, "title") {
        body["title"] = json!(t);
    }
    if i["confirmed"] == true {
        body["confirmed"] = json!(tx.now());
    }
    if let Some(k) = key {
        seal(tx, &id, &mut body, k)?;
    }
    tx.put(coll, &id, body.clone(), old.as_ref().map_or(Expect::Absent, |d| Expect::Rev(d.rev)))?;
    tell(tx, shared, if old.is_some() { "updated" } else { "connected" }, &id, &body)?;
    Ok(json!({"id": id}))
}

/// Write down an account that was kept elsewhere, under the id it had there. The service is not asked. One that is here already stays as it
/// is, so a move that stopped half way can start again.
fn bring(tx: &mut Tx, shared: bool, i: &Value) -> Result<Value> {
    let (coll, id) = (if shared { SHARED } else { MINE }, text(i, "id"));
    let start = if shared { "s-" } else { "m-" };
    if !id.starts_with(start) || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)) {
        return Err(Error::invalid("id", &format!("must start with {start} and hold only letters, digits, - and _")));
    }
    if tx.get(coll, id)?.is_some() {
        return Ok(json!({"id": id, "new": false}));
    }
    if tx.count(coll, &[])? >= MOST_ACCOUNTS {
        return Err(too_many());
    }
    let key = given(i, "key");
    let (v, address) = settle(tx, shared, None, i, key.is_some())?;
    let mut models: Vec<Value> = vec![];
    for m in i["models"].as_array().into_iter().flatten() {
        let mut m = m.clone();
        // elsewhere nothing may have stood for "nobody knows"
        if m["free"] != true && costs_nothing(&m) {
            m.as_object_mut().map(|o| o.remove("price"));
        }
        if !models.iter().any(|x| x["model"] == m["model"]) {
            models.push(m);
        }
    }
    let title = given(i, "title").unwrap_or(text(&v, "title"));
    let mut body = json!({"vendor": v["id"], "by": v["by"], "title": title, "address": address, "on": i["on"] != false, "models": models, "secret": null});
    if let Some(way) = key_in(&v, i)? {
        body["key_in"] = json!(way);
    }
    if i["confirmed"] == true {
        body["confirmed"] = json!(tx.now());
    }
    if let Some(k) = key {
        seal(tx, id, &mut body, k)?;
    }
    tx.put(coll, id, body.clone(), Expect::Absent)?;
    tell(tx, shared, "connected", id, &body)?;
    Ok(json!({"id": id, "new": true}))
}

/// Let the person a mover works for bring one account of theirs. Their key has to be sealed in their own name, which only work done as them
/// can do; and only the mover can give them this.
fn permit(tx: &mut Tx) -> Result<Value> {
    let person = tx.who().acting_for.clone().filter(|p| !p.is_empty()).ok_or_else(|| Error::reason(Category::Invalid, "aiaccounts.nobody", "A private account can only be brought while its owner is there"))?;
    let now = tx.now();
    for d in tx.query(PERMITS, &Query::new().limit(100))?.items {
        if d.body["until"].as_i64().is_none_or(|u| u < now) {
            tx.delete(PERMITS, &d.id)?;
        }
    }
    let id = tx.new_id();
    tx.put(PERMITS, &id, json!({"for": person, "until": now + PERMIT}), Expect::Absent)?;
    Ok(json!({"permit": id}))
}

/// Use a permit up.
fn permitted(tx: &mut Tx, id: &str) -> Result<()> {
    let ok = tx.get(PERMITS, id)?.is_some_and(|d| d.body["for"] == json!(tx.who().subject) && d.body["until"].as_i64().is_some_and(|u| u >= tx.now()));
    if !ok {
        return Err(Error::reason(Category::Denied, "aiaccounts.no_permit", "Only a mover an operator allowed can bring accounts here"));
    }
    tx.delete(PERMITS, id)?;
    Ok(())
}

/// Who follows answers for things of this type: an operation of the very plugin that owns the type, or nobody.
fn follower(tx: &mut Tx, kind: &str) -> Result<Value> {
    let calls = tx.callable();
    let space = |s: &str| s.split('.').next().unwrap_or("").to_string();
    let mut found: Vec<Value> = tx.provided(FOLLOWER)?.into_iter().filter(|p| p["data"]["types"].as_array().into_iter().flatten().any(|t| t == kind)).filter(|p| {
        let op = text(&p["data"], "op");
        space(op) == space(kind) && calls.iter().any(|c| c["operation"] == op && c["plugin"] == p["plugin"])
    }).map(|p| p["data"]["op"].clone()).collect();
    found.dedup();
    Ok(json!({"op": found.first()}))
}

fn forget(tx: &mut Tx, shared: bool, id: &str) -> Result<Value> {
    let coll = if shared { SHARED } else { MINE };
    let d = tx.get(coll, id)?.ok_or_else(gone)?;
    if let Some(s) = d.body["secret"].as_str() {
        tx.delete_secret(s)?;
    }
    for o in tx.query(OWED, &Query::new().eq("account", id).limit(MOST_OWED as usize))?.items {
        tx.delete(OWED, &o.id)?;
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

/// One of the calls a vendor declared. Its path starts at the account's address and stays below it, or at the root of that server when the
/// account is at the vendor's own address; a declaration that would lead anywhere else is none.
fn declared<'a>(vendor: &'a Value, address: &Value, name: &str) -> Result<&'a Value> {
    let part = |s: &str| !s.is_empty() && !s.bytes().all(|b| b == b'.') && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
    let below = |p: &str| p.strip_prefix('/').is_some_and(|p| p.split('/').all(part));
    // elsewhere on a server that a person named there may be somebody else
    let own = vendor["address"].as_str().is_some_and(|v| address.as_str().is_some_and(|a| a.trim_end_matches('/') == v.trim_end_matches('/')));
    let found = vendor["calls"].as_array().into_iter().flatten().find(|c| c["name"] == name && below(text(c, "path")) && (c["at"] != "server" || own));
    found.ok_or_else(|| Error::reason(Category::NotFound, "aiaccounts.no_such_call", "The vendor of this account has no such call"))
}

/// Whether this person may make this call on this account, whose account it is, and whether it costs money. Which right it takes depends on
/// whose account it is, so the Core cannot ask for it and it is asked here: your own takes `aiaccounts.use`, a shared one `aiaccounts.call`,
/// and who does not hold that is told nothing of it.
fn may_call(tx: &mut Tx, i: &Value) -> Result<Value> {
    let (shared, d) = find(tx, text(i, "account"))?;
    if shared && (!tx.holds(CALL)? || (d.body["on"] != true && !tx.holds(MANAGE)?)) {
        return Err(gone());
    }
    if !shared && !tx.holds(USE)? {
        return Err(Error::denied(USE));
    }
    let v = vendor_of(tx, &d.body)?.ok_or_else(no_vendor)?;
    let c = declared(&v, &d.body["address"], text(i, "call"))?;
    let reads = c["method"] == "GET";
    if (c["paid"] == true || !reads) && asks_for(&v, "confirmed").is_some() && !d.body["confirmed"].is_i64() {
        return Err(not_confirmed());
    }
    if reads && !i["body"].is_null() {
        return Err(Error::invalid("body", "is not sent with a call that only reads"));
    }
    Ok(json!({"shared": shared, "paid": c["paid"] == true}))
}

/// Use up the reservation a paid call goes on. The limits say whether it is good, in one step with marking it, so it carries one call. Where
/// no limits are installed there is nothing to reserve with, and the call goes, as a question does.
fn on_hold(cx: &Outbound, i: &Value) -> Result<()> {
    match cx.partner("holds") {
        Partner::Absent => return Ok(()),
        Partner::Unfit(u) => {
            cx.log(Level::Error, "aiaccounts.budget_unknown", json!({"why": u.why, "message": u.message}));
            return Err(nuah_spending::unknown("aiaccounts"));
        }
        Partner::Ready(_) => {}
    }
    let Some(hold) = given(i, "hold") else {
        return Err(Error::reason(Category::Invalid, "aiaccounts.hold_needed", "This call costs money, and none was kept aside for it"));
    };
    // as this plugin: a person needs no right to the limits for this
    match cx.call_as_self("budgets.claim", json!({"id": hold, "item": {"type": "aiaccounts.account", "id": i["account"]}})) {
        Ok(a) if a["claimed"] == true => Ok(()),
        Ok(a) => Err(Error::reason(Category::Denied, "aiaccounts.hold_refused", "The money kept aside does not stand for this call").with_params(json!({"why": a["why"]}))),
        Err(e) => {
            cx.log(Level::Error, "aiaccounts.budget_unknown", json!({"reason": e.reason, "category": e.category}));
            Err(nuah_spending::unknown("aiaccounts"))
        }
    }
}

/// Where a call goes, for the plugin's own work. `model`, when given, must be one that is switched on.
fn target(tx: &mut Tx, shared: bool, i: &Value) -> Result<Value> {
    let d = tx.get(if shared { SHARED } else { MINE }, text(i, "id"))?.ok_or_else(gone)?;
    let v = vendor_of(tx, &d.body)?.ok_or_else(no_vendor)?;
    let mut out = json!({"address": d.body["address"], "wire": v["wire"], "secret": d.body["secret"], "price": null, "ways": {}});
    for k in WAYS {
        if !v[k].is_null() {
            out["ways"][k] = v[k].clone();
        }
    }
    out["ways"]["key_in"] = header_of(&v, &d.body["key_in"]);
    if let Some(c) = given(i, "call") {
        let c = declared(&v, &d.body["address"], c)?;
        out["method"] = c["method"].clone();
        out["path"] = json!(text(c, "path").trim_start_matches('/'));
        out["at"] = c["at"].clone();
        out["protocol"] = c["protocol"].clone();
    }
    if let Some(m) = given(i, "model") {
        if asks_for(&v, "confirmed").is_some() && !d.body["confirmed"].is_i64() {
            return Err(not_confirmed());
        }
        let m = switched_on(&d.body, m).ok_or_else(not_offered)?;
        out["context"] = m["context"].clone();
        out["free"] = json!(m["free"] == true && costs_nothing(m));
        // a price of nothing that nobody meant is no price
        if out["free"] == true || !costs_nothing(m) {
            out["price"] = m["price"].clone();
        }
    }
    Ok(out)
}

fn costs_nothing(model: &Value) -> bool {
    let p = &model["price"];
    p["input"].as_f64() == Some(0.0) && p["output"].as_f64() == Some(0.0)
}
fn switched_on<'a>(body: &'a Value, model: &str) -> Option<&'a Value> {
    body["models"].as_array().filter(|_| body["on"] == true)?.iter().find(|m| m["model"] == model)
}

/// How many seconds the service of a vendor keeps what was said to a model: a format that has to be told what to keep forgets it after five
/// minutes, and where nothing is said it is taken to be half an hour.
fn cache_for(vendor: &Value, model: &str) -> u64 {
    let told = vendor["wire"] == "anthropic" || vendor["cache_marks"].as_array().into_iter().flatten().filter_map(Value::as_str).any(|m| model.starts_with(m));
    if told { 300 } else { vendor["cache_for"].as_u64().unwrap_or(1800) }
}

fn view(tx: &mut Tx, d: &Doc, shared: bool, full: bool) -> Result<Value> {
    let b = &d.body;
    let vendor = vendor_of(tx, b)?;
    let models: Vec<Value> = b["models"].as_array().into_iter().flatten().filter(|m| full || m["audience"] != "managers").map(|m| {
        let mut v = m.clone();
        v["key"] = json!(format!("{}:{}", d.id, text(m, "model")));
        if let Some(vendor) = &vendor {
            v["cache_for"] = json!(cache_for(vendor, text(m, "model")));
        }
        if !full {
            v.as_object_mut().map(|o| (o.remove("price"), o.remove("free")));
        }
        v
    }).collect();
    let mut out = json!({"id": d.id, "title": b["title"], "shared": shared, "on": b["on"], "available": vendor.is_some(), "can_edit": full, "models": models});
    if full {
        for k in ["vendor", "address", "hint", "checked"] {
            out[k] = b[k].clone();
        }
        if let Some(v) = vendor.filter(|v| asks_for(v, "key_in").is_some()) {
            out["key_in"] = header_of(&v, &b["key_in"]);
        }
        out["has_key"] = json!(b["secret"].is_string());
        out["confirmed"] = json!(b["confirmed"].is_i64());
    }
    Ok(out)
}

/// The one place a key is opened: a person's own in their name, a shared one while this plugin works as itself.
fn work(cx: &Outbound, shared: bool, i: &Value) -> Result<Value> {
    let mut sent = false;
    run(cx, shared, i, &mut sent).map_err(|mut e| {
        if !sent && (given(i, "model").is_some() || given(i, "call").is_some()) && e.params["outcome"].is_null() {
            // whoever keeps the money for this must know that nothing left
            let mut p = e.params.as_object().cloned().unwrap_or_default();
            p.insert("outcome".into(), json!("no"));
            e.params = Value::Object(p);
        }
        e
    })
}
/// `sent` says that something may have left, so that only the service knows how it ended.
fn run(cx: &Outbound, shared: bool, i: &Value, sent: &mut bool) -> Result<Value> {
    let model = given(i, "model");
    let t = cx.call(if shared { "aiaccounts.shared.target" } else { "aiaccounts.mine.target" }, json!({"id": i["id"], "model": model.unwrap_or(""), "call": text(i, "call")}))?;
    let changed = || Error::reason(Category::Conflict, "aiaccounts.changed", "The account was changed just now. Try again");
    let key = t["secret"].as_str().map(|s| cx.secret(s)?.ok_or_else(changed)).transpose()?;
    let line = Line { net: cx.net()?, wire: Wire::named(text(&t, "wire")).ok_or_else(no_vendor)?, address: text(&t, "address"), key: key.as_deref(), tell: !shared, ways: &t["ways"] };
    if let Some(id) = given(i, "request") {
        return Ok(json!({"charged": line.charged(id).map(|d| d["total_cost"].clone())}));
    }
    if given(i, "call").is_some() {
        *sent = true;
        if (t["method"] == "SOCKET") != lines::named(i) {
            return Err(Error::reason(Category::NotFound, "aiaccounts.no_such_call", "The vendor of this account has no such call"));
        }
        if lines::named(i) {
            return lines::hold(cx, line.net, line.asks(&t), key.as_deref(), text(i, "who"), i);
        }
        return line.call(&t, i);
    }
    if model.is_none() {
        return Ok(json!({"models": line.models()?}));
    }
    let item = &i["item"];
    let op = if item.is_object() { cx.call_as_self("aiaccounts.follower.of", json!({"type": item["type"]}))?["op"].as_str().map(String::from) } else { None };
    let mut hear = |news: Value| {
        let mut news = news;
        news["item"] = item.clone();
        match cx.call_as_self(op.as_deref().unwrap_or(""), news) {
            Ok(a) => a["go_on"] == true,
            // nobody hears it any more, and every further word is paid for
            Err(e) => {
                cx.log(Level::Warn, "aiaccounts.follower_failed", json!({"reason": e.reason, "category": e.category}));
                false
            }
        }
    };
    // the service may tell one conversation from another, and learns nothing else of it
    let talk = if i["session"].is_object() { &i["session"] } else { item };
    let session = talk.is_object().then(|| nuah_kernel::lock::digest(talk).replace("sha256:", ""));
    let priced = |a: &mut Value| cost(a, &t["price"], t["ways"]["charges"] == true);
    *sent = true;
    let mut a = line.ask(i, session.as_deref(), if op.is_some() { Some(&mut hear) } else { None }).map_err(|mut e| {
        if e.params["answer"].is_object() {
            priced(&mut e.params["answer"]);
        }
        e
    })?;
    priced(&mut a);
    Ok(a)
}

/// What the service says it charged, else what its tokens cost by the prices written down, else nothing: a cost is never made up, and one
/// that nobody knows is not zero.
fn cost(a: &mut Value, p: &Value, charges: bool) {
    let charged = a.as_object_mut().and_then(|o| o.remove("charged")).and_then(|c| c.as_f64());
    // from a service that is not known to tell its charges, nothing may mean that it does not say
    if let Some(c) = charged.filter(|c| *c > 0.0 || charges) {
        a["cost"] = json!({"amount": c, "currency": "USD"});
        a["cost_from"] = json!("service");
        return;
    }
    let n = |k: &str| a["usage"][k].as_f64();
    let (Some(input), Some(output), Some(per_in), Some(per_out)) = (n("input"), n("output"), p["input"].as_f64(), p["output"].as_f64()) else { return };
    let (cached, written) = (n("cached").unwrap_or(0.0), n("cache_write").unwrap_or(0.0));
    // a cache whose price nobody gave is reckoned at the most services take for it
    let sum = (input - cached - written).max(0.0) * per_in + cached * p["cached"].as_f64().unwrap_or(per_in) + written * p["cache_write"].as_f64().unwrap_or(per_in * 1.25) + output * per_out;
    a["cost"] = json!({"amount": (sum * 1e3).round() / 1e9, "currency": p["currency"]});
    a["cost_from"] = json!("prices");
}

fn reach(cx: &Outbound, shared: bool, i: Value) -> Result<Value> {
    if shared {
        cx.call_as_self("aiaccounts.shared.run", i)
    } else {
        work(cx, false, &i)
    }
}

/// The most this question can cost, as far as anybody can know before it is asked.
fn most<'a>(t: &'a Value, q: &Value) -> Most<'a> {
    let p = &t["price"];
    let currency = text(p, "currency");
    if t["free"] == true {
        return Most::Free { currency };
    }
    let n = |k: &str| p[k].as_f64();
    let tokens = Wire::named(text(t, "wire")).and_then(|w| wires::most_tokens(w, q, t["context"].as_u64()));
    // a service that says in dollars what it took is not held to a price in other money
    let (Some(per_in), Some(per_out), Some((read, written))) = (n("input"), n("output"), tokens.filter(|_| currency == "USD" || t["ways"]["charges"] != true)) else { return Most::Unknown };
    // what is read may all go into the cache, which costs more
    let dearest = per_in.max(n("cached").unwrap_or(0.0)).max(n("cache_write").unwrap_or(per_in * 1.25));
    Most::UpTo { amount: (read as f64 * dearest + written as f64 * per_out) / 1e6, currency }
}

/// Keep the money for one question aside, or say why it may not be asked. The account is named as what it is spent on, a private one too:
/// Usage shows that to its own person only, and the limits show it to nobody.
fn keep_aside(cx: &Outbound, p: &Value, t: &Value, q: &Value) -> Result<Reserved> {
    let spend = Spend { source: "aiaccounts", what: text(p, "model"), times: 1, item: Some(("aiaccounts.account", text(p, "id"))), most: most(t, q) };
    nuah_spending::reserve(cx, spend).map_err(|s| match s {
        Stopped::Refused { reason, why } => Error::reason(Category::Denied, "aiaccounts.budget", "A budget stops this").with_params(json!({"reason": reason, "why": why})),
        Stopped::Unknown => nuah_spending::unknown("aiaccounts"),
    })
}

/// Say what became of the money, and answer the entry in Usage. Only the service's own refusal gives it back: an answer cut short, a lost
/// line and an end nobody knows may all have been paid for in full.
fn ended(cx: &Outbound, kept: Reserved, p: &Value, answer: &Result<Value>, tells: bool) -> Option<String> {
    let a = match answer {
        Ok(a) => a,
        Err(e) if e.params["outcome"] == "no" => {
            kept.nothing_spent(cx);
            return None;
        }
        // an answer without a word was paid for too
        Err(e) => &e.params["answer"],
    };
    let mut units = json!({"calls": 1});
    for (unit, k) in [("input_tokens", "input"), ("output_tokens", "output"), ("cached_tokens", "cached"), ("cache_write_tokens", "cache_write")] {
        if a["usage"][k].is_u64() {
            units[unit] = a["usage"][k].clone();
        }
    }
    // it was left before it said what it used, so what stands here is not all, and neither is a cost reckoned from it
    let partial = a["guess"].is_object();
    if partial {
        units["partial"] = json!(1);
    }
    let cost = a["cost"].is_object() && (!partial || a["cost_from"] == "service");
    let entry = kept.spent(cx, Used { units, cost: cost.then(|| a["cost"].clone()), ok: answer.is_ok(), shared: p["shared"] == true })?;
    if let (true, Some(request)) = (tells && !cost, given(a, "request")) {
        if let Err(e) = cx.call_as_self("aiaccounts.owed.keep", json!({"account": p["id"], "entry": entry, "request": request})) {
            cx.log(Level::Warn, "aiaccounts.not_asked_later", json!({"reason": e.reason, "category": e.category}));
        }
    }
    Some(entry)
}

/// Ask the service what earlier work of this person on this account cost in the end, and correct what was written down for it.
/// The one that was written down just now is left for the next time: its service was asked already. Says whether anything was corrected.
fn catch_up(cx: &Outbound, p: &Value, now: Option<&str>) -> bool {
    let mut corrected = false;
    let Ok(owed) = cx.call_as_self("aiaccounts.owed.list", json!({"account": p["id"]})) else { return corrected };
    for o in owed["owed"].as_array().into_iter().flatten().filter(|o| o["entry"].as_str() != now) {
        let Ok(told) = reach(cx, p["shared"] == true, json!({"id": p["id"], "request": o["request"]})) else { return corrected };
        if told["charged"].is_number() {
            corrected |= put_right(cx, o, &told["charged"]);
        }
    }
    corrected
}

/// Correct what was written down for a question by what the service says it cost, and remember that for who asked it.
fn put_right(cx: &Outbound, o: &Value, charged: &Value) -> bool {
    let done = match cx.call_as_self("usage.correct", json!({"id": o["entry"], "cost": {"amount": charged, "currency": "USD"}})) {
        Ok(_) => true,
        Err(e) => {
            cx.log(Level::Warn, "aiaccounts.not_corrected", json!({"reason": e.reason, "category": e.category}));
            false
        }
    };
    // also when it could not be corrected: asking again would change nothing
    let _ = cx.call_as_self("aiaccounts.owed.done", json!({"id": o["id"], "charged": charged}));
    done
}

/// What a question cost in the end, for who asked it or who looks after the account. Of work that is not theirs nothing is told, not even
/// that it was.
fn in_the_end(cx: &Outbound, i: &Value) -> Result<Value> {
    let p = cx.call("aiaccounts.cost.may", json!({"account": i["account"]}))?;
    let known = |n: &Value| Ok(json!({"known": true, "cost": {"amount": n, "currency": "USD"}}));
    let o = cx.call_as_self("aiaccounts.owed.of", json!({"account": i["account"], "request": i["request"], "any": p["any"]}))?;
    if o["charged"].is_number() {
        return known(&o["charged"]);
    }
    if p["any"] != true && !o["id"].is_string() {
        return Ok(json!({"known": false}));
    }
    let told = reach(cx, p["shared"] == true, json!({"id": i["account"], "request": i["request"]}))?;
    if !told["charged"].is_number() {
        return Ok(json!({"known": false}));
    }
    if o["id"].is_string() {
        put_right(cx, &o, &told["charged"]);
    }
    known(&told["charged"])
}

/// Remember to ask what this cost, once the service knows. Kept for a day.
fn owe(tx: &mut Tx, i: &Value) -> Result<Value> {
    let (person, now) = (tx.who().acting_for.clone().unwrap_or_default(), tx.now());
    for d in tx.query(OWED, &Query::new().lt("at", now - OWED_FOR).limit(100))?.items {
        tx.delete(OWED, &d.id)?;
    }
    let mut free = tx.count(OWED, &[])? < MOST_OWED;
    if !free {
        // one whose cost is known already only waits for somebody to ask
        if let Some(d) = tx.query(OWED, &Query::new().limit(MOST_OWED as usize))?.items.iter().filter(|d| d.body["charged"].is_number()).min_by_key(|d| d.body["at"].as_i64()) {
            free = tx.delete(OWED, &d.id)?;
        }
    }
    if free {
        tx.create(OWED, json!({"for": person, "account": i["account"], "entry": i["entry"], "request": i["request"], "at": now}))?;
    }
    Ok(json!({}))
}
fn owed(tx: &Tx, i: &Value) -> Result<Value> {
    let person = tx.who().acting_for.clone().unwrap_or_default();
    let some = tx.query(OWED, &Query::new().eq("account", text(i, "account")).eq("for", person.as_str()).limit(MOST_OWED as usize))?.items;
    Ok(json!({"owed": some.iter().filter(|d| d.body["charged"].is_null()).take(3).map(|d| json!({"id": d.id, "entry": d.body["entry"], "request": d.body["request"]})).collect::<Vec<_>>()}))
}

/// One question by the service's name for it: of the person this is done for, or of `any`.
fn owed_of(tx: &Tx, i: &Value) -> Result<Value> {
    let person = tx.who().acting_for.clone().unwrap_or_default();
    let some = tx.query(OWED, &Query::new().eq("account", text(i, "account")).limit(MOST_OWED as usize))?.items;
    let one = some.iter().find(|d| d.body["request"] == i["request"] && (i["any"] == true || d.body["for"] == person.as_str()));
    Ok(one.map_or(json!({}), |d| json!({"id": d.id, "entry": d.body["entry"], "charged": d.body["charged"]})))
}

/// Ask the service for its models with this address and key, which nobody has written down yet.
fn try_out(cx: &Outbound, p: &Value, key: Option<&str>) -> Result<Vec<Value>> {
    Line { net: cx.net()?, wire: Wire::named(text(p, "wire")).ok_or_else(no_vendor)?, address: text(p, "address"), key, tell: true, ways: &p["ways"] }.models()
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
        "aiaccounts.no_line": "This line is not open", "aiaccounts.line_taken": "A line with this name is open already",
        "aiaccounts.no_such_call": "The vendor of this account has no such call", "aiaccounts.hold_needed": "This call costs money, and none was kept aside for it",
        "aiaccounts.hold_refused": "The money kept aside does not stand for this call: it has ended, was used, or is for another person or account",
        "aiaccounts.two_vendors": "Two plugins describe a vendor of this name", "aiaccounts.bad_address": "The address is not a safe one to send a key to", "aiaccounts.key_needed": "A new address needs the key again",
        "aiaccounts.confirm": "The vendor asks for something to be confirmed first", "aiaccounts.other_vendor": "The address belongs to another vendor", "aiaccounts.too_large": "The question is too large to send",
        "aiaccounts.nobody": "A private account can only be brought while its owner is there", "aiaccounts.no_permit": "Only a mover an operator allowed can bring accounts here",
        "aiaccounts.too_many": "There are too many accounts already", "aiaccounts.changed": "The account was changed just now", "aiaccounts.budget": "A budget stops this", "aiaccounts.budget_unknown": "The spending limits could not be checked",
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
            "properties": {"input": {"type": "number", "minimum": 0}, "output": {"type": "number", "minimum": 0},
                "cached": {"type": "number", "minimum": 0, "description": "What was read from the cache"}, "cache_write": {"type": "number", "minimum": 0, "description": "What was put in the cache"}, "currency": {"type": "string", "minLength": 3, "maxLength": 3}}});
        let model = json!({"type": "object", "required": ["model"], "additionalProperties": false, "properties": {"vision": {"type": "boolean", "description": "It reads pictures"},
            "expires": {"type": "string", "maxLength": 10, "description": "The day the service takes it away"}, "audience": {"type": "string", "enum": ["everyone", "managers"], "description": "On a shared account: who may use it. Left out, everyone"},
            "model": {"type": "string", "minLength": 1, "maxLength": 200}, "name": word(200),
            "context": {"type": "integer", "minimum": 1, "maximum": 100_000_000}, "price": price, "free": {"type": "boolean", "description": "Its price of nothing is meant, as the service says itself; without this it is taken as not known"}}});
        let models = json!({"type": "array", "maxItems": 2000, "items": model});
        let chosen = json!({"type": "array", "maxItems": 100, "items": model});
        let brought = chosen.clone();
        let item = json!({"type": "object", "required": ["type", "id"], "additionalProperties": false, "properties": {"type": {"type": "string", "minLength": 1, "maxLength": 100}, "id": {"type": "string", "minLength": 1, "maxLength": 200}}});
        let called = |more: Value| {
            let mut c = json!({"type": "object", "required": ["id", "name", "arguments"], "additionalProperties": false, "properties": {"id": {"type": "string", "maxLength": 200}, "name": {"type": "string", "maxLength": 200}, "arguments": {"type": "object"}}});
            for (k, v) in more.as_object().into_iter().flatten() {
                c["properties"][k] = v.clone();
            }
            c
        };
        let state = json!({"type": "object", "description": "What the model thought, in its service's own form. Give it back unchanged with the message it came with; nobody else can read it"});
        let piece = json!({"type": "object", "required": ["type"], "additionalProperties": false, "properties": {"type": {"type": "string", "enum": ["text", "image"]}, "text": word(2_000_000),
            "mime": {"type": "string", "enum": ["image/png", "image/jpeg", "image/gif", "image/webp"]}, "data": {"type": "string", "maxLength": 14_000_000, "description": "The picture in base64"}}});
        let messages = json!({"type": "array", "minItems": 1, "maxItems": 1000, "items": {"type": "object", "required": ["role", "content"], "additionalProperties": false,
            "properties": {"role": {"type": "string", "enum": ["system", "user", "assistant", "tool"]},
                "content": {"type": ["string", "array"], "maxLength": 2_000_000, "maxItems": 100, "items": piece, "description": "Words, or for a user pieces: {type: text, text} and {type: image, mime, data}"},
                "tool_calls": {"type": "array", "maxItems": 200, "items": called(json!({"invalid": {"type": "boolean"}}))}, "tool_call_id": {"type": "string", "maxLength": 200, "description": "The call a `tool` message answers"}, "state": state,
                "lasting": {"type": "boolean", "description": "The last message that will be sent again as it is; what follows is only for this question"}}}});
        let tools = json!({"type": "array", "maxItems": 200, "items": {"type": "object", "required": ["name", "description", "schema"], "additionalProperties": false,
            "properties": {"name": {"type": "string", "minLength": 1, "maxLength": 200}, "description": word(20_000), "schema": {"type": "object"}}}});
        let max = json!({"type": "integer", "minimum": 1, "maximum": 1_000_000, "description": "The most tokens the answer may have"});
        let thinking = json!({"type": "string", "maxLength": 40, "description": "How hard to think, as way:level: effort:high, adaptive:medium, level:low or budget:4096. A way the vendor does not have is left out"});
        let cache = json!({"type": "boolean", "description": "Have the service keep what was said until now, so the next question costs less"});
        let mut item = item;
        item["description"] = json!("What this is for, a thing of the caller's own. Its follower, if there is one, hears the answer while it is written");
        let mut session = item.clone();
        session["description"] = json!("The thing several questions belong to, such as one conversation, so the service takes them for one session. Only a digest leaves. Left out, `item` is taken");
        let confirmed = json!({"type": "boolean", "description": "The person confirmed what the vendor asks for"});
        let mut secret = word(500);
        secret["x-secret"] = json!(true);
        let way = json!({"type": "string", "maxLength": 40, "description": "The header the key goes in: one of the `options` of the vendor's field of this name"});
        let fields = json!({"type": "object", "additionalProperties": false, "properties": {"address": word(300), "key": secret, "key_in": way, "confirmed": confirmed}});
        let tokens = json!({"type": "integer"});
        let answer = json!({"type": "object", "required": ["text", "usage"], "properties": {"text": {"type": "string"},
            "tool_calls": {"type": "array", "description": "Never run one marked `invalid`: it did not come whole", "items": called(json!({"invalid": {"type": "boolean"}}))},
            "thoughts": {"type": "string", "description": "What the model tells of its thinking"}, "state": state,
            "cut": {"type": "boolean", "description": "The answer is not whole"}, "cut_by": {"type": "string", "enum": ["stop", "lost", "size", "filter"], "description": "Why: who followed it stopped it, the line broke, it grew too large, or the service held the rest back. Left out, it stopped at its limit"},
            "usage": {"type": "object", "description": "In tokens; what the service did not say is left out. `input` holds what came from the cache and went into it", "properties": {"input": tokens, "output": tokens, "cached": tokens, "cache_write": tokens}},
            "guess": {"type": "object", "description": "About how many tokens it was, when the service was left before it said", "properties": {"input": tokens, "output": tokens}},
            "cost": {"type": "object", "required": ["amount", "currency"], "description": "Left out when nobody knows it", "properties": {"amount": {"type": "number"}, "currency": {"type": "string"}}},
            "cost_from": {"type": "string", "enum": ["service", "prices"], "description": "The service's own word, or reckoned from the prices written down"},
            "provider": {"type": "string", "description": "Who gave the answer, where the service passes questions on and says to whom"},
            "list_cost": {"type": "object", "required": ["amount", "currency"], "description": "What it would have cost at list price, where a plan says so. It is not what was paid", "properties": {"amount": {"type": "number"}, "currency": {"type": "string"}}},
            "request": {"type": "string", "description": "The service's own name for this work"}, "used": {"type": "string", "description": "The record in Usage, when `item` was given"}}});
        let only_id = json!({"type": "object", "required": ["id"], "additionalProperties": false, "properties": {"id": id}});
        let listed = json!({"type": "object", "required": ["models"], "properties": {"models": models}});
        let connected = json!({"type": "object", "required": ["id"], "properties": {"id": id, "models": models}});
        let done = json!({"type": "object"});
        let why = reasons();
        let op = |kind: &str, permission: &str, description: &str, input: &Value, output: &Value| json!({"kind": kind, "permission": permission, "description": description, "input": input, "output": output, "reasons": why});
        // the permission depends on whose account it is, which only the handler can know
        let by_account = |kind: &str, description: &str, input: &Value, output: &Value| json!({"kind": kind, "signed_in": true, "description": description, "input": input, "output": output, "reasons": why});
        // a guard may look at which model is asked and refuse; the words are not its business
        let mut ask = op("outbound", "aiaccounts.use", "Ask a model and wait for the whole answer. `model` is a `key` of the list. Asking again asks twice, and may be charged twice. An error whose `outcome` is `yes` or `unknown` may have been paid for, and `used` names its record in Usage", &json!({"type": "object", "required": ["model", "messages"], "additionalProperties": false,
            "properties": {"model": word(300), "messages": messages, "max": max, "tools": tools, "thinking": thinking, "cache": cache, "item": item, "session": session}}), &answer);
        ask["hooks"] = json!({"before": {"reads": ["model", "max"], "veto": true}});
        let keep = json!({"type": "object", "additionalProperties": false, "properties": {"id": id, "vendor": word(40), "title": word(80), "address": word(300), "key": secret, "key_in": way, "confirmed": confirmed}});
        let bring = |more: Value| {
            let mut b = json!({"type": "object", "required": ["id", "vendor", "models"], "additionalProperties": false, "properties": {"id": id, "vendor": word(40), "title": word(80), "address": word(300), "key": secret, "key_in": way, "on": {"type": "boolean"}, "confirmed": confirmed, "models": brought}});
            if let Some(permit) = more.as_str() {
                b["properties"][permit] = id.clone();
                b["required"] = json!(["id", "vendor", "models", permit]);
            }
            b
        };
        let brought = json!({"type": "object", "required": ["id", "new"], "properties": {"id": id, "new": {"type": "boolean", "description": "False when it was here already and stayed as it was"}}});
        let aim = json!({"type": "object", "required": ["id"], "additionalProperties": false, "properties": {"id": id, "model": word(200), "call": word(40)}});
        let aimed = json!({"type": "object", "required": ["address", "wire"]});
        let mut imports = nuah_spending::imports();
        imports["usage"]["operations"] = json!(["usage.record", "usage.correct"]);
        // apart from the others, so limits that do not have it yet stop paid calls and not every question
        imports["holds"] = json!({"plugin": "@nuah/budgets", "version": ">=0.1.0, <2.0.0", "operations": ["budgets.claim"], "optional": true});
        let limits = |more: Value| {
            let mut p = json!({"call": {"type": "string", "minLength": 1, "maxLength": 40, "description": "A name the vendor declared"}, "body": {"type": "object", "description": "In the service's own words. Only for a call that sends something"},
                "max_bytes": {"type": "integer", "minimum": 1, "maximum": wires::MOST_CALLED, "description": "The largest answer to take. Left out, 8 MiB"}, "timeout_ms": {"type": "integer", "minimum": 1, "maximum": wires::PATIENCE_CALLED, "description": "Left out, two minutes"},
                "raw": {"type": "boolean", "description": "A good answer that is not JSON, such as a sound, comes in base64 in `data` with its type in `mime`. Left out, it is no answer"}});
            for (k, v) in more.as_object().into_iter().flatten() {
                p[k] = v.clone();
            }
            p
        };
        let line_name = json!({"type": "string", "minLength": 8, "maxLength": 80, "description": "A name you make up. Nobody else can use your line"});
        let line_params = json!({"type": "object", "maxProperties": 10, "additionalProperties": word(300), "description": "What goes behind the address, such as the model"});
        let line_messages = json!({"type": "array", "maxItems": 200, "description": "Sent in this order", "items": {"type": "object", "additionalProperties": false, "properties": {"text": {"type": "string"}, "data": {"type": "string", "description": "Bytes, in base64"}}}});
        let line_remember = json!({"type": "array", "maxItems": 5, "items": word(80), "description": "Pieces of text: the last message with each is in `last` of the answer, such as the one that says what it cost"});
        let answered = json!({"type": "object", "required": ["status", "body", "headers"], "properties": {"status": {"type": "integer"}, "body": {"description": "The JSON as it came, null when a refusal was in another form"}, "headers": {"type": "object", "properties": {"retry-after": {"type": "string"}}},
            "mime": {"type": "string"}, "data": {"type": "string", "description": "In base64, only with `raw` and only when the answer was not JSON"}}});
        serde_json::from_value(json!({
            "id": ID, "version": "0.1.3", "name": "AI accounts", "namespaces": ["aiaccounts"],
            "description": "Accounts with AI services: your own, or shared by an administrator. Any product can ask a model through them without ever seeing a key",
            "requires": {"capabilities": ["net", "secrets", "emit", "call:aiaccounts.follower"], "optional": ["call:aiaccounts.follower"], "ports": ["secrets", "net"], "extension_points": ["aiaccounts.vendor@^1", "aiaccounts.follower@^1"]},
            "imports": imports,
            "defines": {"extension_points": {
                "aiaccounts.follower": {"policy": "many", "version": "1.0.0", "input": {"type": "object"},
                    "description": "A plugin that shows answers while they are written. `types` are its own things a question can be for; `op`, its own too and named under `operations`, takes {item, text, tool?} and answers {go_on}: `text` is what was written since, `tool` {name, input, bytes} a call that is being written. It is asked about every second, also while the service is silent, and anything but `go_on: true` closes the line. It is called by AI accounts as itself, so its permission should be held by `plugin:@nuah/ai-accounts` alone; the person who asked is the one it acts for, and whether the thing is theirs is for `op` to check",
                    "data": {"type": "object", "required": ["types", "op"], "additionalProperties": false, "properties": {"types": {"type": "array", "minItems": 1, "maxItems": 20, "items": word(100)}, "op": word(100)}}},
                "aiaccounts.vendor": {"policy": "many", "version": "1.7.0", "input": {"type": "object"},
                "description": "A service accounts can be made with, described by data alone. `wire` is the format it speaks. `address` is where it is; with a field `address` the person may give another. A field `key` is the secret. A field `confirmed` is something the person must confirm before a question is sent, and no other vendor may then be used for its addresses. A field `key_in` of the kind `choice` lets the person say in which header the key goes, the first of its `options` when they say nothing. `calls` are what products may reach beside questions, each by its name with aiaccounts.call",
                "data": {"type": "object", "required": ["id", "title", "wire", "fields"], "additionalProperties": false, "properties": {
                    "id": {"type": "string", "minLength": 1, "maxLength": 40}, "title": {"type": "string", "minLength": 1, "maxLength": 80}, "description": word(300), "wire": {"type": "string", "enum": wires::NAMES}, "address": word(300),
                    "also": {"type": "array", "maxItems": 10, "items": word(300), "description": "Other addresses of the same service"},
                    "key_in": {"type": "string", "enum": ["authorization", "x-api-key", "x-goog-api-key"], "description": "The header the key goes in, when it is not the usual one of the format"},
                    "max_as": {"type": "string", "enum": ["max_tokens", "max_completion_tokens"], "description": "What the `openai` format calls the most tokens an answer may have. Left out, max_completion_tokens at https://api.openai.com and max_tokens anywhere else"},
                    "charges": {"type": "boolean", "description": "It says in dollars what an answer cost, also when that is nothing"}, "charge_path": {"type": "string", "maxLength": 100, "description": "Where to ask what one answer cost; its name is put behind"},
                    "calls": {"type": "array", "maxItems": 20, "items": {"type": "object", "required": ["name", "method", "path", "paid"], "additionalProperties": false, "properties": {
                        "name": {"type": "string", "minLength": 1, "maxLength": 40}, "method": {"type": "string", "enum": ["GET", "POST", "SOCKET"], "description": "`SOCKET` is a line that stays open, for `aiaccounts.line`"}, "path": {"type": "string", "minLength": 2, "maxLength": 100, "description": "Below the address, such as /images: letters, digits, - _ . and slashes"},
                        "paid": {"type": "boolean", "description": "Whether it can cost money. It then goes only on money that was kept aside"},
                        "protocol": {"type": "string", "minLength": 1, "maxLength": 80, "description": "Only for a `SOCKET`: the subprotocol to ask for"},
                        "at": {"type": "string", "enum": ["address", "server"], "description": "Where the path starts. Left out, at the address. `server` is the root of the same server, and only for accounts at the vendor's own `address`"}}}},
                    "cache_marks": {"type": "array", "maxItems": 20, "items": word(80), "description": "How the names of models begin that keep only what is marked"},
                    "cache_for": {"type": "integer", "minimum": 1, "maximum": 86400, "description": "For how many seconds after its last use the service keeps what was said. Left out, 1800; a model that keeps only what is marked keeps it for 300"}, "session_header": {"type": "string", "maxLength": 80, "description": "The header that tells one conversation from another"},
                    "fields": {"type": "array", "maxItems": 4, "items": {"type": "object", "required": ["key", "title", "kind", "required"], "additionalProperties": false, "properties": {
                        "key": {"type": "string", "enum": ["address", "key", "key_in", "confirmed"]}, "title": word(80), "kind": {"type": "string", "enum": ["text", "secret", "confirm", "choice"]}, "required": {"type": "boolean"}, "hint": word(300),
                        "options": {"type": "array", "minItems": 1, "maxItems": 3, "items": {"type": "object", "required": ["value", "title"], "additionalProperties": false, "properties": {"value": {"type": "string", "enum": ["authorization", "x-api-key", "x-goog-api-key"]}, "title": word(80)}}}}}}}}}}},
            "provides": [{"extension_point": POINT, "data": {"id": "compatible", "title": "Any compatible service", "wire": "openai", "description": "Any service or model server that speaks the common chat format",
                "fields": [{"key": "address", "title": "Address", "kind": "text", "required": true, "hint": "For example https://api.example.com/v1"},
                    {"key": "key", "title": "Key", "kind": "secret", "required": false, "hint": "Kept sealed and never shown again"}]}}],
            "permissions": {
                "aiaccounts.use": {"description": "Ask the models you are offered, and keep accounts of your own", "default": ["admin", "member"]},
                "aiaccounts.call": {"description": "Make the calls the vendor declared on shared accounts, such as pictures or what is left of a plan, and read what the service answers in full. Your own accounts do not need it", "default": []},
                "aiaccounts.manage": {"description": "Look after the accounts everyone shares, and point an account at a server on this machine", "default": ["admin"]},
                "aiaccounts.import": {"description": "Bring accounts that were kept elsewhere (give it only to the plugin that moves them, and only while it does)", "default": []},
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
                "aiaccounts.cost": op("outbound", "aiaccounts.use", "What one question cost in the end, by the `request` of its answer, where the service tells that afterwards. For a question of yours, within a day, or any on an account you look after. Not known yet, not yours and never asked answer the same. It also corrects the record in Usage", &json!({"type": "object", "required": ["account", "request"], "additionalProperties": false, "properties": {"account": id, "request": word(200)}}),
                    &json!({"type": "object", "required": ["known"], "properties": {"known": {"type": "boolean"}, "cost": {"type": "object", "required": ["amount", "currency"], "properties": {"amount": {"type": "number"}, "currency": {"type": "string"}}}}})),
                "aiaccounts.cost.may": op("query", "aiaccounts.use", "Whether you may ask what work on an account cost, and whether of any (used by cost)", &json!({"type": "object", "required": ["account"], "additionalProperties": false, "properties": {"account": id}}), &json!({"type": "object", "required": ["shared", "any"]})),
                "aiaccounts.owed.of": op("query", "aiaccounts.self", "One piece of work whose cost was not known when it ended", &json!({"type": "object", "required": ["account", "request"], "additionalProperties": false, "properties": {"account": id, "request": word(200), "any": {"type": "boolean"}}}), &done),
                "aiaccounts.call": by_account("outbound", "Make one of the calls the vendor of an account declared, with the key of the account. Your own account needs the permission aiaccounts.use, a shared one aiaccounts.call; without it a shared one answers as if it were not there. A plugin that calls as itself reaches shared ones only. Answers what the service said, a refusal too. A paid one needs `hold`, the id of what you kept aside with budgets.reserve for this person, naming the account as its `item`; it carries one call. This writes nothing in Usage: whoever kept the money aside settles it. An error whose `outcome` is `no` cost nothing; one that is `unknown` may have been paid for. Calling again calls twice",
                    &json!({"type": "object", "required": ["account", "call"], "additionalProperties": false, "properties": limits(json!({"account": id, "hold": word(100)}))}), &answered),
                "aiaccounts.line": by_account("outbound", "Open a line the vendor of an account declared as a `SOCKET`, with the key of the account, and hold it: this call ends when the line does. Meanwhile `aiaccounts.line.send` and `aiaccounts.line.next` use it by the name you give it here. The rights are those of `aiaccounts.call`. A line nobody takes anything from ends by itself",
                    &json!({"type": "object", "required": ["account", "call", "line"], "additionalProperties": false, "properties": {"account": id, "call": word(40), "line": line_name, "params": line_params, "messages": line_messages, "remember": line_remember, "hold": word(100)}}),
                    &json!({"type": "object", "required": ["opened", "ended"], "properties": {"opened": {"type": "boolean"}, "ended": {"type": "string", "description": "refused, closed (by the service), enough (you said so), left (nobody took anything), too_long, too_much, or broken"}, "status": {"type": "integer"}, "ms": {"type": "integer"}, "reason": {"type": "string"}, "last": {"type": "object"}}})),
                "aiaccounts.line.send": by_account("outbound", "Send on a line you hold. `enough` ends it after this. `begin` waits for a line that is being opened", &json!({"type": "object", "required": ["line"], "additionalProperties": false, "properties": {"line": line_name, "begin": {"type": "boolean"}, "enough": {"type": "boolean"},
                    "messages": line_messages}}), &json!({"type": "object", "required": ["sent"]})),
                "aiaccounts.line.next": by_account("outbound", "What came on a line you hold, or wait for it", &json!({"type": "object", "required": ["line"], "additionalProperties": false, "properties": {"line": line_name, "begin": {"type": "boolean"}, "wait_ms": {"type": "integer", "minimum": 0, "maximum": 20000}}}),
                    &json!({"type": "object", "required": ["messages", "open"], "properties": {"messages": {"type": "array", "items": {"type": "object"}}, "open": {"type": "boolean"}, "ended": {"type": "object"}}})),
                "aiaccounts.call.may": by_account("query", "Whether you may make a call, and whether it costs money (used by call, and asks for the same permissions)", &json!({"type": "object", "required": ["account", "call"], "additionalProperties": false, "properties": {"account": id, "call": word(40), "body": {"type": "object"}}}), &json!({"type": "object", "required": ["shared", "paid"]})),
                "aiaccounts.import": op("outbound", "aiaccounts.import", "Bring a shared account that was kept elsewhere, under its own id. The service is not asked. One that is here already stays as it is", &bring(Value::Null), &brought),
                "aiaccounts.import.permit": op("command", "aiaccounts.import", "Let the person you work for bring one private account of theirs, once and within five minutes, with `aiaccounts.mine.import`", &json!({"type": "object", "additionalProperties": false}), &json!({"type": "object", "required": ["permit"], "properties": {"permit": id}})),
                "aiaccounts.mine.import": op("command", "aiaccounts.use", "Bring your own account that was kept elsewhere, with a permit from its mover", &bring(json!("permit")), &brought),
                "aiaccounts.shared.import": op("command", "aiaccounts.self", "Write a shared account down that was kept elsewhere", &bring(Value::Null), &brought),
                "aiaccounts.follower.of": op("query", "aiaccounts.self", "Who follows answers for a type of thing", &json!({"type": "object", "required": ["type"], "additionalProperties": false, "properties": {"type": word(100)}}), &json!({"type": "object"})),
                "aiaccounts.pick": op("query", "aiaccounts.use", "Whether you may use a model now, and whose account it is (used by ask)", &json!({"type": "object", "required": ["model"], "additionalProperties": false, "properties": {"model": word(300)}}), &json!({"type": "object", "required": ["id", "shared", "model"]})),
                "aiaccounts.prepare": op("query", "aiaccounts.use", "Whether you may make or change an account like this, and where its key would go (used before anything is sent)", &json!({"type": "object", "additionalProperties": false,
                    "properties": {"id": id, "vendor": word(40), "shared": {"type": "boolean"}, "address": word(300), "has_key": {"type": "boolean"}, "key_in": way, "confirmed": confirmed}}), &json!({"type": "object", "required": ["shared"]})),
                "aiaccounts.mine.keep": op("command", "aiaccounts.use", "Write your own account down (used once the service has accepted it)", &keep, &connected),
                "aiaccounts.mine.forget": op("command", "aiaccounts.use", "Forget your own account and its key", &only_id, &done),
                "aiaccounts.mine.target": op("query", "aiaccounts.use", "Where a call on your own account goes", &aim, &aimed),
                "aiaccounts.shared.keep": op("command", "aiaccounts.self", "Write a shared account down", &keep, &connected),
                "aiaccounts.shared.forget": op("command", "aiaccounts.self", "Forget a shared account and its key", &only_id, &done),
                "aiaccounts.shared.target": op("query", "aiaccounts.self", "Where a call on a shared account goes", &aim, &aimed),
                "aiaccounts.shared.run": op("outbound", "aiaccounts.self", "Make a call with a shared key", &json!({"type": "object", "required": ["id"], "additionalProperties": false,
                    "properties": limits(json!({"id": id, "line": line_name, "params": {"type": ["object", "null"]}, "first": {"type": ["array", "null"]}, "remember": {"type": ["array", "null"]}, "who": word(200), "model": word(200), "messages": messages, "max": max, "tools": tools, "thinking": thinking, "cache": cache, "item": item, "session": session, "request": word(200)}))}), &done),
                "aiaccounts.owed.keep": op("command", "aiaccounts.self", "Remember to ask what one piece of work cost", &json!({"type": "object", "required": ["account", "entry", "request"], "additionalProperties": false, "properties": {"account": id, "entry": word(200), "request": word(200)}}), &done),
                "aiaccounts.owed.list": op("query", "aiaccounts.self", "The work of one person on one account whose cost is not known yet", &json!({"type": "object", "required": ["account"], "additionalProperties": false, "properties": {"account": id}}), &json!({"type": "object", "required": ["owed"]})),
                "aiaccounts.owed.done": op("command", "aiaccounts.self", "Its cost is known now", &json!({"type": "object", "required": ["id", "charged"], "additionalProperties": false, "properties": {"id": id, "charged": {"type": "number", "minimum": 0}}}), &done)
            }
        }))
        .expect("a valid manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.provide(POINT, |_, _| Ok(json!({})));
        b.op("aiaccounts.follower.of", |tx, i| follower(tx, text(&i, "type")));
        b.op("aiaccounts.import.permit", |tx, _| permit(tx));
        b.op("aiaccounts.mine.import", |tx, i| {
            permitted(tx, text(&i, "permit"))?;
            bring(tx, false, &i)
        });
        b.op("aiaccounts.shared.import", |tx, i| bring(tx, true, &i));
        b.outbound("aiaccounts.import", |cx, i| cx.call_as_self("aiaccounts.shared.import", i));
        b.op("aiaccounts.kinds", |tx, _| {
            let mut all = installed(tx)?;
            for v in &mut all {
                if let Some(o) = v.as_object_mut() {
                    if let Some(calls) = o.get_mut("calls").and_then(Value::as_array_mut) {
                        *calls = calls.iter().map(|c| json!({"name": c["name"], "paid": c["paid"]})).collect();
                    }
                    o.retain(|k, _| !WAYS.contains(&k.as_str()) && k != "wire" && k != "also");
                }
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
            let managers = switched_on(&d.body, model).ok_or_else(not_offered)?["audience"] == "managers";
            if vendor_of(tx, &d.body)?.is_none() || (shared && managers && !tx.holds(MANAGE)?) {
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
            if let (Some((_, d)), true) = (&old, given(&i, "key_in").is_some()) {
                let v = vendor_of(tx, &d.body)?.ok_or_else(no_vendor)?;
                key_in(&v, &i)?;
            }
            // only the right to, for work that changes neither key nor address
            if old.is_some() && given(&i, "address").is_none() && i["has_key"] != true {
                return Ok(json!({"shared": shared}));
            }
            let (v, address) = settle(tx, shared, old.as_ref().map(|(_, d)| &d.body), &i, i["has_key"] == true)?;
            if i["has_key"] == true && asks_for(&v, "confirmed").is_some() && i["confirmed"] != true {
                return Err(not_confirmed());
            }
            let chosen = key_in(&v, &i)?.map_or_else(|| old.as_ref().map_or(Value::Null, |(_, d)| d.body["key_in"].clone()), |w| json!(w));
            let mut ways = v.clone();
            ways["key_in"] = header_of(&v, &chosen);
            Ok(json!({"shared": shared, "address": address, "wire": v["wire"], "ways": ways}))
        });
        b.outbound("aiaccounts.connect", |cx, i| {
            let (f, key) = (&i["fields"], given(&i["fields"], "key"));
            let asked = json!({"vendor": i["vendor"], "shared": i["shared"] == true, "address": text(f, "address"), "has_key": key.is_some(), "key_in": text(f, "key_in"), "confirmed": f["confirmed"] == true});
            let p = cx.call("aiaccounts.prepare", asked.clone())?;
            let models = try_out(cx, &p, key)?;
            let kept = save(cx, p["shared"] == true, &asked, json!({"vendor": i["vendor"], "title": text(&i, "title"), "address": p["address"], "key": key.unwrap_or(""), "key_in": text(f, "key_in"), "confirmed": f["confirmed"] == true}))?;
            Ok(json!({"id": kept["id"], "models": models}))
        });
        b.outbound("aiaccounts.update", |cx, i| {
            let (f, key) = (&i["fields"], given(&i["fields"], "key"));
            let asked = json!({"id": i["id"], "address": text(f, "address"), "has_key": key.is_some(), "key_in": text(f, "key_in"), "confirmed": f["confirmed"] == true});
            let p = cx.call("aiaccounts.prepare", asked.clone())?;
            let mut keep = json!({"id": i["id"], "title": text(&i, "title"), "key_in": text(f, "key_in"), "confirmed": f["confirmed"] == true});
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
            wires::check(&i)?;
            let p = cx.call("aiaccounts.pick", json!({"model": i["model"]}))?;
            let (shared, aim) = (p["shared"] == true, json!({"id": p["id"], "model": p["model"]}));
            let t = if shared { cx.call_as_self("aiaccounts.shared.target", aim)? } else { cx.call("aiaccounts.mine.target", aim)? };
            // with a way to ask later what earlier work cost
            let tells = t["ways"]["charge_path"].is_string() && cx.provider("usage").is_some();
            let kept = match keep_aside(cx, &p, &t, &i) {
                // an estimate may be what fills the limit, and only asking the service puts it right
                Err(e) if tells && e.reason.as_deref() == Some("aiaccounts.budget") && catch_up(cx, &p, None) => keep_aside(cx, &p, &t, &i)?,
                kept => kept?,
            };
            let mut run = i.clone();
            run["id"] = p["id"].clone();
            run["model"] = p["model"].clone();
            let mut a = reach(cx, shared, run);
            let used = ended(cx, kept, &p, &a, tells);
            if tells {
                catch_up(cx, &p, used.as_deref());
            }
            match &mut a {
                Ok(a) if i["item"].is_object() && used.is_some() => a["used"] = json!(used),
                Err(e) if e.params.is_object() => {
                    e.params.as_object_mut().map(|o| o.remove("answer"));
                    if used.is_some() {
                        e.params["used"] = json!(used);
                    }
                }
                _ => {}
            }
            a
        });
        b.op("aiaccounts.call.may", |tx, i| may_call(tx, &i));
        b.outbound("aiaccounts.call", |cx, i| {
            let mut asked = json!({"account": i["account"], "call": i["call"]});
            let mut run = json!({"id": i["account"], "call": i["call"]});
            for k in ["body", "max_bytes", "timeout_ms", "raw"] {
                if !i[k].is_null() {
                    run[k] = i[k].clone();
                }
            }
            if i["body"].is_object() {
                asked["body"] = json!({});
            }
            let p = cx.call("aiaccounts.call.may", asked)?;
            if p["paid"] == true {
                on_hold(cx, &i)?;
            }
            reach(cx, p["shared"] == true, run)
        });
        b.outbound("aiaccounts.line", |cx, i| {
            let p = cx.call("aiaccounts.call.may", json!({"account": i["account"], "call": i["call"]}))?;
            if p["paid"] == true {
                on_hold(cx, &i)?;
            }
            // a shared key is opened by this plugin as itself, and the line is still that of whoever asked
            let run = json!({"id": i["account"], "call": i["call"], "line": i["line"], "params": i["params"], "first": i["messages"], "remember": i["remember"], "who": cx.who().subject});
            reach(cx, p["shared"] == true, run)
        });
        b.outbound("aiaccounts.line.send", |cx, i| lines::send(cx, &i));
        b.outbound("aiaccounts.line.next", |cx, i| lines::next(cx, &i));
        b.op("aiaccounts.owed.keep", |tx, i| owe(tx, &i));
        b.op("aiaccounts.owed.list", |tx, i| owed(tx, &i));
        b.op("aiaccounts.owed.of", |tx, i| owed_of(tx, &i));
        b.op("aiaccounts.owed.done", |tx, i| {
            let Some(mut d) = tx.get(OWED, text(&i, "id"))? else { return Ok(json!({"done": false})) };
            d.body["charged"] = i["charged"].clone();
            tx.put(OWED, &d.id, d.body, Expect::Any)?;
            Ok(json!({"done": true}))
        });
        b.op("aiaccounts.cost.may", |tx, i| {
            let (shared, d) = find(tx, text(&i, "account"))?;
            let manages = tx.holds(MANAGE)?;
            if shared && d.body["on"] != true && !manages {
                return Err(gone());
            }
            Ok(json!({"shared": shared, "any": !shared || manages}))
        });
        b.outbound("aiaccounts.cost", |cx, i| in_the_end(cx, &i));
        b.op("aiaccounts.mine.keep", |tx, i| keep(tx, false, &i));
        b.op("aiaccounts.shared.keep", |tx, i| keep(tx, true, &i));
        b.op("aiaccounts.mine.forget", |tx, i| forget(tx, false, text(&i, "id")));
        b.op("aiaccounts.shared.forget", |tx, i| forget(tx, true, text(&i, "id")));
        b.op("aiaccounts.mine.target", |tx, i| target(tx, false, &i));
        b.op("aiaccounts.shared.target", |tx, i| target(tx, true, &i));
        b.outbound("aiaccounts.shared.run", |cx, i| work(cx, true, &i));
    }
}
