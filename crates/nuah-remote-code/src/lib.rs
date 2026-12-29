// SPDX-License-Identifier: Apache-2.0
//! `@nuah/remote-code`: a Runner ([ADR 0096]) whose code runs at another Nuah instance, one with `@nuah/code-runs`. Each person connects that
//! place with a key of their own; the key is their secret here, goes only to that address over https, and never to a browser. The code is
//! passed on and not kept.
//!
//! [ADR 0096]: https://docs.addaui.com/nuah/adr/0096-running-code-is-a-capability-with-a-replaceable-runner-in-the-browser-first-on-the-server-only-in-a-separate-sandboxed-process/

mod manifest;

use base64::{engine::general_purpose::STANDARD, Engine};
use nuah_kernel::*;
use serde_json::{json, Value};
use url::Url;

const FILES: &[(&str, &[u8])] = include!("../browser/files.rs");
pub(crate) const KEPT: &str = "remote_code.places";
/// The id of the kind of connection.
pub(crate) const KIND: &str = "runs-code";
/// The languages of a page, and what the place calls them.
pub(crate) const LANGUAGES: &[(&str, &str)] = &[("python", "python")];
/// Pictures a page can show. An SVG may hold code, so it is not one of them.
const PICTURES: [&str; 4] = ["image/png", "image/jpeg", "image/gif", "image/webp"];
/// The most pictures of one run, and their bytes together.
const MOST: usize = 20;
const ROOM: usize = 8 << 20;
/// How long one request waits for the end, in milliseconds: less than the minute after which a proxy gives up.
const WAIT: u64 = 40_000;
/// A place in the log that is never reached: the place then answers at the end, not at each line.
const END: u64 = 1 << 50;

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn refusal(category: Category, why: &str, says: &str) -> Error {
    Error::reason(category, &format!("remote_code.{why}"), says)
}
fn not_connected() -> Error {
    refusal(Category::Denied, "not_connected", "Connect a place that runs code in Settings")
}
fn not_a_place() -> Error {
    refusal(Category::Unsupported, "not_a_place", "Nothing at this address runs code")
}

/// The address as it is kept: https, and nothing in it that could hold a key.
fn address(given: &str) -> Result<Url> {
    let bad = |why: &str| Error::invalid("address", why).with_reason("remote_code.bad_address");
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
        let mut q = NetRequest::get(&format!("{}/link/call/{op}", self.at.as_str().trim_end_matches('/')))
            .header("authorization", &format!("Bearer {}", self.key))
            .header("content-type", "application/json")
            .header("x-nuah-face", "remote-code");
        (q.method, q.body, q.follow) = ("POST".into(), Some(input.to_string().into_bytes()), false);
        (q.max_bytes, q.timeout_ms) = (16 << 20, wait + 15_000);
        // the network may repeat the address in its words, so they are not passed on
        let got = cx.net()?.fetch(&q).map_err(|_| refusal(Category::Unsupported, "away", "The place that runs code cannot be reached"))?;
        if got.status == 401 {
            return Err(refusal(Category::Denied, "needs_key", "The place that runs code no longer accepts your key. Connect it again in Settings"));
        }
        let mut said: Value = serde_json::from_slice(&got.body).map_err(|_| not_a_place())?;
        self.hide(&mut said);
        if said["ok"] == true {
            return Ok(said["output"].take());
        }
        match text(&said["error"], "message") {
            "" => Err(not_a_place()),
            m => Err(refusal(Category::Unsupported, "refused", &format!("The place that runs code refused: {}", m.chars().take(500).collect::<String>()))),
        }
    }
    fn hide(&self, v: &mut Value) {
        match v {
            Value::String(s) if s.contains(&self.key) => *s = s.replace(&self.key, "[key]"),
            Value::Array(a) => a.iter_mut().for_each(|x| self.hide(x)),
            Value::Object(o) => o.values_mut().for_each(|x| self.hide(x)),
            _ => {}
        }
    }
    /// Whether code runs there with this key: its list of runs is asked for, and nothing is begun.
    fn holds(&self, cx: &Outbound) -> Result<()> {
        let runs = self.ask(cx, "code_runs.list", json!({}), 0).map_err(|e| if e.reason.as_deref() == Some("remote_code.refused") { not_a_place() } else { e })?;
        runs["runs"].is_array().then_some(()).ok_or_else(not_a_place)
    }
    /// The bytes of a file there.
    fn file(&self, cx: &Outbound, run: &str, f: &Value) -> Result<Vec<u8>> {
        let (mut bytes, mut index) = (vec![], 0);
        while index < f["pieces"].as_u64().unwrap_or(1) {
            let p = self.ask(cx, "code_runs.file", json!({"run": run, "name": f["name"], "index": index}), 0)?;
            bytes.extend(STANDARD.decode(text(&p, "data")).map_err(|_| not_a_place())?);
            // the size it named is not taken on trust
            if bytes.len() > ROOM {
                return Err(not_a_place());
            }
            index += 1;
        }
        Ok(bytes)
    }
}

