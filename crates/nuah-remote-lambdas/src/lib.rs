// SPDX-License-Identifier: Apache-2.0
//! `@nuah/remote-lambdas`: calls the lambdas a person keeps at another Nuah instance, one with `@nuah/lambdas`, and hands over their
//! code: to be read, tried with its way out closed, and kept as a new version. Each person connects that
//! place with a key of their own; the key is their secret here, goes only to that address over https, and never to a browser.
//!
//! The id of a lambda stands for its name together with what it reached when it was listed. Whoever allowed that id, in a chat or in a
//! schedule, allowed just that: a better version with the same reach goes on, one that wants more is not called and gets another id.

#![recursion_limit = "256"]

mod manifest;

use nuah_kernel::*;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use url::Url;

pub(crate) const PLACES: &str = "remote_lambdas.places";
pub(crate) const KNOWN: &str = "remote_lambdas.known";
/// The id of the kind of connection.
pub(crate) const KIND: &str = "lambdas";
/// How long one request waits for the end, in milliseconds: less than the minute after which a proxy gives up.
const WAIT: u64 = 40_000;
/// The longest an action waits: a run may take ten minutes, and wait for its turn before.
const LONGEST: Duration = Duration::from_secs(20 * 60);
/// How long a place may be silent while a run of it is waited for.
const SILENT: Duration = Duration::from_secs(120);
/// A place in the log that is never reached: the place then answers at the end, not at each line.
const END: u64 = 1 << 50;
/// The longest answer that is handed on, in bytes, and the end of a log.
const ANSWER: usize = 40_000;
const LOG: usize = 4_000;
/// What a rule gets of an answer.
const TOLD: usize = 8_000;
/// The most one request may weigh: what a Nuah instance takes in one call.
const SENDS: usize = 7 << 20;
/// How many earlier forms of lambdas are remembered for one place.
const EARLIER: usize = 500;

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn refusal(category: Category, why: &str, says: &str) -> Error {
    Error::reason(category, &format!("remote_lambdas.{why}"), says)
}
fn is(e: &Error, why: &str) -> bool {
    e.reason.as_deref().and_then(|r| r.strip_prefix("remote_lambdas.")) == Some(why)
}
fn none() -> Error {
    refusal(Category::NotFound, "none", "There is no such lambda. Choose it again")
}
fn not_connected() -> Error {
    refusal(Category::Denied, "not_connected", "Connect the place that keeps your lambdas in Settings")
}
fn not_a_place() -> Error {
    refusal(Category::Unsupported, "not_a_place", "Nothing at this address keeps lambdas")
}
/// At most this many bytes, never within a letter.
fn head(s: &str, most: usize) -> &str {
    &s[..(0..=most.min(s.len())).rev().find(|n| s.is_char_boundary(*n)).unwrap_or(0)]
}
fn tail(s: &str, most: usize) -> &str {
    &s[(s.len().saturating_sub(most)..=s.len()).find(|n| s.is_char_boundary(*n)).unwrap_or(s.len())..]
}
/// An answer as words.
fn written(a: &Value) -> String {
    match a {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}
/// How long the caller wants to wait for the end.
fn wait(i: &Value) -> u64 {
    i["wait_ms"].as_u64().unwrap_or(WAIT).min(WAIT)
}
fn over(state: &str) -> bool {
    !["waiting", "working"].contains(&state)
}

/// The address as it is kept: https, and nothing in it that could hold a key.
fn address(given: &str) -> Result<Url> {
    let bad = |why: &str| Error::invalid("address", why).with_reason("remote_lambdas.bad_address");
    let given = given.trim();
    let whole = if given.contains("://") { given.to_string() } else { format!("https://{given}") };
    let u = Url::parse(&whole).map_err(|_| bad("is not a web address"))?;
    if u.scheme() != "https" || u.host_str().is_none() {
        return Err(bad("starts with https://"));
    }
    if !u.username().is_empty() || u.password().is_some() || u.query().is_some() || u.fragment().is_some() {
        return Err(bad("holds more than an address; put the key in its own field"));
    }
    Ok(u)
}
fn shown(u: &Url) -> String {
    let port = u.port().map(|p| format!(":{p}")).unwrap_or_default();
    format!("{}{port}{}", u.host_str().unwrap_or(""), u.path().trim_end_matches('/'))
}

struct Place {
    at: Url,
    key: String,
}
impl Place {
    /// One operation there. What the place says is passed on without the key, should it repeat it.
    fn ask(&self, cx: &Outbound, op: &str, input: Value, wait: u64) -> Result<Value> {
        let body = input.to_string().into_bytes();
        let too_big = || refusal(Category::Invalid, "too_big", "This is too much to send at once: files may weigh about 5 MB together. Nothing was sent");
        if body.len() >= SENDS {
            return Err(too_big());
        }
        let mut q = NetRequest::get(&format!("{}/link/call/{op}", self.at.as_str().trim_end_matches('/')))
            .header("authorization", &format!("Bearer {}", self.key))
            .header("content-type", "application/json")
            .header("x-nuah-face", "remote-lambdas");
        (q.method, q.body, q.follow) = ("POST".into(), Some(body), false);
        (q.max_bytes, q.timeout_ms) = (16 << 20, wait + 15_000);
        // the network may repeat the address in its words, so they are not passed on
        let got = cx.net()?.fetch(&q).map_err(|_| refusal(Category::Unsupported, "away", "The place that keeps your lambdas cannot be reached"))?;
        if got.status == 401 {
            return Err(refusal(Category::Denied, "needs_key", "The place that keeps your lambdas no longer accepts your key. Connect it again in Settings"));
        }
        if got.status == 413 {
            return Err(too_big());
        }
        let mut said: Value = serde_json::from_slice(&got.body).map_err(|_| not_a_place())?;
        self.hide(&mut said);
        if said["ok"] == true {
            return Ok(said["output"].take());
        }
        let e = &said["error"];
        Err(match (text(e, "reason"), text(e, "category"), text(e, "message")) {
            (_, "", _) | (_, _, "") => not_a_place(),
            // it broke there, so nobody knows how far it came
            (_, "internal", _) => refusal(Category::Unsupported, "away", "The place that keeps your lambdas has a problem of its own"),
            ("lambdas.none", ..) => refusal(Category::NotFound, "gone", "This lambda is no longer at its place"),
            ("lambdas.no_version", ..) => refusal(Category::NotFound, "no_version", "There is no such version"),
            ("lambdas.exists", ..) => refusal(Category::Conflict, "exists", "There is a lambda of this name already. To change it, read it first and name the version you change"),
            ("lambdas.newer", ..) => refusal(Category::Conflict, "newer", "There is a newer version than the one this was made from. Nothing was kept. Read it again first"),
            ("lambdas.owner_first", ..) => refusal(Category::Denied, "owner_first", "This version uses a secret and has not worked yet. Open Lambdas at its place, look at the code, and press “Try it for real”"),
            (_, _, m) => refusal(Category::Unsupported, "refused", &format!("The place that keeps your lambdas refused: {}", head(m, 500))),
        })
    }
    fn hide(&self, v: &mut Value) {
        match v {
            Value::String(s) if s.contains(&self.key) => *s = s.replace(&self.key, "[key]"),
            Value::Array(a) => a.iter_mut().for_each(|x| self.hide(x)),
            Value::Object(o) => o.values_mut().for_each(|x| self.hide(x)),
            _ => {}
        }
    }
    /// A lambda as a call would get it now.
    fn lambda(&self, cx: &Outbound, name: &str) -> Result<Value> {
        let l = self.ask(cx, "lambdas.get", json!({"name": name}), 0)?;
        if !l["version"].is_u64() || !l["reach"].is_array() {
            return Err(not_a_place());
        }
        let sorted = |all: Vec<String>| {
            let mut all = all;
            all.sort();
            all.dedup();
            all
        };
        let words = |v: &Value| sorted(v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect());
        let secrets = sorted(l["secrets"].as_array().into_iter().flatten().filter_map(|s| s["name"].as_str().map(String::from)).collect());
        let mut one = json!({"name": name, "reach": words(&l["reach"]), "secrets": secrets, "version": l["version"], "changed": l["changed"].as_u64().unwrap_or(0), "waits": waits(&l)});
        if let Some(a) = l["about"].as_str() {
            one["about"] = json!(head(a, 2000));
        }
        for k in ["shape", "example"] {
            if let Some(v) = l.get(k) {
                one[k] = v.clone();
            }
        }
        Ok(one)
    }
    /// All of them. What did not change since is not asked for again.
    fn lambdas(&self, cx: &Outbound, known: &[Value]) -> Result<Vec<Value>> {
        let all = self.ask(cx, "lambdas.list", json!({}), 0).map_err(|e| if is(&e, "refused") { not_a_place() } else { e })?;
        let mut out = vec![];
        for l in all["lambdas"].as_array().ok_or_else(not_a_place)?.iter().filter(|l| l["state"] != "checking").take(EARLIER) {
            let same = known.iter().find(|k| ["name", "version", "changed"].iter().all(|f| k[f] == l[f]) && k["waits"] == waits(l));
            let one = match same {
                Some(k) => {
                    let mut k = k.clone();
                    k.as_object_mut().map(|o| ["id", "connection", "title"].map(|f| o.remove(f)));
                    k
                }
                None => match self.lambda(cx, text(l, "name")) {
                    // removed in this moment
                    Err(e) if is(&e, "gone") => continue,
                    other => other?,
                },
            };
            out.push(one);
        }
        Ok(out)
    }
}
/// New code with a secret waits until its owner has tried it at its place.
fn waits(l: &Value) -> bool {
    l["state"] == "not_tried" && l["secrets"].as_array().is_some_and(|s| !s.is_empty())
}

/// The caller's own place of this connection. Of another person's there is neither an address nor a key.
fn place(cx: &Outbound, id: &str) -> Result<Place> {
    let all = cx.call("remote_lambdas.places", json!({}))?;
    let kept = all["places"].as_array().into_iter().flatten().find(|p| p["id"] == id).ok_or_else(not_connected)?;
    let key = cx.secret(id)?.ok_or_else(not_connected)?;
    Ok(Place { at: address(text(kept, "address"))?, key })
}
/// The list of connections hears of it; the work does not wait on that.
fn tell(cx: &Outbound, id: &str, e: Error) -> Error {
    if is(&e, "needs_key") {
        let _ = cx.import("connections", "connections.check", json!({"id": id}));
    }
    e
}
/// Ask a place for its list and write it down.
fn refresh(cx: &Outbound, id: &str) -> Result<()> {
    let known = cx.call("remote_lambdas.list", json!({}))?;
    let mine: Vec<Value> = known["lambdas"].as_array().into_iter().flatten().filter(|l| l["connection"] == id).cloned().collect();
    let all = place(cx, id)?.lambdas(cx, &mine)?;
    cx.call("remote_lambdas.note", json!({"connection": id, "lambdas": all, "all": true})).map(|_| ())
}

/// What is in `now` and was not in `then`.
fn more<'a>(now: &'a Value, then: &Value) -> Vec<&'a str> {
    let had = |x: &Value| then.as_array().is_some_and(|t| t.contains(x));
    now.as_array().into_iter().flatten().filter(|x| !had(x)).filter_map(Value::as_str).collect()
}

