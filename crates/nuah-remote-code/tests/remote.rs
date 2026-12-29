// SPDX-License-Identifier: Apache-2.0
//! Ada connects a place that runs code with a key of her own, and the code of her page runs there. Nobody else runs anything with that key,
//! and it goes nowhere but to that place. The place is made up, and answers in the words of `@nuah/code-runs`.
use base64::{engine::general_purpose::STANDARD, Engine};
use nuah_adapters::*;
use nuah_connections::Connections;
use nuah_editor::Editor;
use nuah_kernel::*;
use nuah_remote_code::RemoteCode;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const PLACE: &str = "https://runs.example.com";
/// Made up for these tests.
const KEY: &str = "pretend-key-of-ada";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n and the rest";
const CODE: &str = "print('hello')";

/// The place: what a run comes to, how often it is still at work before that, and all it was asked.
struct Place {
    ends: Value,
    files: Vec<(&'static str, &'static str, Vec<u8>)>,
    busy: usize,
    /// It takes the key no longer.
    closed: bool,
    away: bool,
    /// Instead of any answer of a Nuah instance.
    says: Option<(u16, String)>,
    asked: Vec<(NetRequest, Value)>,
}
#[derive(Clone)]
struct World(Arc<Mutex<Place>>);
impl World {
    fn answer(&self, op: &str, i: &Value) -> std::result::Result<Value, Value> {
        let mut p = self.0.lock().unwrap();
        Ok(match op {
            "code_runs.list" => json!({"runs": []}),
            "code_runs.start" => json!({"run": "run-1"}),
            "code_runs.look" if p.busy > 0 => {
                p.busy -= 1;
                json!({"run": "run-1", "state": "working", "log": "", "next": 0, "cut": false})
            }
            "code_runs.look" => {
                let mut end = json!({"run": "run-1", "state": "done", "log": "", "next": 0, "cut": false, "ms": 230});
                for (k, v) in p.ends.as_object().unwrap() {
                    end[k] = v.clone();
                }
                end["files"] = p.files.iter().map(|(n, t, b)| json!({"name": n, "type": t, "size": b.len(), "pieces": b.chunks(8).count()})).collect();
                // like the real one: only what comes after the place asked from
                let log = end["log"].as_str().unwrap().to_string();
                end["log"] = json!(log[(i["from"].as_u64().unwrap_or(0) as usize).min(log.len())..]);
                end
            }
            "code_runs.file" => {
                let (n, t, b) = p.files.iter().find(|f| i["name"] == f.0).expect("a file that is there");
                let piece = b.chunks(8).nth(i["index"].as_u64().unwrap_or(0) as usize).expect("a piece that is there");
                json!({"name": n, "type": t, "size": b.len(), "pieces": b.chunks(8).count(), "data": STANDARD.encode(piece)})
            }
            other => return Err(json!({"category": "not_found", "message": format!("no operation {other}")})),
        })
    }
}
impl Net for World {
    fn name(&self) -> &str {
        "@test/world"
    }
    fn fetch(&self, r: &NetRequest) -> Result<NetResponse> {
        let input: Value = serde_json::from_slice(r.body.as_deref().unwrap_or(b"null")).unwrap();
        let (away, closed, says) = {
            let mut p = self.0.lock().unwrap();
            p.asked.push((r.clone(), input.clone()));
            (p.away, p.closed, p.says.clone())
        };
        if away {
            return Err(Error::internal(format!("no route to {}", r.url)));
        }
        let key = r.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case("authorization")).map(|(_, v)| v.as_str());
        let (status, body) = match says {
            Some((s, b)) => (s, b),
            // a place without manners repeats the key it was given
            None if closed || key != Some(&format!("Bearer {KEY}")) => (401, json!({"ok": false, "error": {"category": "unauthenticated", "message": format!("I do not know {key:?}")}}).to_string()),
            None => match self.answer(r.url.strip_prefix(&format!("{PLACE}/link/call/")).unwrap_or_else(|| panic!("nobody lives at {}", r.url)), &input) {
                Ok(out) => (200, json!({"ok": true, "output": out}).to_string()),
                Err(e) => (404, json!({"ok": false, "error": e}).to_string()),
            },
        };
        Ok(NetResponse { status, url: r.url.clone(), headers: vec![], body: body.into_bytes(), truncated: false })
    }
}
impl Plugin for World {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/world", "version": "1", "fills": "net"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Net(Arc::new(self.clone()))))
    }
}

