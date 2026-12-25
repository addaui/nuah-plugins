// SPDX-License-Identifier: Apache-2.0
//! Any item shown by link to people who do not use the app. A **link** says what is shown, to whom (anyone, anyone with a PIN, anyone
//! signed in, named people) and which version: **live**, or **pinned** to a **release**, a copy made by "publish". Reading only.
//!
//! This plugin knows no item. Who may share one, `@nuah/access` says: about the person asking, and at every opening about whoever made the
//! link, so a link never outlives the right it was made with. Whoever keeps the item answers the point `sharing.item`: what a reader sees
//! of it, and what a link to it stands on. An item that was deleted is not a right that was lost: a release of it stays.

#![recursion_limit = "256"]

use argon2::password_hash::{rand_core::{OsRng, RngCore}, PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use nuah_kernel::*;
use parking_lot::Mutex;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

pub const LINKS: &str = "sharing.links";
pub const RELEASES: &str = "sharing.releases";
pub const SNAPS: &str = "sharing.snapshots";
/// One document, `exposure`: an administrator allowed sharing from an instance with no sign-in.
pub const CONFIG: &str = "sharing.config";
const EXPOSURE: &str = "exposure";
const POINT: &str = "sharing.item";

/// Parts one link may show, and releases kept per link.
const MAX_PARTS: usize = 2000;
const KEEP_RELEASES: i64 = 20;
const AUDIENCES: [&str; 4] = ["anyone", "pin", "accounts", "people"];
/// Names an address of an instance is likely to need for itself.
const RESERVED: [&str; 18] = ["www", "app", "api", "admin", "console", "share", "mail", "static", "assets", "files", "faces", "link", "pulse", "docs", "help", "status", "blog", "web"];

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

/// A kind is a word, a dot and a word, and never holds what parts it from the id in a key.
fn key(on: &Value) -> Result<String> {
    let kind = text(on, "type");
    let ok = kind.split_once('.').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty()) && !kind.contains(':') && !text(on, "id").is_empty();
    ok.then(|| format!("{kind}:{}", text(on, "id"))).ok_or_else(|| Error::invalid("on", "names the kind of an item as plugin.kind"))
}

fn item_of(link: &Doc) -> Value {
    let (kind, id) = text(&link.body, "on").split_once(':').unwrap_or_default();
    json!({"type": kind, "id": id})
}

fn all(tx: &Tx, collection: &str, q: Query) -> Result<Vec<Doc>> {
    let (mut out, mut from) = (vec![], 0);
    loop {
        let page = tx.query(collection, &q.clone().limit(1000).offset(from))?;
        out.extend(page.items);
        match page.next {
            Some(n) => from = n,
            None => return Ok(out),
        }
    }
}

// ---- is sharing safe here ------------------------------------------------------------------------------

/// With no sign-in whoever reaches the server is the owner, and a shared address is the app's address: an administrator says that is fine.
fn exposure_ok(tx: &Tx) -> Result<bool> {
    Ok(tx.has_accounts() || tx.get(CONFIG, EXPOSURE)?.is_some())
}

fn need_exposure(tx: &Tx) -> Result<()> {
    if exposure_ok(tx)? {
        return Ok(());
    }
    Err(Error::reason(Category::Conflict, "sharing.no_sign_in", "This instance has no sign-in. Anyone who can open its address can also use the whole app as you. Turn on sign-in, or ask an administrator to allow sharing anyway."))
}

// ---- PINs ----------------------------------------------------------------------------------------------

/// Wrong tries on one link within the window before further ones are refused, and how many links are counted at once.
const WRONG_TRIES: usize = 10;
const TRY_WINDOW: Millis = 10 * 60 * 1000;
const TRIED_LINKS: usize = 10_000;
const PASS: &str = "pass.";
const PASS_LEN: usize = 64;

/// Wrong tries of the last window, by a digest of the link's stored PIN, so a new PIN starts clean. In memory only, because opening
/// is a query and cannot write: a restart forgets them, and every copy of the program counts its own.
#[derive(Default)]
struct Tries(HashMap<[u8; 32], Vec<Millis>>);

impl Tries {
    /// Counts a try before it is checked, so tries made at once cannot all get through. Refused ones are not counted, or the wait
    /// would never end. `Err` is the number of seconds to wait.
    fn start(&mut self, link: [u8; 32], now: Millis) -> std::result::Result<(), i64> {
        if !self.0.contains_key(&link) && self.0.len() >= TRIED_LINKS {
            self.0.retain(|_, at| at.iter().any(|t| now - t < TRY_WINDOW));
            // still full: the link that was tried longest ago is forgotten
            if self.0.len() >= TRIED_LINKS {
                let oldest = self.0.iter().min_by_key(|(_, at)| at.last().copied()).map(|(k, _)| *k);
                if let Some(k) = oldest {
                    self.0.remove(&k);
                }
            }
        }
        let at = self.0.entry(link).or_default();
        at.retain(|t| now - t < TRY_WINDOW);
        if at.len() >= WRONG_TRIES {
            return Err((at[0] + TRY_WINDOW - now + 999) / 1000);
        }
        at.push(now);
        Ok(())
    }

    /// The try turned out right, and is not held against the link.
    fn was_right(&mut self, link: &[u8; 32], at: Millis) {
        if let Some(tries) = self.0.get_mut(link) {
            if let Some(i) = tries.iter().rposition(|t| *t == at) {
                tries.remove(i);
            }
            if tries.is_empty() {
                self.0.remove(link);
            }
        }
    }
}

/// Checking a PIN is made slow on purpose, and a page asks for each of its pictures with it: one that was right is remembered while the
/// program runs, as a hash together with the stored one, so a changed PIN is not.
#[derive(Default)]
struct Checked {
    /// With the pass that goes with it.
    right: HashMap<[u8; 32], Option<String>>,
    tries: Tries,
}

#[derive(Clone, Default)]
struct Pins(Arc<Mutex<Checked>>);

enum Try {
    Right(Option<String>),
    Wrong,
    Wait(i64),
}