/// Begin the lambda that `id` stands for, and wait a while for its end.
fn call(cx: &Outbound, id: &str, input: Option<&Value>, wait: u64) -> Result<Value> {
    let yes = cx.call("remote_lambdas.get", json!({"id": id}))?;
    let (at, name) = (text(&yes, "connection"), text(&yes, "name"));
    let there = place(cx, at)?;
    let now = match there.lambda(cx, name) {
        Ok(l) => l,
        Err(e) => {
            if is(&e, "gone") {
                cx.call("remote_lambdas.note", json!({"connection": at, "lambdas": [], "gone": name}))?;
            }
            return Err(tell(cx, at, e));
        }
    };
    cx.call("remote_lambdas.note", json!({"connection": at, "lambdas": [now]}))?;
    let (reach, secrets) = (more(&now["reach"], &yes["reach"]), more(&now["secrets"], &yes["secrets"]));
    if !reach.is_empty() || !secrets.is_empty() {
        let mut wants = vec![];
        if !reach.is_empty() {
            wants.push(format!("call {}", reach.join(", ")));
        }
        if !secrets.is_empty() {
            wants.push(format!("use your secret {}", secrets.join(", ")));
        }
        return Err(refusal(Category::Denied, "wants_more", &format!("{name} was not called. It now wants to {}. Allow it again if that is right", wants.join(" and "))));
    }
    // the very version that was looked at, whatever comes in meanwhile
    let mut order = json!({"name": name, "version": now["version"]});
    if let Some(i) = input {
        order["input"] = i.clone();
    }
    let mut out = json!({"connection": at, "name": name, "version": now["version"], "place": shown(&there.at)});
    let run = match there.ask(cx, "lambdas.call", order, 0) {
        Ok(b) => b,
        // it was sent, and nobody said what became of it: it is not sent again
        Err(e) if is(&e, "away") || is(&e, "not_a_place") => {
            unknown(&mut out, &there, &format!("{name} was called"), "ran", "Its runs");
            return Ok(out);
        }
        Err(e) => return Err(tell(cx, at, e)),
    };
    out["first"] = json!(run["first"] == true);
    begun(cx, &there, out, &run["run"], wait)
}