struct Rig(Core, World);
impl Rig {
    fn new() -> Rig {
        static N: AtomicUsize = AtomicUsize::new(0);
        let world = World(Arc::new(Mutex::new(Place { ends: json!({"log": "hello\n", "answer": "hello"}), files: vec![], busy: 0, closed: false, away: false, says: None, asked: vec![] })));
        let all: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyRoles), Arc::new(StdClock), Arc::new(StdIds), Arc::new(SecretsFile), Arc::new(world.clone()), Arc::new(Editor), Arc::new(Connections), Arc::new(RemoteCode)];
        let mut p = Profile { name: "t".into(), enabled: all.iter().map(|p| p.manifest().id).collect(), ..Default::default() };
        let key = std::env::temp_dir().join(format!("nuah-remote-code-{}-{}.key", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        p.settings.insert("@nuah/secrets-file".into(), json!({"key_file": key}));
        p.grants.insert("@nuah/remote-code".into(), ["net", "secrets", "call:@nuah/connections:connections.for", "call:@nuah/connections:connections.touch", "call:@nuah/connections:connections.check"].map(String::from).to_vec());
        p.grants.insert("@nuah/connections".into(), ["emit", "call:@nuah/remote-code:remote_code.connect", "call:@nuah/remote-code:remote_code.check", "call:@nuah/remote-code:remote_code.disconnect"].map(String::from).to_vec());
        let core = Core::start(&Distribution { name: "t".into(), catalog: Catalog(all), profile: p }).unwrap_or_else(|p| panic!("{p:#?}"));
        Rig(core, world)
    }
    fn place(&self, f: impl FnOnce(&mut Place)) {
        f(&mut self.1 .0.lock().unwrap())
    }
    fn call(&self, who: (&str, &str), op: &str, i: Value) -> Result<Value> {
        self.0.call_as(&Identity::new(who.0, who.0, &[who.1]), op, i, None).map(|r| r.output)
    }
    fn connect(&self, address: &str, key: &str) -> Result<Value> {
        self.call(ADA, "connections.connect", json!({"kind": "runs-code", "fields": {"address": address, "key": key}})).map(|o| o["connection"].clone())
    }
    fn connected() -> Rig {
        let r = Rig::new();
        r.connect(PLACE, KEY).unwrap();
        r
    }
    fn run(&self) -> Result<Value> {
        self.call(ADA, "remote_code.run", json!({"language": "python", "source": CODE}))
    }
    fn asked(&self, op: &str) -> Vec<Value> {
        self.1 .0.lock().unwrap().asked.iter().filter(|(r, _)| r.url.ends_with(&format!("/link/call/{op}"))).map(|(_, i)| i.clone()).collect()
    }
}
const ADA: (&str, &str) = ("ada", "member");
const SAM: (&str, &str) = ("sam", "member");

#[test]
fn a_block_runs_and_shows_text_and_picture() {
    let r = Rig::connected();
    r.place(|p| p.files = vec![("chart.png", "image/png", PNG.to_vec())]);
    let got = r.run().unwrap();
    assert_eq!(got["result"], json!({"ok": true, "stdout": "hello\n", "stderr": "", "files": [{"name": "chart.png", "type": "image/png", "data": STANDARD.encode(PNG)}], "ms": 230}));
    // the place gets the code as it is, and nothing about the page or the person
    assert_eq!(r.asked("code_runs.start"), [json!({"runtime": "python", "code": CODE})]);
}

#[test]
fn what_main_returns_is_shown_after_what_it_printed() {
    let r = Rig::connected();
    r.place(|p| p.ends = json!({"log": "working on it\n", "answer": {"sum": 3}}));
    assert_eq!(r.run().unwrap()["result"]["stdout"], "working on it\n{\n  \"sum\": 3\n}\n");
}