impl Pins {
    fn check(&self, stored: &str, pin: &str, now: Millis) -> Try {
        let link: [u8; 32] = Sha256::digest(stored).into();
        let known: [u8; 32] = Sha256::digest(format!("{stored}\n{pin}")).into();
        {
            // the count first: the memory of right PINs must not answer a guess that is not allowed
            let mut c = self.0.lock();
            if let Err(wait) = c.tries.start(link, now) {
                return Try::Wait(wait);
            }
            if let Some(pass) = c.right.get(&known).cloned() {
                c.tries.was_right(&link, now);
                return Try::Right(pass);
            }
        }
        let (hash, salt) = (stored.split('|').next().unwrap_or(""), stored.split('|').nth(1));
        if !PasswordHash::new(hash).is_ok_and(|h| Argon2::default().verify_password(pin.as_bytes(), &h).is_ok()) {
            return Try::Wrong;
        }
        let pass = salt.and_then(|s| pass_of(pin, s).ok());
        let mut c = self.0.lock();
        c.tries.was_right(&link, now);
        if c.right.len() >= 1000 {
            c.right.clear();
        }
        c.right.insert(known, pass.clone());
        Try::Right(pass)
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// What a reader who had the right PIN asks with from then on. It is how they are told from someone guessing while a link waits. It is
/// worked out from the PIN itself, as slowly as the PIN is checked, and only its digest is kept: what is stored lets nobody in.
fn pass_of(pin: &str, salt: &str) -> Result<String> {
    let mut out = [0u8; 32];
    Argon2::default().hash_password_into(pin.as_bytes(), salt.as_bytes(), &mut out).map_err(|e| Error::internal(e.to_string()))?;
    Ok(format!("{PASS}{}", &hex(&out)[..PASS_LEN - PASS.len()]))
}

fn opens(stored: &str, pass: &str) -> bool {
    stored.split('|').nth(2).is_some_and(|kept| kept == hex(&Sha256::digest(pass)))
}

fn is_pass(s: &str) -> bool {
    s.len() == PASS_LEN && s.strip_prefix(PASS).is_some_and(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// What is kept of a PIN: its hash, the salt of its pass and the digest of that pass.
fn hashed(pin: &str) -> Result<String> {
    let own = SaltString::generate(&mut OsRng);
    let hash = Argon2::default().hash_password(pin.as_bytes(), &own).map_err(|e| Error::internal(e.to_string()))?;
    let mut b = [0u8; 16];
    OsRng.fill_bytes(&mut b);
    let salt = hex(&b);
    let pass = pass_of(pin, &salt)?;
    Ok(format!("{hash}|{salt}|{}", hex(&Sha256::digest(pass))))
}

fn fresh_pin() -> String {
    let mut b = [0u8; 5];
    OsRng.fill_bytes(&mut b);
    hex(&b)
}

// ---- what the keeper of an item says -------------------------------------------------------------------

fn ask(tx: &mut Tx, what: &str, on: &Value, options: &Value) -> Result<Value> {
    tx.extension_call(POINT, json!({"ask": what, "on": on, "options": options}))
}

/// What the person asking may do with the links to an item.
#[derive(Default)]
struct May {
    title: Value,
    share: bool,
    manage: bool,
    see: bool,
    one: bool,
    gone: bool,
}

fn may(tx: &mut Tx, on: &Value, options: &Value) -> Result<May> {
    let Some(can) = nuah_access::may(tx, on)? else {
        // one that is gone is not told apart from one that is hidden there, so its keeper says it; whoever may not see where it was has lost it
        let got = ask(tx, "stands", on, options)?;
        let gone = got["gone"] == true && (!got["in"].is_object() || nuah_access::may(tx, &got["in"])?.is_some());
        return Ok(May { gone, ..May::default() });
    };
    let got = ask(tx, "about", on, options)?;
    if got.is_null() {
        return Ok(May::default());
    }
    let all = got["common"] == true;
    Ok(May { title: got["title"].clone(), share: can.may("share"), manage: all && can.may("manage"), see: all, one: got["one"] == true, gone: false })
}

/// What a link shows: its parts, the one that opens first, and the items whose files belong to it.
struct Copy {
    parts: Vec<Value>,
    home: Value,
    shows: Vec<Value>,
    about: Value,
}

/// Whether whoever made a link still has an open account here. Where nobody keeps a list of people it cannot be told, and the keeper of the
/// item alone decides.
fn maker_is_here(tx: &Tx, link: &Doc) -> Result<bool> {
    Ok(tx.is_active(text(&link.body, "created_by"))? != Some(false))
}

/// An item as it is now, by the right of whoever shared it; none when that right or the item is gone.
fn copy(tx: &mut Tx, link: &Doc) -> Result<Option<Copy>> {
    if !stands(tx, link)? {
        return Ok(None);
    }
    let mut got = ask(tx, "copy", &item_of(link), &link.body["options"])?;
    let Value::Array(parts) = got["parts"].take() else { return Ok(None) };
    // more than a link may hold is refused, so nobody takes a part for the whole
    if parts.len() > MAX_PARTS {
        return Err(Error::reason(Category::Invalid, "sharing.too_big", "A link shows at most 2,000 parts"));
    }
    let shows = got["shows"].as_array().cloned().unwrap_or_default();
    let about = if got["about"].is_object() { got["about"].take() } else { json!({}) };
    Ok(Some(Copy { parts, home: got["home"].take(), shows, about }))
}

/// Whether whoever made a link may still share its item. Asked at every opening, whoever opens it.
fn stands(tx: &mut Tx, link: &Doc) -> Result<bool> {
    if !maker_is_here(tx, link)? {
        return Ok(false);
    }
    let (on, by) = (item_of(link), text(&link.body, "created_by"));
    let got = ask(tx, "stands", &on, &link.body["options"])?;
    Ok(match () {
        _ if got.is_null() => false,
        // it belongs to the item and those who look after it, not to who made it
        _ if got["common"] == true => true,
        // nobody lost a right to what was deleted, unless they lost the place it was in
        _ if got["gone"] == true => !got["in"].is_object() || nuah_access::may_for(tx, by, &got["in"])?.is_some(),
        _ => nuah_access::may_for(tx, by, &on)?.is_some_and(|r| r.may("share")),
    })
}

// ---- links ---------------------------------------------------------------------------------------------

fn no_link() -> Error {
    Error::not_found("link")
}

fn find(tx: &Tx, i: &Value) -> Result<Doc> {
    let mut hit = i["id"].as_str().map(|id| tx.get(LINKS, id)).transpose()?.flatten();
    if let (None, Some(name)) = (&hit, i["name"].as_str()) {
        hit = tx.query(LINKS, &Query::new().eq("name", name).limit(1))?.items.into_iter().next();
    }
    hit.filter(|d| d.body["arriving"] != true).ok_or_else(no_link)
}

/// Whoever made a link manages it while they may share the item, or once the item is gone. When they lost it they can only end the link.
fn manages(tx: &mut Tx, link: &Doc) -> Result<bool> {
    let m = may(tx, &item_of(link), &link.body["options"])?;
    Ok(m.manage || (is_mine(tx, link) && (m.share || m.gone)))
}

fn is_mine(tx: &Tx, link: &Doc) -> bool {
    text(&link.body, "created_by") == tx.who().subject
}

fn managed(tx: &mut Tx, i: &Value) -> Result<Doc> {
    let link = find(tx, i)?;
    if manages(tx, &link)? { Ok(link) } else { Err(no_link()) }
}

/// A link as those who look after it see it. The PIN is not in it: only a hash is kept.
fn view(d: &Doc) -> Value {
    let b = &d.body;
    json!({"id": d.id, "on": item_of(d), "title": b["title"], "name": b["name"], "audience": b["audience"], "people": b["people"], "mode": b["mode"], "release": b["release"],
        "options": b["options"], "created_by": b["created_by"], "created_at": b["created_at"], "pin": null})
}

fn with_pin(d: &Doc, pin: Option<String>) -> Value {
    let mut v = view(d);
    v["pin"] = json!(pin);
    v
}

/// May this reader see what the link shows? Nothing about it is told to one who may not. One who was let in by a PIN gets a pass.
fn admit(tx: &mut Tx, pins: &Pins, link: &Doc, signed: bool, pin: Option<&str>) -> Result<Option<String>> {
    let b = &link.body;
    let refuse = |reason, message| Err(Error::reason(Category::Denied, reason, message));
    let me = signed.then(|| tx.who().subject.clone());
    let now = tx.now();
    let said = match (text(b, "audience"), &me) {
        ("anyone", _) => Ok(()),
        ("pin", _) => match pin {
            None | Some("") => refuse("sharing.pin_required", "This needs a PIN"),
            Some(p) if is_pass(p) && opens(text(b, "pin"), p) => return Ok(Some(p.to_string())),
            // a pass of an earlier PIN: ask for the PIN, and do not count it as a guess
            Some(p) if is_pass(p) => refuse("sharing.pin_required", "This needs a PIN"),
            Some(p) => match pins.check(text(b, "pin"), p, now) {
                Try::Right(pass) => return Ok(pass),
                Try::Wrong => refuse("sharing.bad_pin", "That PIN is not right"),
                Try::Wait(s) => Err(Error::reason(Category::Denied, "sharing.too_many_tries", "Too many wrong tries. Wait and try again.").with_params(json!({"retry_after": s}))),
            },
        },
        (_, None) => refuse("sharing.sign_in", "Sign in to read this"),
        ("accounts", _) => Ok(()),
        (_, Some(me)) if b["people"].as_array().is_some_and(|l| l.iter().any(|p| p["subject"] == me.as_str())) => Ok(()),
        _ => refuse("sharing.not_for_you", "This was not shared with you"),
    };
    // whoever looks after a link sees what it shows
    if said.is_err() && signed && (is_mine(tx, link) || may(tx, &item_of(link), &b["options"])?.manage) {
        return Ok(None);
    }
    said.map(|()| None)
}

/// The audience a request asks for, checked against what this instance can do: the audience, a new PIN if there is one, and the people.
fn audience(tx: &Tx, i: &Value, keep: Option<&Value>) -> Result<(String, Option<String>, Value)> {
    let audience = i["audience"].as_str().or_else(|| keep.and_then(|k| k["audience"].as_str())).unwrap_or("anyone").to_string();
    if matches!(audience.as_str(), "accounts" | "people") && !tx.has_accounts() {
        return Err(Error::reason(Category::Invalid, "sharing.no_accounts", "This instance has no accounts to sign in to; use a PIN instead"));
    }
    let has_one = keep.is_some_and(|k| k["pin"].is_string());
    let pin = match i["pin"].as_str() {
        _ if audience != "pin" => None,
        Some(p) if !(8..=64).contains(&p.chars().count()) => return Err(Error::invalid("pin", "a PIN has at least 8 characters")),
        Some(p) if is_pass(p) => return Err(Error::invalid("pin", "choose a different PIN")),
        Some(p) => Some(p.to_string()),
        None if has_one => None,
        None => Some(fresh_pin()),
    };
    let people = match i["people"].as_array() {
        _ if audience != "people" => json!([]),
        Some(names) => {
            let mut out = vec![];
            for n in names.iter().filter_map(|n| n.as_str()) {
                let p = tx.find_person(n)?.ok_or_else(|| Error::reason(Category::NotFound, "sharing.no_such_person", &format!("Nobody signs in under the username {n}")))?;
                out.push(json!({"subject": p.subject, "display": p.display}));
            }
            json!(out)
        }
        None => keep.map(|k| k["people"].clone()).unwrap_or_else(|| json!([])),
    };
    Ok((audience, pin, people))
}

fn check_name(tx: &Tx, name: &str, except: &str) -> Result<()> {
    let ok = (3..=40).contains(&name.len()) && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') && !name.starts_with('-') && !name.ends_with('-') && !RESERVED.contains(&name);
    if !ok {
        return Err(Error::reason(Category::Invalid, "sharing.bad_name", "Use 3 to 40 lowercase letters, digits and hyphens; some names are kept"));
    }
    if tx.query(LINKS, &Query::new().eq("name", name).limit(2))?.items.iter().any(|d| d.id != except) {
        return Err(Error::reason(Category::Conflict, "sharing.name_taken", "Another site already uses that name"));
    }
    Ok(())
}

// ---- releases ------------------------------------------------------------------------------------------

fn release_id(link: &str, n: i64) -> String {
    format!("{link}:{n}")
}

fn latest(tx: &Tx, link: &str) -> Result<i64> {
    Ok(tx.query(RELEASES, &Query::new().eq("link", link).desc("number").limit(1))?.items.first().and_then(|d| d.body["number"].as_i64()).unwrap_or(0))
}

fn shown_release(tx: &Tx, link: &Doc) -> Result<Doc> {
    tx.get(RELEASES, &release_id(&link.id, link.body["release"].as_i64().unwrap_or(0)))?.ok_or_else(no_link)
}

fn parts_of(tx: &Tx, release: &str) -> Result<Vec<Value>> {
    let mut rows = all(tx, SNAPS, Query::new().eq("release", release))?;
    rows.sort_by_key(|d| d.body["place"].as_i64());
    Ok(rows.into_iter().map(|mut d| d.body["part"].take()).collect())
}

/// Keep a release, and tell what it shows: what an item shows may be changed or deleted, and what a release shows must not.
fn keep(tx: &mut Tx, link: &str, n: i64, at: i64, by: &str, c: &Copy, to: &str) -> Result<()> {
    let id = release_id(link, n);
    // the release first: its parts are part of it
    tx.put(RELEASES, &id, json!({"link": link, "number": n, "at": at, "by": by, "count": c.parts.len(), "home": c.home, "shows": c.shows, "about": c.about}), Expect::Absent)?;
    for (place, part) in c.parts.iter().enumerate() {
        tx.put(SNAPS, &format!("{id}:{}", text(part, "id")), json!({"release": id, "place": place, "part": part}), Expect::Absent)?;
    }
    tx.emit("sharing.released", Audience::subject(to), json!({"link": link, "release": n, "shows": c.shows, "about": c.about}))
}

fn publish(tx: &mut Tx, link: &Doc) -> Result<i64> {
    let c = copy(tx, link)?.ok_or_else(|| Error::not_found("item"))?;
    let n = latest(tx, &link.id)? + 1;
    let (me, now) = (tx.who().subject.clone(), tx.now());
    keep(tx, &link.id, n, now, &me, &c, &me)?;
    // only the last ones are kept, and never lose the one that is shown
    let old = n - KEEP_RELEASES;
    if old > 0 && link.body["release"].as_i64() != Some(old) {
        if let Some(r) = tx.get(RELEASES, &release_id(&link.id, old))? {
            drop_release(tx, &r)?;
        }
    }
    Ok(n)
}

fn drop_release(tx: &mut Tx, r: &Doc) -> Result<()> {
    // its parts go with it
    tx.delete(RELEASES, &r.id)?;
    let me = Audience::subject(&tx.who().subject);
    tx.emit("sharing.dropped", me, json!({"link": r.body["link"], "release": r.body["number"], "shows": r.body["shows"], "about": r.body["about"]}))
}

fn remove(tx: &mut Tx, link: &str) -> Result<()> {
    for r in all(tx, RELEASES, Query::new().eq("link", link))? {
        drop_release(tx, &r)?;
    }
    tx.delete(LINKS, link)?;
    Ok(())
}

/// A pinned link with no release yet gets its first one, and is then ready to show.
fn finish(tx: &mut Tx, mut d: Doc) -> Result<Doc> {
    if text(&d.body, "mode") == "pinned" && d.body["release"] == 0 {
        d.body["release"] = json!(publish(tx, &d)?);
        d = tx.put(LINKS, &d.id, d.body, Expect::Rev(d.rev))?;
    }
    Ok(d)
}

// ---- reading -------------------------------------------------------------------------------------------

/// The link a reader asks for, when they may read it. An instance that went back to no sign-in does not go on serving what was shared.
fn asked(tx: &mut Tx, pins: &Pins, i: &Value, signed: bool) -> Result<(Doc, Option<String>)> {
    if !exposure_ok(tx)? {
        return Err(no_link());
    }
    let link = find(tx, i)?;
    // before any PIN is asked for: that would tell that something is there
    if !stands(tx, &link)? {
        return Err(no_link());
    }
    let pass = admit(tx, pins, &link, signed, i["pin"].as_str())?;
    Ok((link, pass))
}

fn is_pinned(link: &Doc) -> bool {
    text(&link.body, "mode") == "pinned"
}

fn open(tx: &mut Tx, pins: &Pins, i: &Value, signed: bool) -> Result<Value> {
    let (link, pass) = asked(tx, pins, i, signed)?;
    let (parts, home) = if is_pinned(&link) {
        let mut r = shown_release(tx, &link)?;
        (parts_of(tx, &r.id)?, r.body["home"].take())
    } else {
        let c = copy(tx, &link)?.ok_or_else(no_link)?;
        (c.parts, c.home)
    };
    let want = i["part"].as_str().or_else(|| home.as_str());
    let part = want.map(|id| parts.iter().find(|p| p["id"] == id).ok_or_else(|| Error::not_found("part"))).transpose()?;
    let part = part.map(|p| json!({"id": p["id"], "about": p["about"], "data": p["data"]}));
    let listed: Vec<Value> = parts.iter().map(|p| json!({"id": p["id"], "about": p["about"]})).collect();
    let b = &link.body;
    let mut shown = json!({"id": link.id, "type": item_of(&link)["type"], "title": b["title"], "audience": b["audience"], "mode": b["mode"]});
    if let Some(p) = pass {
        shown["pass"] = json!(p);
    }
    Ok(json!({"link": shown, "parts": listed, "part": part}))
}

/// The bytes of an item the link shows, from whoever keeps that item.
fn file(tx: &mut Tx, pins: &Pins, i: &Value, signed: bool) -> Result<Value> {
    let (link, _) = asked(tx, pins, i, signed)?;
    let shows = if is_pinned(&link) {
        shown_release(tx, &link)?.body["shows"].as_array().cloned().unwrap_or_default()
    } else {
        copy(tx, &link)?.ok_or_else(no_link)?.shows
    };
    let mut got = Value::Null;
    if shows.contains(&i["item"]) {
        got = ask(tx, "file", &i["item"], &json!({}))?;
    }
    if got["data"].is_null() { Err(Error::not_found("file")) } else { Ok(got) }
}

/// Whether a pinned link shows its item as it is now, and how many parts differ.
fn status(tx: &mut Tx, link: &Doc) -> Result<Value> {
    let mut changed = 0;
    if is_pinned(link) {
        let revs = |parts: Vec<Value>| parts.into_iter().map(|p| (text(&p, "id").to_string(), p["rev"].clone())).collect::<BTreeMap<_, _>>();
        let now = revs(copy(tx, link)?.map(|c| c.parts).unwrap_or_default());
        let was = revs(parts_of(tx, &release_id(&link.id, link.body["release"].as_i64().unwrap_or(0)))?);
        changed = now.iter().filter(|(k, v)| was.get(*k) != Some(v)).count() + was.keys().filter(|k| !now.contains_key(*k)).count();
    }
    Ok(json!({"mode": link.body["mode"], "release": link.body["release"], "latest": latest(tx, &link.id)?, "current": changed == 0, "changed": changed}))
}

// ---- links kept elsewhere ------------------------------------------------------------------------------

fn import(tx: &mut Tx, i: &Value) -> Result<Value> {
    let mut n = 0;
    if i["exposure"].is_object() && tx.get(CONFIG, EXPOSURE)?.is_none() {
        tx.put(CONFIG, EXPOSURE, i["exposure"].clone(), Expect::Absent)?;
        n += 1;
    }
    let links = || i["links"].as_array().into_iter().flatten();
    for l in links() {
        if tx.get(LINKS, text(l, "id"))?.is_some() {
            continue;
        }
        if let Some(name) = l["name"].as_str() {
            check_name(tx, name, "")?;
        }
        let pin = l["pin"].as_str().map(hashed).transpose()?;
        tx.put(LINKS, text(l, "id"), json!({"on": key(&l["on"])?, "title": l["title"], "name": l["name"], "audience": l["audience"], "pin": pin, "people": l["people"], "mode": l["mode"], "release": l["release"],
            "options": l["options"], "created_by": l["created_by"], "created_at": l["created_at"], "arriving": true}), Expect::Absent)?;
    }
    for r in i["releases"].as_array().into_iter().flatten() {
        let (link, number) = (text(r, "link"), r["number"].as_i64().unwrap_or(0));
        let Some(l) = tx.get(LINKS, link)?.filter(|l| l.body["arriving"] == true) else { continue };
        if tx.get(RELEASES, &release_id(link, number))?.is_some() {
            continue;
        }
        let list = |k: &str| r[k].as_array().cloned().unwrap_or_default();
        let c = Copy { parts: list("parts"), home: r["home"].clone(), shows: list("shows"), about: r["about"].clone() };
        keep(tx, link, number, r["at"].as_i64().unwrap_or(0), text(r, "by"), &c, text(&l.body, "created_by"))?;
    }
    for l in links().filter(|l| l["done"] == true) {
        if let Some(mut d) = tx.get(LINKS, text(l, "id"))?.filter(|d| d.body["arriving"] == true) {
            d.body["arriving"] = json!(false);
            tx.put(LINKS, &d.id, d.body, Expect::Rev(d.rev))?;
            n += 1;
        }
    }
    Ok(json!({"imported": n}))
}

#[derive(Default)]
pub struct Sharing {
    pins: Pins,
}

impl Plugin for Sharing {
    fn manifest(&self) -> Manifest {
        let id = json!({"type": "string", "minLength": 1, "maxLength": 200});
        let kind = json!({"type": "string", "minLength": 3, "maxLength": 80});
        let item = json!({"type": "object", "required": ["type", "id"], "additionalProperties": false, "description": "An item: its kind and id", "properties": {"type": kind, "id": id}});
        let maybe = |t: &str| json!({"type": [t, "null"]});
        let (audience, mode) = (json!({"type": "string", "enum": AUDIENCES}), json!({"type": "string", "enum": ["pinned", "live"]}));
        let people = json!({"type": "array", "maxItems": 50, "items": {"type": "string", "minLength": 1, "maxLength": 200}, "description": "The usernames people sign in with"});
        let pin = json!({"type": "string", "minLength": 8, "maxLength": 64, "x-secret": true, "description": "Left out, one is made"});
        let tried = json!({"type": "string", "maxLength": 64, "x-secret": true, "description": "The PIN, or the `pass` an earlier opening answered with"});
        let name = json!({"type": "string", "maxLength": 40, "description": "A readable address, one link's own"});
        let options = json!({"type": "object", "description": "What to show of the item, in the words of whoever keeps it"});
        let person = json!({"type": "object", "required": ["subject"], "properties": {"subject": {"type": "string"}, "display": maybe("string")}});
        let link = json!({"type": "object", "required": ["id", "on", "title", "audience", "people", "mode", "release", "options", "created_by", "created_at", "pin"], "properties": {"id": id, "on": item, "title": maybe("string"), "name": maybe("string"), "audience": audience,
            "people": {"type": "array", "items": person}, "mode": mode, "release": {"type": "integer"}, "options": options, "created_by": {"type": "string"}, "created_at": {"type": "integer"},
            "manage": {"type": "boolean", "description": "In a list: whether you may change it"},
            "pin": {"type": ["string", "null"], "x-secret": true, "description": "Only in the answer to the call that set it; it cannot be read again"}}});
        let part = json!({"type": "object", "required": ["id", "about"], "properties": {"id": id, "rev": {"type": "integer"}, "about": {"type": "object"}, "data": {"type": "object"}}});
        let mut part_or_none = part.clone();
        part_or_none["type"] = json!(["object", "null"]);
        let by_id = json!({"type": "object", "required": ["id"], "additionalProperties": false, "properties": {"id": id}});
        let done = json!({"type": "object"});
        let open_in = json!({"type": "object", "additionalProperties": false, "properties": {"id": id, "name": name, "part": id, "pin": tried}});
        let file_in = json!({"type": "object", "required": ["item"], "additionalProperties": false, "properties": {"id": id, "name": name, "item": item, "pin": tried}});
        let opened = json!({"type": "object", "required": ["link", "parts", "part"], "properties": {"link": {"type": "object", "required": ["id", "type", "title", "audience", "mode"], "properties": {"pass": {"type": "string", "x-secret": true, "description": "For a reader let in by a PIN: ask with it in place of the PIN"}}}, "parts": {"type": "array", "items": part}, "part": part_or_none}});
        let file = json!({"type": "object", "required": ["name", "type", "data"], "properties": {"name": {"type": "string"}, "type": {"type": "string"}, "size": {"type": "integer"}, "data": {"type": "string", "description": "base64"}}});
        let reasons = json!({
            "sharing.no_accounts": "This instance has no accounts to sign in to; use a PIN instead",
            "sharing.no_sign_in": "This instance has no sign-in, so sharing must be allowed by an administrator first",
            "sharing.no_such_person": "Nobody signs in under that name",
            "sharing.bad_name": "Use 3 to 40 lowercase letters, digits and hyphens; some names are kept",
            "sharing.name_taken": "Another site already uses that name",
            "sharing.exists": "This item has a link, and may have only one",
            "sharing.too_big": "A link shows at most 2,000 parts"});
        let read_reasons = json!({"sharing.pin_required": "This needs a PIN", "sharing.bad_pin": "That PIN is not right", "sharing.too_many_tries": "Too many wrong tries on this link; `retry_after` says how many seconds to wait", "sharing.sign_in": "Sign in to read this",
            "sharing.not_for_you": "This was not shared with you", "sharing.too_big": "A link shows at most 2,000 parts"});
        serde_json::from_value(json!({
            "id": "@nuah/sharing", "version": "0.1.0", "name": "Sharing", "namespaces": ["sharing"],
            "description": "Share any item by link: with anyone, with a PIN, with people who are signed in or with named people; pinned to a release or kept live. Who may share the item may, for as long as they may",
            "requires": {"plugins": [nuah_access::ID], "capabilities": ["emit", "call:@nuah/access:access.may"], "extension_points": ["sharing.item@^1", "access.may_for@^1"]},
            "defines": {"extension_points": {"sharing.item": {"policy": "first", "version": "1.0.0", "on_failure": "stop",
                "description": "An item that can be shared, from whoever keeps it. A plugin answers for the items it keeps and null for any other. Who may share it is not asked here (`access.item` says it, about the person asking and at every opening about whoever made the link); an answer here can only take away. `about`, for somebody who may see it: its `title`, `one` if it may have only one link, and `common` if links to it belong to it and not to who made them: whoever may manage it looks after all of them, and whoever may see it knows of them. Null when it cannot be shared in this way now. `stands`, while nobody may be signed in: what a link to it stands on: `{}`, the right of whoever made it; `common`, the item alone; `gone`, for a kind this plugin keeps, that this one is no more and nobody lost a right to it, with `in`, what it was in, when that is still there, and then its maker must still see that. Null, and the link shows nothing. `copy`: what a reader sees now, asked only when the link stands: `parts` (`about` is listed, `data` is shown when the part is opened; `rev` tells a change), the `home` part, the items it `shows` files of, and what is told `about` it with events. `file`: the bytes of one of those",
                "input": {"type": "object", "required": ["ask", "on", "options"], "additionalProperties": false, "properties": {"ask": {"type": "string", "enum": ["about", "stands", "copy", "file"]}, "on": item, "options": options}},
                "data": {"type": "object", "required": ["types"], "additionalProperties": false, "properties": {"types": {"type": "array", "items": kind, "description": "The kinds of items that can be shared"},
                    "ends": {"type": "array", "description": "Events that end an item together with its links: the `path` in what the event says names it", "items": {"type": "object", "required": ["kind", "type", "path"], "additionalProperties": false, "properties": {"kind": {"type": "string"}, "type": kind, "path": {"type": "string"}}}}}},
                "output": {"type": ["object", "null"], "additionalProperties": false, "properties": {"title": maybe("string"), "one": {"type": "boolean"}, "common": {"type": "boolean"}, "gone": {"type": "boolean"}, "in": item,
                    "parts": {"type": "array", "items": part}, "home": maybe("string"), "shows": {"type": "array", "items": item}, "about": {"type": "object"},
                    "name": {"type": "string"}, "type": {"type": "string"}, "size": {"type": "integer"}, "data": {"type": "string"}}}}}},
            "permissions": {
                "sharing.create": {"description": "Share what you may share, and manage your links", "default": ["admin", "member"]},
                "sharing.read": {"description": "Read what was shared with the people who are signed in", "default": ["admin", "member", "viewer"]},
                "sharing.allow": {"description": "Allow or stop sharing from an instance that has no sign-in", "default": ["admin"]},
                "sharing.import": {"description": "Bring in links made elsewhere: whoever holds this can share anything in anyone's name", "default": []}},
            "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/sharing.json")).expect("the schema file is JSON")},
            "events": {"sharing.released": {}, "sharing.dropped": {}},
            "listeners": [{"id": "sharing.ended", "on": ["*"], "handler": "sharing.ended", "optional": true}],
            "operations": {
                "sharing.options": {"kind": "query", "permission": "sharing.create", "description": "What this instance can offer: the kinds of items that can be shared, whether people have accounts, whether sharing is allowed",
                    "output": {"type": "object", "required": ["types", "accounts", "public_ok", "acknowledged"], "properties": {"types": {"type": "array", "items": kind}, "accounts": {"type": "boolean"}, "public_ok": {"type": "boolean"}, "acknowledged": {"type": "boolean"}}}},
                "sharing.acknowledge": {"kind": "command", "permission": "sharing.allow", "description": "An administrator allows sharing from an instance with no sign-in, knowing that anyone who can open its address can use the whole app", "output": done},
                "sharing.unacknowledge": {"kind": "command", "permission": "sharing.allow", "description": "Stop allowing it; what was shared answers 'not found' until it is allowed again or sign-in is on", "output": done},
                "sharing.create": {"kind": "command", "permission": "sharing.create", "description": "Share an item by link", "reasons": reasons,
                    "input": {"type": "object", "required": ["on"], "additionalProperties": false, "properties": {"on": item, "audience": audience, "pin": pin, "people": people, "mode": mode, "options": options, "name": name}}, "output": link},
                "sharing.list": {"kind": "query", "permission": "sharing.read", "description": "The links to an item (`on`), or one of them (`id`): yours, and all of them when you look after the item",
                    "input": {"type": "object", "additionalProperties": false, "properties": {"on": item, "id": id}}, "output": {"type": "object", "required": ["links"], "properties": {"links": {"type": "array", "items": link}}}},
                "sharing.update": {"kind": "command", "permission": "sharing.create", "description": "Change who may open a link, whether it is pinned or live, its name, or some of its options", "reasons": reasons,
                    "input": {"type": "object", "required": ["id"], "additionalProperties": false, "properties": {"id": id, "audience": audience, "pin": pin, "people": people, "mode": mode, "options": options, "name": name}}, "output": link},
                "sharing.publish": {"kind": "command", "permission": "sharing.create", "description": "Pin a link to a new release made now, or to an earlier release", "reasons": {"sharing.too_big": "A link shows at most 2,000 parts"},
                    "input": {"type": "object", "required": ["id"], "additionalProperties": false, "properties": {"id": id, "release": {"type": "integer", "minimum": 1}}}, "output": link},
                "sharing.releases": {"kind": "query", "permission": "sharing.create", "description": "The releases of a link, newest first", "input": by_id,
                    "output": {"type": "object", "required": ["releases"], "properties": {"releases": {"type": "array", "items": {"type": "object", "required": ["number", "at", "by", "count", "current"], "properties": {"number": {"type": "integer"}, "at": {"type": "integer"}, "by": {"type": "string"}, "count": {"type": "integer"}, "current": {"type": "boolean"}}}}}}},
                "sharing.status": {"kind": "query", "permission": "sharing.read", "description": "Whether a pinned link shows its item as it is now, and how many parts differ", "reasons": {"sharing.too_big": "A link shows at most 2,000 parts"}, "input": by_id,
                    "output": {"type": "object", "required": ["mode", "release", "latest", "current", "changed"], "properties": {"mode": mode, "release": {"type": "integer"}, "latest": {"type": "integer"}, "current": {"type": "boolean"}, "changed": {"type": "integer"}}}},
                "sharing.revoke": {"kind": "command", "permission": "sharing.create", "description": "Stop sharing: the link and its releases are gone", "input": by_id, "output": done},
                "sharing.open": {"kind": "query", "public": true, "description": "What a reader sees of a link that needs no account", "reasons": read_reasons, "input": open_in, "output": opened},
                "sharing.open_signed": {"kind": "query", "permission": "sharing.read", "description": "What a signed-in reader sees of a link", "reasons": read_reasons, "input": open_in, "output": opened},
                "sharing.file": {"kind": "query", "public": true, "description": "The bytes of an item a link shows", "reasons": read_reasons, "input": file_in, "output": file},
                "sharing.file_signed": {"kind": "query", "permission": "sharing.read", "description": "The bytes of an item a link shows, for a signed-in reader", "reasons": read_reasons, "input": file_in, "output": file},
                "sharing.import": {"kind": "command", "permission": "sharing.import", "description": "Bring in links made elsewhere with their ids, PINs and releases. A link shows nothing until it is said to be `done`; one that is here already is left alone, so it is safe to repeat",
                    "input": {"type": "object", "additionalProperties": false, "properties": {
                        "exposure": {"type": "object", "required": ["by", "at"], "additionalProperties": false, "properties": {"by": {"type": "string"}, "at": {"type": "integer"}}},
                        "links": {"type": "array", "maxItems": 1000, "items": {"type": "object", "required": ["id", "on", "audience", "people", "mode", "release", "options", "created_by", "created_at"], "additionalProperties": false, "properties": {"id": id, "on": item, "title": maybe("string"), "name": maybe("string"), "audience": audience, "pin": maybe("string"),
                            "people": {"type": "array", "items": person}, "mode": mode, "release": {"type": "integer", "minimum": 0}, "options": options, "created_by": {"type": "string"}, "created_at": {"type": "integer"}, "done": {"type": "boolean"}}}},
                        "releases": {"type": "array", "maxItems": 100, "items": {"type": "object", "required": ["link", "number", "at", "by", "parts", "shows", "about"], "additionalProperties": false, "properties": {"link": id, "number": {"type": "integer", "minimum": 1}, "at": {"type": "integer"}, "by": {"type": "string"}, "home": maybe("string"),
                            "shows": {"type": "array", "items": item}, "about": {"type": "object"}, "parts": {"type": "array", "maxItems": MAX_PARTS, "items": part}}}}}},
                    "output": {"type": "object", "required": ["imported"], "properties": {"imported": {"type": "integer"}}}}
            }
        }))
        .expect("a valid manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("sharing.options", |tx, _| {
            let types: Vec<Value> = tx.provided(POINT)?.iter().flat_map(|p| p["data"]["types"].as_array().cloned().unwrap_or_default()).collect();
            Ok(json!({"types": types, "accounts": tx.has_accounts(), "public_ok": exposure_ok(tx)?, "acknowledged": tx.get(CONFIG, EXPOSURE)?.is_some()}))
        });
        b.op("sharing.acknowledge", |tx, _| {
            let (me, now) = (tx.who().subject.clone(), tx.now());
            tx.put(CONFIG, EXPOSURE, json!({"by": me, "at": now}), Expect::Any)?;
            Ok(json!({}))
        });
        b.op("sharing.unacknowledge", |tx, _| tx.delete(CONFIG, EXPOSURE).map(|_| json!({})));
        b.op("sharing.create", |tx, i| {
            need_exposure(tx)?;
            let (on, options) = (key(&i["on"])?, i.get("options").cloned().unwrap_or_else(|| json!({})));
            let it = may(tx, &i["on"], &options)?;
            if !it.share {
                return Err(Error::not_found("item"));
            }
            if it.one && !tx.query(LINKS, &Query::new().eq("on", on.as_str()).limit(1))?.items.is_empty() {
                return Err(Error::reason(Category::Conflict, "sharing.exists", "This item has a link, and may have only one"));
            }
            if let Some(n) = i["name"].as_str() {
                check_name(tx, n, "")?;
            }
            let (audience, pin, people) = audience(tx, &i, None)?;
            let (me, now) = (tx.who().subject.clone(), tx.now());
            let d = tx.create(LINKS, json!({"on": on, "title": it.title, "name": i["name"], "audience": audience, "pin": pin.as_deref().map(hashed).transpose()?, "people": people,
                "mode": i["mode"].as_str().unwrap_or("pinned"), "release": 0, "options": options, "created_by": me, "created_at": now}))?;
            Ok(with_pin(&finish(tx, d)?, pin))
        });
        b.op("sharing.list", |tx, i| {
            let found = match (i["on"].is_object(), i["id"].as_str()) {
                (true, None) => all(tx, LINKS, Query::new().eq("on", key(&i["on"])?.as_str()))?.into_iter().filter(|d| d.body["arriving"] != true).collect(),
                (false, Some(_)) => find(tx, &i).ok().into_iter().collect::<Vec<_>>(),
                _ => return Err(Error::invalid("on", "give either an item or the id of a link")),
            };
            let mut out = vec![];
            for d in found {
                let manage = manages(tx, &d)?;
                if manage || is_mine(tx, &d) || may(tx, &item_of(&d), &d.body["options"])?.see {
                    let mut v = view(&d);
                    v["manage"] = json!(manage);
                    out.push(v);
                }
            }
            Ok(json!({"links": out}))
        });
        b.op("sharing.update", |tx, i| {
            need_exposure(tx)?;
            let link = managed(tx, &i)?;
            let (mut body, mut new_pin) = (link.body.clone(), None);
            if ["audience", "pin", "people"].iter().any(|k| i.get(*k).is_some()) {
                let (a, pin, people) = audience(tx, &i, Some(&body))?;
                if a != "pin" {
                    body["pin"] = Value::Null;
                } else if let Some(p) = &pin {
                    body["pin"] = json!(hashed(p)?);
                }
                body["audience"] = json!(a);
                body["people"] = people;
                new_pin = pin;
            }
            for (k, v) in i["options"].as_object().into_iter().flatten() {
                body["options"][k] = v.clone();
            }
            if let Some(n) = i["name"].as_str() {
                check_name(tx, n, &link.id)?;
                body["name"] = json!(n);
            }
            if let Some(m) = i["mode"].as_str() {
                body["mode"] = json!(m);
            }
            let d = tx.put(LINKS, &link.id, body, Expect::Rev(link.rev))?;
            Ok(with_pin(&finish(tx, d)?, new_pin))
        });
        b.op("sharing.publish", |tx, i| {
            let link = managed(tx, &i)?;
            let n = match i["release"].as_i64() {
                Some(n) => tx.get(RELEASES, &release_id(&link.id, n))?.map(|_| n).ok_or_else(|| Error::not_found("release"))?,
                None => publish(tx, &link)?,
            };
            let mut body = link.body;
            body["mode"] = json!("pinned");
            body["release"] = json!(n);
            Ok(view(&tx.put(LINKS, &link.id, body, Expect::Rev(link.rev))?))
        });
        b.op("sharing.releases", |tx, i| {
            let link = managed(tx, &i)?;
            let rows = all(tx, RELEASES, Query::new().eq("link", link.id.as_str()).desc("number"))?;
            Ok(json!({"releases": rows.iter().map(|d| json!({"number": d.body["number"], "at": d.body["at"], "by": d.body["by"], "count": d.body["count"], "current": is_pinned(&link) && d.body["number"] == link.body["release"]})).collect::<Vec<_>>()}))
        });
        b.op("sharing.status", |tx, i| {
            let link = find(tx, &i)?;
            if !manages(tx, &link)? && !may(tx, &item_of(&link), &link.body["options"])?.see {
                return Err(no_link());
            }
            status(tx, &link)
        });
        b.op("sharing.revoke", |tx, i| {
            let link = find(tx, &i)?;
            if !is_mine(tx, &link) && !manages(tx, &link)? {
                return Err(no_link());
            }
            remove(tx, &link.id).map(|_| json!({}))
        });
        type Read = fn(&mut Tx, &Pins, &Value, bool) -> Result<Value>;
        let reads: [(&str, Read, bool); 4] = [("sharing.open", open, false), ("sharing.open_signed", open, true), ("sharing.file", file, false), ("sharing.file_signed", file, true)];
        for (op, read, signed) in reads {
            let pins = self.pins.clone();
            b.op(op, move |tx, i| read(tx, &pins, &i, signed));
        }
        b.op("sharing.import", |tx, i| import(tx, &i));
        // Safe to repeat: the first delivery already removed them.
        b.listener("sharing.ended", |tx, d| {
            for p in tx.provided(POINT)? {
                for e in p["data"]["ends"].as_array().into_iter().flatten().filter(|e| e["kind"] == d.event.kind.as_str()) {
                    let at = text(e, "path").split('.').fold(&d.event.data, |v, k| &v[k]);
                    let Ok(on) = key(&json!({"type": e["type"], "id": at})) else { continue };
                    for l in all(tx, LINKS, Query::new().eq("on", on.as_str()))? {
                        remove(tx, &l.id)?;
                    }
                }
            }
            Ok(())
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(n: usize) -> [u8; 32] {
        Sha256::digest(n.to_string()).into()
    }

    #[test]
    fn the_table_of_tries_does_not_grow_without_end() {
        let mut t = Tries::default();
        for n in 0..TRIED_LINKS + 50 {
            t.start(link(n), n as Millis).unwrap();
        }
        assert_eq!(t.0.len(), TRIED_LINKS);
        assert!(!t.0.contains_key(&link(0)) && t.0.contains_key(&link(TRIED_LINKS + 49)), "the longest ago goes first");
        t.start(link(0), TRY_WINDOW * 3).unwrap();
        assert_eq!(t.0.len(), 1, "what is past the window goes all at once");
    }

    /// Whoever reads the database, or an old copy of it, must not be let in by it.
    #[test]
    fn what_is_stored_does_not_open_the_link() {
        let stored = hashed("open-sesame").unwrap();
        let pins = Pins::default();
        let Try::Right(Some(pass)) = pins.check(&stored, "open-sesame", 0) else { panic!("the right PIN") };
        assert!(is_pass(&pass) && opens(&stored, &pass));
        assert!(!stored.contains(&pass[PASS.len()..]) && !stored.contains("open-sesame"));
        let mut from_it: Vec<String> = stored.split('|').map(String::from).collect();
        from_it.push(stored.clone());
        for part in from_it {
            for made in [part.clone(), hex(&Sha256::digest(part.as_bytes())), hex(&Sha256::digest(format!("pass\n{part}")))] {
                let made: String = made.chars().take(PASS_LEN - PASS.len()).collect();
                assert!(!opens(&stored, &format!("{PASS}{made}")), "a pass made from what is stored");
            }
        }
        let Try::Right(Some(again)) = Pins::default().check(&stored, "open-sesame", 0) else { panic!("after a restart") };
        assert_eq!(again, pass, "the same after a restart and in another copy of the program");
        assert!(!opens(&hashed("open-sesame").unwrap(), &pass), "set again, the same PIN gives another pass");
    }

    #[test]
    fn tries_made_at_once_are_counted_before_any_of_them_is_checked() {
        let mut t = Tries::default();
        for _ in 0..WRONG_TRIES {
            t.start(link(1), 5).unwrap();
        }
        assert_eq!(t.start(link(1), 5), Err(600));
    }
}