/// The code of a lambda with all that belongs to it: of one version, or of the newest, which is the one to change.
fn code(cx: &Outbound, i: &Value) -> Result<Value> {
    let (at, name) = (text(i, "connection"), text(i, "name"));
    let there = place(cx, at)?;
    let get = |version: Option<&Value>| {
        let mut one = json!({"name": name});
        if let Some(v) = version {
            one["version"] = v.clone();
        }
        there.ask(cx, "lambdas.get", one, 0).map_err(|e| tell(cx, at, e))
    };
    let mut l = get(i.get("version"))?;
    if i.get("version").is_none() && l["newer"]["version"].is_u64() {
        if l["newer"]["state"] == "checking" {
            return Err(refusal(Category::Conflict, "checking", "A new version of it is being looked at. Try again in a moment"));
        }
        l = get(Some(&l["newer"]["version"]))?;
    }
    if !l["code"].is_string() || !l["version"].is_u64() {
        return Err(not_a_place());
    }
    let mut out = json!({"connection": at, "place": shown(&there.at), "name": name, "secrets": secrets_of(&l)});
    for k in ["about", "version", "state", "used", "runtime", "code", "packages", "reach", "limits", "shape", "example"] {
        if let Some(v) = l.get(k) {
            out[k] = v.clone();
        }
    }
    Ok(out)
}
fn secrets_of(l: &Value) -> Value {
    l["secrets"].as_array().into_iter().flatten().map(|s| s["name"].clone()).filter(Value::is_string).collect()
}