#[test]
fn the_editor_lists_it_as_what_runs_python() {
    let r = Rig::new();
    let out = r.call(ADA, "editor.elements", json!({})).unwrap();
    assert_eq!((&out["runners"][0]["plugin"], &out["runners"][0]["languages"]), (&json!("@nuah/remote-code"), &json!(["python"])));
    assert!(r.0.browser_file("@nuah/remote-code", "index.js").is_some());
}

#[test]
fn without_a_connection_it_says_what_to_do() {
    let r = Rig::new();
    let e = r.run().unwrap_err();
    assert_eq!((e.reason.as_deref(), e.message.as_str()), (Some("remote_code.not_connected"), "Connect a place that runs code in Settings"));
    assert!(r.1 .0.lock().unwrap().asked.is_empty());
}

#[test]
fn the_key_never_reaches_the_browser() {
    let r = Rig::new();
    let mut seen = vec![r.connect(PLACE, KEY).unwrap().to_string(), r.run().unwrap().to_string()];
    for op in ["connections.list", "connections.kinds"] {
        seen.push(r.call(ADA, op, json!({})).unwrap().to_string());
    }
    let id = r.call(ADA, "connections.list", json!({})).unwrap()["connections"][0]["id"].clone();
    // also when the place repeats it in what it says
    r.place(|p| p.closed = true);
    seen.push(format!("{:?}", r.run().unwrap_err()));
    seen.push(r.call(ADA, "connections.check", json!({"id": id})).unwrap().to_string());
    r.place(|p| (p.closed, p.ends) = (false, json!({"state": "failed", "log": KEY, "why": KEY})));
    // it takes the key again, and the list has to hear of that first
    seen.push(r.call(ADA, "connections.check", json!({"id": id})).unwrap().to_string());
    seen.push(r.run().unwrap().to_string());
    r.place(|p| p.away = true);
    seen.push(format!("{:?}", r.run().unwrap_err()));
    r.call(ADA, "remote_code.connect", json!({"id": "other", "fields": {"address": PLACE, "key": KEY}})).map_err(|e| seen.push(format!("{e:?}"))).unwrap_err();
    for s in seen {
        assert!(!s.contains(KEY), "{s}");
    }
    // it goes to its own place, is not passed on by a redirect, and never stands in an address or a body
    for (q, _) in &r.1 .0.lock().unwrap().asked {
        assert!(q.url.starts_with(&format!("{PLACE}/link/call/")) && !q.follow && !q.url.contains(KEY));
        assert!(!String::from_utf8_lossy(q.body.as_deref().unwrap_or_default()).contains(KEY));
    }
}

#[test]
fn somebody_who_may_only_read_the_page_cannot_run_it() {
    let r = Rig::connected();
    // who has no right to change anything here is refused, and so is a visitor of a shared page
    let i = json!({"language": "python", "source": CODE});
    assert_eq!(r.call(("vic", "viewer"), "remote_code.run", i.clone()).unwrap_err().category, Category::Denied);
    let nobody = r.0.call(CallRequest { credential: None, op: "remote_code.run".into(), input: i.clone(), key: None, contract: None }).map(|_| ()).unwrap_err();
    assert!([Category::Denied, Category::Unauthenticated].contains(&nobody.category));
    // and another member runs nothing with Ada's key, not even by the names of her connection and run
    assert_eq!(r.call(SAM, "remote_code.run", i).unwrap_err().reason.as_deref(), Some("remote_code.not_connected"));
    let id = r.call(ADA, "connections.list", json!({})).unwrap()["connections"][0]["id"].clone();
    let e = r.call(SAM, "remote_code.look", json!({"connection": id, "run": "run-1"})).unwrap_err();
    assert_eq!(e.reason.as_deref(), Some("remote_code.not_connected"));
    assert_eq!(r.call(SAM, "remote_code.check", json!({"id": id})).unwrap_err().category, Category::NotFound);
    assert!(r.asked("code_runs.start").is_empty());
}

#[test]
fn a_run_that_ends_at_a_limit_says_which() {
    let r = Rig::connected();
    r.place(|p| p.ends = json!({"state": "failed", "log": "begun\n", "limit": "memory", "reason": "limit", "why": "It reached its limit of memory: 512 MB"}));
    let got = r.run().unwrap()["result"].clone();
    assert_eq!((&got["ok"], &got["stdout"], &got["stderr"]), (&json!(false), &json!("begun\n"), &json!("It reached its limit of memory: 512 MB\n")));
}