/// The caller's own place of this connection. Of another person's there is neither an address nor a key.
fn place(cx: &Outbound, id: &str) -> Result<Place> {
    let kept = cx.call("remote_code.get", json!({"id": id})).map_err(|e| if e.category == Category::NotFound { not_connected() } else { e })?;
    let key = cx.secret(id)?.ok_or_else(not_connected)?;
    Ok(Place { at: address(text(&kept, "address"))?, key })
}
/// The list of connections hears of it; the run does not wait on that.
fn tell(cx: &Outbound, id: &str, e: Error) -> Error {
    if e.reason.as_deref() == Some("remote_code.needs_key") {
        let _ = cx.import("connections", "connections.check", json!({"id": id}));
    }
    e
}

fn run(cx: &Outbound, i: &Value) -> Result<Value> {
    let language = LANGUAGES.iter().find(|l| i["language"] == l.0).ok_or_else(|| refusal(Category::Unsupported, "no_language", "This language does not run there"))?;
    let found = cx.import("connections", "connections.for", json!({"kind": KIND}))?;
    let id = found["connection"]["id"].as_str().ok_or_else(not_connected)?;
    let there = place(cx, id)?;
    let begun = there.ask(cx, "code_runs.start", json!({"runtime": language.1, "code": i["source"]}), 0).map_err(|e| tell(cx, id, e))?;
    let run = begun["run"].as_str().ok_or_else(not_a_place)?;
    let _ = cx.import("connections", "connections.touch", json!({"id": id}));
    let at = json!({"connection": id, "run": run});
    // it has begun: from here on nothing may look as if it had not
    Ok(look(cx, &there, id, run).unwrap_or(at))
}

/// Where a run is, with its result when it ended.
fn look(cx: &Outbound, there: &Place, id: &str, run: &str) -> Result<Value> {
    let mut out = json!({"connection": id, "run": run});
    let going = |a: &Value| ["waiting", "working"].contains(&text(a, "state"));
    if going(&there.ask(cx, "code_runs.look", json!({"run": run, "from": END, "wait_ms": WAIT}), WAIT)?) {
        return Ok(out);
    }
    let a = there.ask(cx, "code_runs.look", json!({"run": run, "from": 0, "wait_ms": 0}), 0)?;
    if !a["state"].is_string() {
        return Err(not_a_place());
    }
    out["result"] = result(cx, there, run, &a);
    Ok(out)
}