/// It was sent, and nobody said what became of it: it is not sent again.
fn unknown(out: &mut Value, there: &Place, what: &str, whether: &str, more: &str) {
    out["state"] = json!("unknown");
    out["why"] = json!(format!("The line broke while {what}. Nobody here knows whether it {whether}, so it was not sent again. {more} at {} show it", shown(&there.at)));
}
/// Follow what has begun there for a while. From here on nothing may look as if it had not begun.
fn begun(cx: &Outbound, there: &Place, mut out: Value, run: &Value, wait: u64) -> Result<Value> {
    let run = run.as_str().ok_or_else(not_a_place)?;
    out["run"] = json!(run);
    let _ = cx.import("connections", "connections.touch", json!({"id": out["connection"]}));
    match look(cx, there, run, wait) {
        Ok(l) => l.as_object().into_iter().flatten().for_each(|(k, v)| out[k] = v.clone()),
        Err(_) => out["state"] = json!("working"),
    }
    Ok(out)
}
/// Run code there once. It reaches no address, whatever it names.
fn attempt(cx: &Outbound, i: &Value) -> Result<Value> {
    let at = text(i, "connection");
    let there = place(cx, at)?;
    let mut order = json!({"runtime": i["runtime"], "code": i["code"], "reach": []});
    for k in ["packages", "input", "files", "limits"] {
        if let Some(v) = i.get(k) {
            order[k] = v.clone();
        }
    }
    let mut out = json!({"connection": at, "place": shown(&there.at)});
    match there.ask(cx, "code_runs.start", order, 0) {
        Ok(b) => begun(cx, &there, out, &b["run"], wait(i)),
        Err(e) if is(&e, "away") || is(&e, "not_a_place") => {
            unknown(&mut out, &there, "code was sent to be tried", "ran", "The runs");
            Ok(out)
        }
        Err(e) => Err(tell(cx, at, e)),
    }
}
/// Keep code there: a new lambda, or the version after the one it was made from. Then what is not named stays as it was in that one.
fn save(cx: &Outbound, i: &Value) -> Result<Value> {
    let (at, name) = (text(i, "connection"), text(i, "name"));
    let there = place(cx, at)?;
    let mut order = i.clone();
    if let Some(o) = order.as_object_mut() {
        o.retain(|k, _| !["connection", "wait_ms"].contains(&k.as_str()));
    }
    if let Some(after) = i.get("after") {
        let old = there.ask(cx, "lambdas.get", json!({"name": name, "version": after}), 0).map_err(|e| tell(cx, at, e))?;
        let same = old["runtime"] == i["runtime"];
        for k in ["packages", "reach", "limits", "example", "shape"] {
            // packages belong to a language; the shape belongs to its example
            let stays = match k {
                "packages" => same,
                "shape" => i.get("example").is_none(),
                _ => true,
            };
            if let (true, None, Some(v)) = (stays, i.get(k), old.get(k)) {
                order[k] = v.clone();
            }
        }
        if i.get("secrets").is_none() {
            order["secrets"] = secrets_of(&old);
        }
    } else {
        order["new"] = json!(true);
    }
    let mut out = json!({"connection": at, "name": name, "place": shown(&there.at)});
    match there.ask(cx, "lambdas.save", order, 0) {
        Ok(s) => {
            out["version"] = s["version"].clone();
            begun(cx, &there, out, &s["run"], wait(i))
        }
        Err(e) if is(&e, "away") || is(&e, "not_a_place") => {
            unknown(&mut out, &there, &format!("{name} was sent to be kept"), "is kept", "The lambdas");
            Ok(out)
        }
        Err(e) => Err(tell(cx, at, e)),
    }
}