#[test]
fn a_long_run_is_followed_and_begun_once() {
    let r = Rig::connected();
    r.place(|p| p.busy = 1);
    let first = r.run().unwrap();
    assert!(first["result"].is_null(), "no request stays open for as long as a run may take");
    let at = json!({"connection": first["connection"], "run": first["run"]});
    assert_eq!(r.call(ADA, "remote_code.look", at.clone()).unwrap()["result"]["stdout"], "hello\n");
    assert_eq!(r.asked("code_runs.start").len(), 1, "it is not begun again");
    // at most 50 seconds at the other side
    assert!(r.asked("code_runs.look").iter().all(|i| i["wait_ms"].as_u64().unwrap_or(0) <= 50_000));
}

#[test]
fn a_package_that_is_missing_is_told_with_the_lines_that_name_it() {
    let r = Rig::connected();
    r.place(|p| p.ends = json!({"state": "failed", "reason": "error", "why": "Traceback (most recent call last):\nModuleNotFoundError: No module named 'pandas'"}));
    let said = r.run().unwrap()["result"]["stderr"].as_str().unwrap().to_string();
    assert!(said.contains("# /// script\n# dependencies = [\"pandas\"]\n# ///"), "{said}");
}

#[test]
fn only_pictures_come_along_and_the_rest_is_named() {
    let r = Rig::connected();
    r.place(|p| p.files = vec![("a.png", "image/png", PNG.to_vec()), ("drawing.svg", "image/svg+xml", b"<svg onload=x>".to_vec()), ("data.csv", "text/csv", b"1,2".to_vec()), ("huge.png", "image/png", vec![0; 9 << 20])]);
    let got = r.run().unwrap()["result"].clone();
    let names: Vec<&str> = got["files"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["a.png"]);
    let said = got["stderr"].as_str().unwrap();
    assert!(["drawing.svg", "data.csv", "huge.png", "runs.example.com"].iter().all(|n| said.contains(n)), "{said}");
}

#[test]
fn only_a_place_that_runs_code_is_connected_and_only_over_https() {
    let r = Rig::new();
    let why = |a: &str, k: &str| r.connect(a, k).unwrap_err().reason.unwrap_or_default();
    for bad in ["http://runs.example.com", "ftp://runs.example.com", "https://ada:pw@runs.example.com", "https://runs.example.com/?key=1", "not an address"] {
        assert_eq!(why(bad, KEY), "remote_code.bad_address", "{bad}");
    }
    assert!(r.1 .0.lock().unwrap().asked.is_empty(), "nothing is sent to an address that is refused");
    assert_eq!(why(PLACE, "wrong"), "remote_code.bad_key");
    assert_eq!(why(PLACE, "two words"), "remote_code.bad_key");
    r.place(|p| p.says = Some((200, "<html>a shop</html>".into())));
    assert_eq!(why(PLACE, KEY), "remote_code.not_a_place");
    r.place(|p| (p.says, p.away) = (None, true));
    assert_eq!(why(PLACE, KEY), "remote_code.away");
    assert_eq!(r.0.stored_secrets().unwrap().all, 0);
    r.place(|p| p.away = false);
    // the way people type it
    let c = r.connect(" runs.example.com/ ", KEY).unwrap();
    assert_eq!((&c["account"], &c["status"]), (&json!("runs.example.com"), &json!("active")));
}

#[test]
fn a_key_that_ended_shows_in_the_list_and_removing_forgets_it() {
    let r = Rig::connected();
    r.place(|p| p.closed = true);
    assert_eq!(r.run().unwrap_err().reason.as_deref(), Some("remote_code.needs_key"));
    let c = r.call(ADA, "connections.list", json!({})).unwrap()["connections"][0].clone();
    assert_eq!(c["status"], "needs_key");
    r.call(ADA, "connections.disconnect", json!({"id": c["id"]})).unwrap();
    assert_eq!(r.0.stored_secrets().unwrap().all, 0);
}