/// A run that ended, as the result of a Runner.
fn result(cx: &Outbound, there: &Place, run: &str, a: &Value) -> Value {
    let ok = a["state"] == "done";
    let line = |s: &str| if s.is_empty() || s.ends_with('\n') { s.to_string() } else { format!("{s}\n") };
    let mut stdout = line(text(a, "log"));
    let answer = match &a["answer"] {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => serde_json::to_string_pretty(other).unwrap_or_default(),
    };
    // without a `main`, what was printed is the answer
    if answer.trim_end() != stdout.trim_end() {
        stdout += &line(&answer);
    }
    let mut stderr = String::new();
    if !ok {
        let why = text(a, "why");
        stderr += &line(if why.is_empty() { "It did not end well, and nobody knows why" } else { why });
        stderr += &hint(why);
    }
    if a["cut"] == true {
        stderr += "It printed more than is kept.\n";
    }
    let (mut files, mut left, mut room) = (vec![], vec![], ROOM);
    for f in a["files"].as_array().into_iter().flatten() {
        let fits = PICTURES.contains(&text(f, "type")) && files.len() < MOST && f["size"].as_u64().is_some_and(|s| s <= room as u64);
        match fits.then(|| there.file(cx, run, f)).and_then(|b| b.ok()).filter(|b| b.len() <= room) {
            Some(b) => {
                room -= b.len();
                files.push(json!({"name": f["name"], "type": f["type"], "data": STANDARD.encode(b)}));
            }
            None => left.push(text(f, "name")),
        }
    }
    if !left.is_empty() {
        stderr += &format!("Not shown here: {}. For some days it is at {}, run {run}.\n", left.join(", "), shown(&there.at));
    }
    json!({"ok": ok, "stdout": stdout, "stderr": stderr, "files": files, "ms": a["ms"].as_u64().unwrap_or(0)})
}

/// How a package is named, when that is what was missing.
fn hint(why: &str) -> String {
    let module = why.split_once("No module named '").and_then(|(_, r)| r.split(['\'', '.']).next()).filter(|m| !m.is_empty());
    module.map_or(String::new(), |m| format!("\nName the packages at the top of the code:\n# /// script\n# dependencies = [\"{m}\"]\n# ///\n"))
}

pub struct RemoteCode;

impl Plugin for RemoteCode {
    fn manifest(&self) -> Manifest {
        manifest::manifest()
    }
    fn browser_files(&self) -> &'static [(&'static str, &'static [u8])] {
        FILES
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("connections.kind", |_, _| Ok(json!({})));
        b.outbound("remote_code.run", |cx, i| run(cx, &i));
        b.outbound("remote_code.look", |cx, i| {
            let id = text(&i, "connection");
            look(cx, &place(cx, id)?, id, text(&i, "run")).map_err(|e| tell(cx, id, e))
        });
        b.outbound("remote_code.connect", |cx, i| {
            let (at, key) = (address(text(&i["fields"], "address"))?, text(&i["fields"], "key").trim());
            let bad = || refusal(Category::Invalid, "bad_key", "This key is not accepted there");
            if key.is_empty() || !key.chars().all(|c| c.is_ascii_graphic()) {
                return Err(bad());
            }
            let there = Place { at, key: key.into() };
            there.holds(cx).map_err(|e| if e.reason.as_deref() == Some("remote_code.needs_key") { bad() } else { e })?;
            cx.call("remote_code.keep", json!({"id": i["id"], "address": there.at.as_str(), "key": key}))?;
            Ok(json!({"account": shown(&there.at), "status": "active"}))
        });
        b.outbound("remote_code.check", |cx, i| {
            let id = text(&i, "id");
            let kept = cx.call("remote_code.get", json!({"id": id}))?;
            let account = shown(&address(text(&kept, "address"))?);
            let how = |status: &str, e: Error| json!({"account": account, "status": status, "message": e.message});
            Ok(match place(cx, id).and_then(|p| p.holds(cx)) {
                Ok(()) => json!({"account": account, "status": "active"}),
                Err(e) if matches!(e.reason.as_deref(), Some("remote_code.needs_key" | "remote_code.not_connected")) => how("needs_key", e),
                Err(e) => how("error", e),
            })
        });
        b.op("remote_code.get", |tx, i| {
            let d = tx.get(KEPT, text(&i, "id"))?.filter(|d| !d.deleted).ok_or_else(|| Error::not_found("place"))?;
            Ok(json!({"address": d.body["address"]}))
        });
        b.op("remote_code.keep", |tx, i| {
            let id = text(&i, "id");
            tx.put(KEPT, id, json!({"address": address(text(&i, "address"))?.as_str()}), Expect::Absent)?;
            tx.set_secret(id, text(&i, "key"))?;
            Ok(json!({}))
        });
        b.op("remote_code.disconnect", |tx, i| {
            let id = text(&i, "id");
            tx.delete_secret(id)?;
            if !tx.delete(KEPT, id)? {
                return Err(Error::not_found("place"));
            }
            Ok(json!({}))
        });
    }
}