/// Where a run is, with its answer when it ended.
fn look(cx: &Outbound, there: &Place, run: &str, wait: u64) -> Result<Value> {
    let state = |a: &Value| a["state"].as_str().map(String::from).ok_or_else(not_a_place);
    let now = state(&there.ask(cx, "code_runs.look", json!({"run": run, "from": END, "wait_ms": wait}), wait)?)?;
    if !over(&now) {
        return Ok(json!({"state": if now == "waiting" { "waiting" } else { "working" }}));
    }
    let a = there.ask(cx, "code_runs.look", json!({"run": run, "from": 0, "wait_ms": 0}), 0)?;
    let known = ["done", "failed", "stopped"].into_iter().find(|s| a["state"] == *s).unwrap_or("unknown");
    let mut out = json!({"state": known, "ms": a["ms"].as_u64().unwrap_or(0), "place": shown(&there.at)});
    if let Some(answer) = a.get("answer").filter(|a| !a.is_null()) {
        let whole = written(answer);
        out["cut"] = json!(whole.len() > ANSWER);
        out["answer"] = if whole.len() > ANSWER { json!(head(&whole, ANSWER)) } else { answer.clone() };
    }
    if !text(&a, "log").is_empty() {
        out["log"] = json!(tail(text(&a, "log"), LOG));
    }
    if let Some(why) = a["why"].as_str() {
        out["why"] = json!(tail(why, LOG));
    }
    let files: Vec<Value> = a["files"].as_array().into_iter().flatten().filter_map(made).collect();
    if !files.is_empty() {
        out["files"] = json!(files);
    }
    Ok(out)
}

/// What is said of a file that a run handed back.
fn made(f: &Value) -> Option<Value> {
    let known = f["name"].is_string() && f["type"].is_string() && f["size"].is_u64() && f["pieces"].is_u64();
    known.then(|| json!({"name": f["name"], "type": f["type"], "size": f["size"], "pieces": f["pieces"]}))
}
/// One piece of such a file.
fn file(cx: &Outbound, i: &Value) -> Result<Value> {
    let at = text(i, "connection");
    let got = place(cx, at)?.ask(cx, "code_runs.file", json!({"run": i["run"], "name": i["name"], "index": i["index"].as_u64().unwrap_or(0)}), 0).map_err(|e| tell(cx, at, e))?;
    let mut out = made(&got).filter(|_| got["data"].is_string()).ok_or_else(not_a_place)?;
    out["data"] = got["data"].clone();
    Ok(out)
}

/// Call it and stay until it is over. Only the looking is ever done again.
fn to_the_end(cx: &Outbound, id: &str, input: Option<&Value>) -> Result<Value> {
    let begun = Instant::now();
    let mut a = call(cx, id, input, WAIT)?;
    let (at, run) = (text(&a, "connection").to_string(), text(&a, "run").to_string());
    let mut heard = Instant::now();
    let left = |why: &str| refusal(Category::Unsupported, "failed", &format!("{why}. How it ended is shown there: run {run}"));
    while !over(text(&a, "state")) {
        if cx.is_stopping() {
            return Err(left("This instance was switched off while the lambda was at work"));
        }
        if begun.elapsed() > LONGEST {
            return Err(left("It takes too long to wait for"));
        }
        match place(cx, &at).and_then(|p| look(cx, &p, &run, WAIT)) {
            Ok(l) => (a, heard) = (l, Instant::now()),
            Err(e) if heard.elapsed() > SILENT => return Err(left(&e.message)),
            Err(_) => std::thread::sleep(Duration::from_secs(2)),
        }
    }
    Ok(a)
}
fn act(cx: &Outbound, i: &Value) -> Result<Value> {
    let id = text(i, "lambda");
    let name = cx.call("remote_lambdas.get", json!({"id": id}))?["name"].clone();
    let given = text(i, "json").trim();
    let input = if given.is_empty() { Ok(None) } else { serde_json::from_str::<Value>(given).map(Some).map_err(|e| refusal(Category::Invalid, "not_json", &format!("The input is not JSON: {e}"))) };
    let end = input.and_then(|input| to_the_end(cx, id, input.as_ref())).and_then(|a| match text(&a, "state") {
        "done" => Ok(written(&a["answer"])),
        "stopped" => Err(refusal(Category::Unsupported, "failed", "It was stopped")),
        _ => Err(refusal(Category::Unsupported, "failed", if text(&a, "why").is_empty() { "It did not end well, and nobody knows why" } else { text(&a, "why") })),
    });
    let (ok, words) = match &end {
        Ok(w) => (true, w.as_str()),
        Err(e) => (false, e.message.as_str()),
    };
    cx.call("remote_lambdas.tell", json!({"name": name, "ok": ok, "words": head(words, TOLD)}))?;
    end.map(|_| json!({}))
}

fn view(d: &Doc) -> Value {
    let mut v = json!({"id": d.id});
    for k in ["connection", "name", "about", "shape", "example", "reach", "secrets", "version", "changed", "waits"] {
        if let Some(x) = d.body.get(k) {
            v[k] = x.clone();
        }
    }
    v["title"] = json!(titled(&v));
    v
}
/// Its name with what a yes to it allows, for a list to pick from.
fn titled(l: &Value) -> String {
    let words = |k: &str| l[k].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
    let (reach, secrets) = (words("reach"), words("secrets"));
    let uses = if secrets.is_empty() { String::new() } else { format!(", uses your secret {secrets}") };
    format!("{}: calls {}{uses}", text(l, "name"), if reach.is_empty() { "no address" } else { &reach })
}
/// Everything known of the lambdas of a place, the latest first.
fn of_place(tx: &Tx, connection: &str) -> Result<Vec<Doc>> {
    Ok(tx.query(KNOWN, &Query::new().eq("connection", connection).limit(5000))?.items)
}
/// Write down what a place has now. A lambda keeps its id while it reaches the same; what it was before stays, so that an earlier yes can
/// still be compared.
fn note(tx: &mut Tx, i: &Value) -> Result<Value> {
    let connection = text(i, "connection");
    tx.get(PLACES, connection)?.filter(|d| !d.deleted).ok_or_else(not_connected)?;
    let (docs, now) = (of_place(tx, connection)?, tx.now());
    let mut current = vec![];
    for l in i["lambdas"].as_array().into_iter().flatten() {
        let mut body = l.clone();
        (body["connection"], body["now"], body["at"]) = (json!(connection), json!(true), json!(now));
        let same = docs.iter().find(|d| ["name", "reach", "secrets"].iter().all(|k| d.body[k] == l[k]));
        current.push(match same {
            Some(d) => {
                tx.put(KNOWN, &d.id, body, Expect::Any)?;
                d.id.clone()
            }
            None => tx.create(KNOWN, body)?.id,
        });
    }
    let named = |d: &Doc| i["all"] == true || i["gone"] == d.body["name"] || i["lambdas"].as_array().into_iter().flatten().any(|l| l["name"] == d.body["name"]);
    let mut earlier = vec![];
    for d in docs.into_iter().filter(|d| !current.contains(&d.id)) {
        if d.body["now"] == true && named(&d) {
            let mut body = d.body.clone();
            (body["now"], body["at"]) = (json!(false), json!(now));
            tx.put(KNOWN, &d.id, body, Expect::Any)?;
            earlier.push((now, d.id));
        } else if d.body["now"] != true {
            earlier.push((d.body["at"].as_i64().unwrap_or(0), d.id));
        }
    }
    earlier.sort_by_key(|e| std::cmp::Reverse(e.0));
    for (_, id) in earlier.into_iter().skip(EARLIER) {
        tx.delete(KNOWN, &id)?;
    }
    Ok(json!({}))
}

pub struct RemoteLambdas;

impl Plugin for RemoteLambdas {
    fn manifest(&self) -> Manifest {
        manifest::manifest()
    }
    fn bind(&self, b: &mut Bindings) {
        for point in ["connections.kind", "actions.action", "triggers.event"] {
            b.provide(point, |_, _| Ok(json!({})));
        }
        b.op("remote_lambdas.list", |tx, _| {
            let mut all: Vec<Value> = tx.query(KNOWN, &Query::new().limit(5000))?.items.iter().filter(|d| d.body["now"] == true).map(view).collect();
            all.sort_by_key(|l| text(l, "name").to_string());
            Ok(json!({"lambdas": all}))
        });
        b.op("remote_lambdas.get", |tx, i| Ok(view(&tx.get(KNOWN, text(&i, "id"))?.filter(|d| !d.deleted).ok_or_else(none)?)));
        b.op("remote_lambdas.places", |tx, _| Ok(json!({"places": tx.query(PLACES, &Query::new().limit(200))?.items.iter().map(|d| json!({"id": d.id, "address": d.body["address"]})).collect::<Vec<_>>()})));
        b.op("remote_lambdas.note", |tx, i| note(tx, &i));
        b.op("remote_lambdas.tell", |tx, i| {
            let me = tx.who().subject.clone();
            let ok = i["ok"] == true;
            let mut data = json!({"to": me, "name": i["name"]});
            data[if ok { "answer" } else { "why" }] = i["words"].clone();
            tx.emit(if ok { "remote_lambdas.answered" } else { "remote_lambdas.failed" }, Audience::subject(&me), data)?;
            Ok(json!({}))
        });
        b.outbound("remote_lambdas.refresh", |cx, _| {
            let places = cx.call("remote_lambdas.places", json!({}))?;
            let mut away = vec![];
            for p in places["places"].as_array().into_iter().flatten() {
                let id = text(p, "id");
                if let Err(e) = refresh(cx, id).map_err(|e| tell(cx, id, e)) {
                    away.push(json!({"connection": id, "message": e.message}));
                }
            }
            Ok(json!({"away": away}))
        });
        b.outbound("remote_lambdas.call", |cx, i| call(cx, text(&i, "lambda"), i.get("input"), wait(&i)));
        b.outbound("remote_lambdas.code", |cx, i| code(cx, &i));
        b.outbound("remote_lambdas.try", |cx, i| attempt(cx, &i));
        b.outbound("remote_lambdas.file", |cx, i| file(cx, &i));
        b.outbound("remote_lambdas.save", |cx, i| save(cx, &i));
        b.outbound("remote_lambdas.look", |cx, i| {
            let (id, run) = (text(&i, "connection"), text(&i, "run"));
            let mut a = look(cx, &place(cx, id)?, run, wait(&i)).map_err(|e| tell(cx, id, e))?;
            (a["connection"], a["run"]) = (json!(id), json!(run));
            Ok(a)
        });
        b.outbound("remote_lambdas.stop", |cx, i| {
            let id = text(&i, "connection");
            place(cx, id)?.ask(cx, "code_runs.stop", json!({"run": i["run"]}), 0).map_err(|e| tell(cx, id, e))?;
            Ok(json!({}))
        });
        b.outbound("remote_lambdas.do", |cx, i| act(cx, &i));
        b.outbound("remote_lambdas.connect", |cx, i| {
            let (at, key) = (address(text(&i["fields"], "address"))?, text(&i["fields"], "key").trim());
            let bad = || refusal(Category::Invalid, "bad_key", "This key is not accepted there");
            if key.is_empty() || !key.chars().all(|c| c.is_ascii_graphic()) {
                return Err(bad());
            }
            let there = Place { at, key: key.into() };
            let all = there.lambdas(cx, &[]).map_err(|e| if is(&e, "needs_key") { bad() } else { e })?;
            cx.call("remote_lambdas.keep", json!({"id": i["id"], "address": there.at.as_str(), "key": key}))?;
            cx.call("remote_lambdas.note", json!({"connection": i["id"], "lambdas": all, "all": true}))?;
            Ok(json!({"account": shown(&there.at), "status": "active"}))
        });
        b.outbound("remote_lambdas.check", |cx, i| {
            let id = text(&i, "id");
            let places = cx.call("remote_lambdas.places", json!({}))?;
            let kept = places["places"].as_array().into_iter().flatten().find(|p| p["id"] == id).ok_or_else(|| Error::not_found("place"))?;
            let account = shown(&address(text(kept, "address"))?);
            Ok(match refresh(cx, id) {
                Ok(()) => json!({"account": account, "status": "active"}),
                Err(e) => json!({"account": account, "status": if is(&e, "needs_key") || is(&e, "not_connected") { "needs_key" } else { "error" }, "message": e.message}),
            })
        });
        b.op("remote_lambdas.keep", |tx, i| {
            let id = text(&i, "id");
            tx.put(PLACES, id, json!({"address": address(text(&i, "address"))?.as_str()}), Expect::Absent)?;
            tx.set_secret(id, text(&i, "key"))?;
            Ok(json!({}))
        });
        b.op("remote_lambdas.disconnect", |tx, i| {
            let id = text(&i, "id");
            tx.delete_secret(id)?;
            for d in of_place(tx, id)? {
                tx.delete(KNOWN, &d.id)?;
            }
            if !tx.delete(PLACES, id)? {
                return Err(Error::not_found("place"));
            }
            Ok(json!({}))
        });
    }
}
