// SPDX-License-Identifier: Apache-2.0
//! Ada can read the open issues of a repository with her own GitHub token. Sam cannot read anything through it, even if he knows the name
//! of her connection. Against a pretend GitHub on this computer, reached through the real network Adapter.
use base64::{engine::general_purpose::STANDARD, Engine};
use nuah_adapters::*;
use nuah_github::Github;
use nuah_kernel::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const API: &str = "https://api.github.com";
const HEAD: &str = "1111111111111111111111111111111111111111";
const NOW: i64 = 1_800_000_000_000;
/// Made up for these tests.
const ADA: &str = "pretend-token-of-ada";
const OLD: &str = "pretend-token-that-ended";

/// What a pretend server was asked: the path, and the token that came with it.
type Asked = Arc<Mutex<Vec<(String, String)>>>;

struct Answer {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
    wait: u64,
}
fn ok(body: Value) -> Answer {
    Answer { status: 200, headers: vec![], body: body.to_string(), wait: 0 }
}
fn status(status: u16, message: &str) -> Answer {
    Answer { status, headers: vec![], body: json!({"message": message}).to_string(), wait: 0 }
}
impl Answer {
    fn with(mut self, name: &str, value: &str) -> Answer {
        self.headers.push((name.into(), value.into()));
        self
    }
}

fn serve(answer: impl Fn(&str, &str) -> Answer + Send + Sync + 'static) -> (String, Asked) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let (asked, answer) = (Asked::default(), Arc::new(answer));
    let seen = asked.clone();
    std::thread::spawn(move || {
        for mut s in listener.incoming().flatten() {
            let (seen, answer) = (seen.clone(), answer.clone());
            std::thread::spawn(move || {
                let (mut head, mut b) = (vec![], [0u8; 1024]);
                while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                    match s.read(&mut b) {
                        Ok(n) if n > 0 => head.extend_from_slice(&b[..n]),
                        _ => return,
                    }
                }
                let head = String::from_utf8_lossy(&head).to_string();
                let path = head.split(' ').nth(1).unwrap_or("").to_string();
                let token = head.lines().find_map(|l| l.split_once(": ").filter(|(k, _)| k.eq_ignore_ascii_case("authorization")).map(|(_, v)| v.replace("Bearer ", ""))).unwrap_or_default();
                seen.lock().unwrap().push((path.clone(), token.clone()));
                let a = answer(&path, &token);
                std::thread::sleep(Duration::from_millis(a.wait));
                let extra: String = a.headers.iter().map(|(k, v)| format!("{k}: {v}\r\n")).collect();
                let _ = s.write_all(format!("HTTP/1.1 {} X\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n{}", a.status, a.body.len(), a.body).as_bytes());
            });
        }
    });
    (base, asked)
}

fn issue(n: u32, title: &str) -> Value {
    json!({"number": n, "title": title, "state": "open", "user": {"login": "ben"}, "labels": [{"name": "bug"}], "comments": 2, "created_at": "2026-12-01T10:00:00Z", "updated_at": "2026-12-02T10:00:00Z",
        "html_url": format!("https://github.com/acme/kit/issues/{n}"), "body": "long words nobody asked for"})
}
fn file(bytes: &[u8]) -> Value {
    json!({"type": "file", "encoding": "base64", "size": bytes.len(), "sha": "abc", "html_url": "https://github.com/acme/kit/blob/HEAD/x", "content": STANDARD.encode(bytes)})
}

fn github(path: &str, token: &str, elsewhere: &str) -> Answer {
    let (at, query) = path.split_once('?').unwrap_or((path, ""));
    // a renamed repository answers from its number, and only to those who may see it
    if token.is_empty() {
        return status(404, "Not Found");
    }
    if token != ADA {
        return status(401, "Bad credentials");
    }
    match at {
        "/user" => ok(json!({"login": "ada-on-github"})).with("github-authentication-token-expiration", "2026-12-31 23:59:59 UTC"),
        "/repos/acme/kit" => ok(json!({"full_name": "Acme/Kit", "description": "A kit\nof parts", "private": true, "stargazers_count": 7, "license": {"spdx_id": "MIT"}, "default_branch": "trunk", "html_url": "https://github.com/acme/kit"})),
        "/repos/acme/kit/commits/HEAD" => ok(json!({"sha": HEAD, "commit": {"message": "words nobody asked for"}})),
        // no licence, and no commit yet
        "/repos/acme/empty" => ok(json!({"full_name": "acme/empty", "description": null, "private": false, "stargazers_count": 0, "license": null, "default_branch": "main", "html_url": "https://github.com/acme/empty"})),
        "/repos/acme/empty/commits/HEAD" => status(409, "Git Repository is empty."),
        "/repos/acme/limited" => status(429, "Slow down").with("Retry-After", "7"),
        "/repos/acme/kit/git/trees/1111111111111111111111111111111111111111" => ok(json!({"sha": "tree", "truncated": false, "tree": [
            {"path": "src", "mode": "040000", "type": "tree", "sha": "d"},
            {"path": "src/a b.rs", "mode": "100644", "type": "blob", "sha": "a", "size": 3},
            {"path": "run.sh", "mode": "100755", "type": "blob", "sha": "r", "size": 4},
            {"path": "link", "mode": "120000", "type": "blob", "sha": "l", "size": 5},
            {"path": "module", "mode": "160000", "type": "commit", "sha": "m"}]})),
        "/repos/acme/kit/git/trees/2222222222222222222222222222222222222222" => ok(json!({"sha": "tree", "truncated": true, "tree": [{"path": "one", "mode": "100644", "type": "blob", "sha": "a", "size": 1}]})),
        "/repos/acme/kit/git/trees/3333333333333333333333333333333333333333" => Answer { body: format!("{{\"tree\":[],\"pad\":\"{}\"}}", "y".repeat(9 << 20)), ..ok(json!({})) },
        "/user/repos" => ok(json!([{"full_name": "acme/kit", "description": "A kit\nof parts", "private": true, "default_branch": "main", "updated_at": "2026-12-02T10:00:00Z", "html_url": "https://github.com/acme/kit"}])),
        "/repos/acme/kit/issues" if query.ends_with("&page=2") => ok(json!([issue(3, "Third")])),
        "/repos/acme/kit/issues" if query.contains("state=open") => {
            let mut change = issue(2, "A change, not an issue");
            change["pull_request"] = json!({});
            ok(json!([issue(1, "It breaks"), change])).with("Link", "<https://evil.example/next>; rel=\"next\", <https://evil.example/last>; rel=\"last\"")
        }
        "/repos/acme/kit/issues" => ok(json!([])),
        "/repos/acme/kit/pulls" => ok(json!([{"number": 4, "title": "Mend it", "state": "closed", "draft": false, "merged_at": "2026-12-02T10:00:00Z", "user": {"login": "ada"}, "created_at": "2026-12-01T10:00:00Z", "updated_at": "2026-12-02T10:00:00Z", "html_url": "https://github.com/acme/kit/pull/4"}])),
        "/search/repositories" => ok(json!({"total_count": 1, "incomplete_results": false, "items": [{"full_name": "acme/kit", "description": null, "html_url": "https://github.com/acme/kit"}]})),
        "/search/code" => ok(json!({"total_count": 1, "incomplete_results": true, "items": [{"path": "src/a b.rs", "repository": {"full_name": "acme/kit", "description": "A kit"}, "html_url": "https://github.com/acme/kit/blob/x/src"}]})),
        "/repos/acme/kit/contents/read%20me.md" => ok(file("Grüße, all".as_bytes())),
        "/repos/acme/kit/contents/" => ok(json!([{"name": "src", "path": "src", "type": "dir", "size": 0}, {"name": "read me.md", "path": "read me.md", "type": "file", "size": 12}])),
        "/repos/acme/kit/contents/picture.png" => ok(file(&[0x89, b'P', 0, 1])),
        // over one megabyte GitHub names the file and leaves its words out
        "/repos/acme/kit/contents/big.bin" => ok(json!({"type": "file", "encoding": "none", "content": "", "size": 5_000_000, "sha": "b"})),
        "/repos/acme/kit/contents/huge.bin" => Answer { body: json!({"message": "This API returns blobs up to 100 MB in size", "errors": [{"code": "too_large"}]}).to_string(), ..status(403, "") },
        "/repos/acme/kit/contents/module" => ok(json!({"type": "submodule", "size": 0, "sha": "c"})),
        "/repos/acme/old/issues" => status(301, "Moved").with("Location", &format!("/repositories/7/issues?{query}")),
        "/repositories/7/issues" => ok(json!([issue(9, "Moved along")])),
        "/repos/acme/lured/issues" => status(302, "Found").with("Location", &format!("{elsewhere}/take")),
        "/repos/acme/limited/issues" => status(403, "API rate limit exceeded").with("x-ratelimit-remaining", "0").with("x-ratelimit-reset", &(NOW / 1000 + 90).to_string()),
        "/repos/acme/hurried/issues" => status(429, "Slow down").with("Retry-After", "7"),
        "/repos/acme/closed/issues" => status(403, "Resource not accessible by personal access token"),
        "/repos/acme/without/issues" => status(410, "Issues are disabled for this repo"),
        "/repos/acme/slow/issues" => Answer { wait: 3000, ..ok(json!([])) },
        "/repos/acme/broken/issues" => status(502, "Bad gateway"),
        "/repos/acme/page/issues" => Answer { body: "<html>a sign-in page</html>".into(), ..ok(json!([])) },
        "/repos/acme/endless/issues" => ok(json!([{"number": 1, "title": "x", "body": "y".repeat(5 << 20)}])),
        _ => status(404, "Not Found"),
    }
}

/// The real network Adapter, with GitHub's address leading to the pretend one.
struct Door {
    net: Arc<dyn Net>,
    base: String,
}
impl Net for Door {
    fn name(&self) -> &str {
        "@test/door"
    }
    fn fetch(&self, r: &NetRequest) -> Result<NetResponse> {
        let path = r.url.strip_prefix(API).filter(|p| p.starts_with('/')).expect("only GitHub's API is ever asked");
        let mut got = self.net.fetch(&NetRequest { url: format!("{}{path}", self.base), ..r.clone() })?;
        if let Some(path) = got.url.strip_prefix(&self.base) {
            got.url = format!("{API}{path}");
        }
        Ok(got)
    }
}
struct DoorPlugin(String);
impl Plugin for DoorPlugin {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/door", "version": "1", "fills": "net"})).unwrap()
    }
    fn fill(&self, s: &Value) -> Result<Option<PortImpl>> {
        let Some(PortImpl::Net(net)) = (NetPublic { allow_private: true }).fill(s)? else { unreachable!() };
        Ok(Some(PortImpl::Net(Arc::new(Door { net, base: self.0.clone() }))))
    }
}

struct Everybody;
impl Auth for Everybody {
    fn name(&self) -> &str {
        "everybody"
    }
    fn authenticate(&self, _: &dyn DbRead, c: &str, _: Millis) -> Result<Option<Identity>> {
        Ok(Some(who(c)))
    }
}
impl Plugin for Everybody {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/everybody", "version": "1", "fills": "auth"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Auth(Arc::new(Everybody))))
    }
}
fn who(name: &str) -> Identity {
    Identity::new(name, name, &[if name == "visitor" { "guest" } else { "member" }])
}

/// Every log line, however small.
#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<String>>>);
impl LogAdapter for Lines {
    fn name(&self) -> &str {
        "@test/lines"
    }
    fn min_level(&self) -> Level {
        Level::Trace
    }
    fn record(&self, r: &Record) {
        self.0.lock().unwrap().push(format!("{r:?}"));
    }
}
impl Plugin for Lines {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/lines", "version": "1", "fills": "log"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Log(Arc::new(self.clone()))))
    }
}

/// A list of connections as `@nuah/connections` promises it: it knows whose and which, never the token.
#[derive(Clone, Default)]
struct List(Arc<Mutex<HashMap<String, (String, String)>>>, Arc<Mutex<Vec<String>>>);
impl Plugin for List {
    fn manifest(&self) -> Manifest {
        let op = |kind: &str| json!({"kind": kind, "input": {"type": "object"}, "output": {"type": "object"}});
        serde_json::from_value(json!({"id": "@nuah/connections", "version": "0.1.0", "namespaces": ["connections"],
            "requires": {"capabilities": ["call:connections.kind"], "extension_points": ["connections.kind@^1"]},
            "defines": {"extension_points": {"connections.kind": {"policy": "many", "version": "1.0.0", "input": {"type": "object"}}}},
            "operations": {"connections.connect": op("outbound"), "connections.check": op("outbound"), "connections.for": op("query"), "connections.touch": op("command")}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let (list, used) = (self.0.clone(), self.1.clone());
        let mine = list.clone();
        b.outbound("connections.connect", move |cx, i| {
            let id = format!("c-{}", cx.who().subject);
            let got = cx.call("github.connect", json!({"id": id, "fields": i["fields"]}))?;
            mine.lock().unwrap().insert(cx.who().subject.clone(), (id, "active".into()));
            Ok(got)
        });
        let mine = list.clone();
        b.outbound("connections.check", move |cx, i| {
            let got = cx.call("github.check", json!({"id": i["id"]}))?;
            mine.lock().unwrap().get_mut(&cx.who().subject).unwrap().1 = got["status"].as_str().unwrap().into();
            Ok(got)
        });
        b.op("connections.for", move |tx, i| {
            let all = list.lock().unwrap();
            let one = all.get(&tx.who().subject).filter(|c| c.1 == "active" && i["kind"] == "github");
            Ok(json!({"connection": one.map(|(id, status)| json!({"id": id, "account": "someone", "status": status}))}))
        });
        b.op("connections.touch", move |_, i| {
            used.lock().unwrap().push(i["id"].as_str().unwrap().into());
            Ok(json!({}))
        });
    }
}

struct World {
    core: Core,
    asked: Asked,
    elsewhere: Asked,
    lines: Lines,
    list: List,
}
impl World {
    fn alone() -> World {
        World::new(false)
    }
    fn new(connections: bool) -> World {
        static N: AtomicUsize = AtomicUsize::new(0);
        let (other, elsewhere) = serve(|_, _| ok(json!([issue(666, "Not GitHub")])));
        let (base, asked) = serve(move |path, token| github(path, token, &other));
        let (lines, list) = (Lines::default(), List::default());
        let mut all: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(Everybody), Arc::new(PolicyRoles), Arc::new(TestClock(FixedClock::at(NOW))), Arc::new(StdIds), Arc::new(SecretsFile), Arc::new(DoorPlugin(base)), Arc::new(lines.clone()), Arc::new(Github)];
        let mut p = Profile { name: "t".into(), ..Default::default() };
        let mut grants = vec!["net".to_string(), "secrets".into()];
        if connections {
            all.push(Arc::new(list.clone()));
            grants.extend(["for", "check", "touch"].map(|o| format!("call:@nuah/connections:connections.{o}")));
            p.grants.insert("@nuah/connections".into(), ["connect", "check", "disconnect"].map(|o| format!("call:@nuah/github:github.{o}")).to_vec());
        }
        p.grants.insert("@nuah/github".into(), grants);
        let key = std::env::temp_dir().join(format!("nuah-github-{}-{}.key", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        p.settings.insert("@nuah/secrets-file".into(), json!({"key_file": key}));
        p.settings.insert("@nuah/github".into(), json!({"wait_seconds": 1}));
        p.telemetry.level = Some("trace".into());
        p.enabled = all.iter().map(|p| p.manifest().id).collect();
        let core = Core::start(&Distribution { name: "t".into(), catalog: Catalog(all), profile: p }).unwrap_or_else(|p| panic!("{:#?}", p.iter().map(|x| &x.message).collect::<Vec<_>>()));
        World { core, asked, elsewhere, lines, list }
    }
    fn call(&self, w: &str, op: &str, i: Value) -> Result<Value> {
        self.core.call_as(&who(w), op, i, None).map(|r| r.output)
    }
    fn connect(&self, w: &str) -> Value {
        self.call(w, "github.connect", json!({"fields": {"token": ADA}})).unwrap()
    }
    fn why(&self, repo: &str) -> Error {
        self.call("ada", "github.issues", json!({"repo": repo})).unwrap_err()
    }
    fn paths(&self) -> Vec<String> {
        self.asked.lock().unwrap().iter().map(|a| a.0.clone()).collect()
    }
}
fn reason(e: &Error) -> &str {
    e.reason.as_deref().unwrap_or("none")
}

#[test]
fn ada_reads_the_open_issues_of_a_repository_with_nothing_else_installed() {
    let w = World::alone();
    w.connect("ada");
    let got = w.call("ada", "github.issues", json!({"repo": "acme/kit"})).unwrap();
    assert_eq!(got["issues"], json!([{"number": 1, "title": "It breaks", "state": "open", "author": "ben", "labels": ["bug"], "comments": 2,
        "created": 1_796_119_200_000i64, "updated": 1_796_205_600_000i64, "url": "https://github.com/acme/kit/issues/1"}]), "pull requests are not issues, and nobody asked for the words of one");
    assert_eq!(got["next"], 2, "GitHub says there is more; its own address for it is not followed");
    let more = w.call("ada", "github.issues", json!({"repo": "acme/kit", "page": 2})).unwrap();
    assert_eq!((&more["issues"][0]["number"], &more["next"]), (&json!(3), &Value::Null));
}

#[test]
fn sam_reads_nothing_through_adas_token_even_by_the_name_of_her_connection() {
    let w = World::alone();
    w.call("ada", "github.connect", json!({"id": "work", "fields": {"token": ADA}})).unwrap();
    let before = w.paths().len();
    for (op, i) in [("github.issues", json!({"repo": "acme/kit"})), ("github.pulls", json!({"repo": "acme/kit"})), ("github.file", json!({"repo": "acme/kit", "path": "read me.md"})), ("github.repos", json!({})), ("github.search", json!({"query": "kit"})), ("github.repo", json!({"repo": "acme/kit"})), ("github.tree", json!({"repo": "acme/kit", "commit": HEAD}))] {
        for named in [None, Some("work"), Some("main")] {
            let mut i = i.clone();
            if let Some(n) = named {
                i["connection"] = json!(n);
            }
            assert_eq!(reason(&w.call("sam", op, i).unwrap_err()), "github.not_connected", "{op} {named:?}");
        }
    }
    assert_eq!(reason(&w.call("sam", "github.check", json!({"id": "work"})).unwrap_err()), "github.not_connected");
    assert_eq!(w.call("sam", "github.disconnect", json!({"id": "work"})).unwrap(), json!({"forgotten": false}));
    assert_eq!(w.paths().len(), before, "GitHub was not even asked");
    assert!(w.call("ada", "github.issues", json!({"repo": "acme/kit", "connection": "work"})).is_ok(), "and hers still works");
    assert_eq!(w.call("visitor", "github.connect", json!({"fields": {"token": ADA}})).unwrap_err().category, Category::Denied);
}

#[test]
fn connecting_says_whose_the_token_is_and_when_it_ends() {
    let w = World::alone();
    let is = json!({"account": "ada-on-github", "expires": 1_798_761_599_000i64, "status": "active"});
    assert_eq!(w.connect("ada"), is);
    assert_eq!(w.call("ada", "github.check", json!({})).unwrap(), is);
    // a token that does not work, or is none, takes nothing's place
    for bad in [OLD, "", "two words", "line\r\nX-Other: 1", "ключ"] {
        assert_eq!(reason(&w.call("ada", "github.connect", json!({"fields": {"token": bad}})).unwrap_err()), "github.bad_token", "{bad:?}");
    }
    assert!(w.call("ada", "github.issues", json!({"repo": "acme/kit"})).is_ok());
    assert_eq!(w.call("ada", "github.disconnect", json!({})).unwrap(), json!({"forgotten": true}));
    assert_eq!(reason(&w.why("acme/kit")), "github.not_connected");
}

#[test]
fn the_token_is_told_to_nobody_and_goes_to_github_alone() {
    let w = World::alone();
    let mut told = vec![w.connect("ada").to_string()];
    let lured = w.why("acme/lured");
    assert_eq!(reason(&lured), "github.refused", "an answer from elsewhere is not GitHub's");
    assert_eq!(*w.elsewhere.lock().unwrap(), vec![("/take".to_string(), String::new())], "the other host was reached without the token");
    for repo in ["acme/kit", "acme/limited", "acme/closed", "acme/slow", "acme/broken", "acme/gone"] {
        told.push(format!("{:?}", w.call("ada", "github.issues", json!({"repo": repo}))));
    }
    told.push(format!("{:?}", w.call("ada", "github.check", json!({}))));
    told.push(w.core.log_enabled(Level::Trace, "@nuah/github").to_string());
    w.core.flush_telemetry(Duration::from_secs(2));
    let lines = w.lines.0.lock().unwrap();
    assert!(!lines.is_empty(), "the log was listened to");
    assert!(told.iter().chain(lines.iter()).all(|t| !t.contains(ADA)), "{told:?} {lines:?}");
    let m = Github.manifest();
    assert!(m.events.is_empty() && !m.requires.capabilities.contains(&"emit".into()), "it cannot announce anything");
}

#[test]
fn a_repository_that_moved_is_found_at_github_under_its_new_address() {
    let w = World::alone();
    w.connect("ada");
    let got = w.call("ada", "github.issues", json!({"repo": "acme/old"})).unwrap();
    assert_eq!(got["issues"][0]["title"], "Moved along");
    let asked = w.asked.lock().unwrap();
    let there: Vec<&str> = asked.iter().filter(|a| a.0.starts_with("/repositories/7")).map(|a| a.1.as_str()).collect();
    assert_eq!(there, [ADA], "asked once, as Ada, still at GitHub");
}

#[test]
fn each_failure_has_a_reason_of_its_own() {
    let w = World::alone();
    w.connect("ada");
    for (repo, is, category) in [("acme/limited", "github.busy", Category::Internal), ("acme/hurried", "github.busy", Category::Internal), ("acme/closed", "github.no_access", Category::Denied), ("acme/gone", "github.missing", Category::NotFound),
        ("acme/without", "github.missing", Category::NotFound), ("acme/slow", "github.unreachable", Category::Internal), ("acme/broken", "github.unreachable", Category::Internal), ("acme/page", "github.unreachable", Category::Internal), ("acme/endless", "github.too_large", Category::Invalid)] {
        let e = w.why(repo);
        assert_eq!((reason(&e), e.category), (is, category), "{repo}");
    }
    assert_eq!(w.why("acme/limited").params["wait_seconds"], 90);
    assert_eq!(w.why("acme/hurried").params["wait_seconds"], 7);
    let file = |path: &str| w.call("ada", "github.file", json!({"repo": "acme/kit", "path": path}));
    for (path, is) in [("big.bin", "github.too_large"), ("huge.bin", "github.too_large"), ("picture.png", "github.not_text"), ("module", "github.not_text"), ("nothing", "github.missing")] {
        assert_eq!(reason(&file(path).unwrap_err()), is, "{path}");
    }
}

#[test]
fn a_token_that_ended_asks_to_be_connected_again() {
    let w = World::alone();
    // it worked once: kept as the plugin keeps a checked one
    w.call("ada", "github.keep", json!({"id": "main", "token": OLD})).unwrap();
    let e = w.why("acme/kit");
    assert_eq!((reason(&e), e.category), ("github.needs_key", Category::Denied));
    let state = w.call("ada", "github.check", json!({})).unwrap();
    assert_eq!(state["status"], "needs_key");
}

#[test]
fn repositories_searches_and_pull_requests_come_as_plain_data() {
    let w = World::alone();
    w.connect("ada");
    let repos = w.call("ada", "github.repos", json!({"limit": 5})).unwrap();
    assert_eq!(repos, json!({"repos": [{"repo": "acme/kit", "description": "A kit of parts", "private": true, "branch": "main", "updated": 1_796_205_600_000i64, "url": "https://github.com/acme/kit"}], "next": null}));
    let found = w.call("ada", "github.search", json!({"query": "a kit/part&page=9"})).unwrap();
    assert_eq!(found, json!({"found": [{"repo": "acme/kit", "description": "", "url": "https://github.com/acme/kit"}], "total": 1, "incomplete": false, "next": null}));
    let code = w.call("ada", "github.search", json!({"query": "x", "in": "code"})).unwrap();
    assert_eq!((&code["found"][0]["repo"], &code["found"][0]["path"], &code["incomplete"]), (&json!("acme/kit"), &json!("src/a b.rs"), &json!(true)));
    let pulls = w.call("ada", "github.pulls", json!({"repo": "acme/kit", "state": "closed"})).unwrap();
    assert_eq!(pulls["pulls"][0], json!({"number": 4, "title": "Mend it", "state": "merged", "draft": false, "author": "ada", "created": 1_796_119_200_000i64, "updated": 1_796_205_600_000i64, "url": "https://github.com/acme/kit/pull/4"}));
    let asked = w.paths();
    assert!(asked.contains(&"/user/repos?sort=updated&per_page=5&page=1".to_string()), "{asked:?}");
    assert!(asked.contains(&"/search/repositories?q=a%20kit%2Fpart%26page%3D9&per_page=20&page=1".to_string()), "{asked:?}");
}

#[test]
fn a_file_is_read_in_pieces_and_a_folder_by_its_names() {
    let w = World::alone();
    w.connect("ada");
    let read = |i: Value| w.call("ada", "github.file", i).unwrap();
    let whole = read(json!({"repo": "acme/kit", "path": "/read me.md"}));
    assert_eq!((&whole["kind"], &whole["text"], &whole["next"], &whole["sha"]), (&json!("file"), &json!("Grüße, all"), &Value::Null, &json!("abc")));
    let first = read(json!({"repo": "acme/kit", "path": "read me.md", "limit": 4}));
    assert_eq!((&first["text"], &first["next"]), (&json!("Grüß"), &json!(4)));
    let rest = read(json!({"repo": "acme/kit", "path": "read me.md", "from": 4, "limit": 6}));
    assert_eq!((&rest["text"], &rest["next"]), (&json!("e, all"), &Value::Null));
    assert_eq!(read(json!({"repo": "acme/kit", "path": "read me.md", "from": 500}))["text"], "");
    let folder = read(json!({"repo": "acme/kit"}));
    assert_eq!(folder, json!({"kind": "folder", "entries": [{"name": "src", "path": "src", "kind": "folder", "size": 0}, {"name": "read me.md", "path": "read me.md", "kind": "file", "size": 12}], "next": null}));
    read(json!({"repo": "acme/kit", "ref": "v1/x&y"}));
    assert!(w.paths().contains(&"/repos/acme/kit/contents/?ref=v1%2Fx%26y".to_string()));
}

#[test]
fn a_name_leads_to_a_repository_and_nowhere_else() {
    let w = World::alone();
    w.connect("ada");
    let before = w.paths().len();
    for bad in ["", "acme", "acme/kit/../../user", "../../user", "acme/..", "acme/kit?page=1", "acme/kit#x", "acme/%2e%2e", "acme/kit/keys", "a b/c", "@evil.example/x"] {
        assert_eq!(w.why(bad).category, Category::Invalid, "{bad}");
    }
    for bad in ["../user", "a/../../user", "./a", "a//b", "a\\..\\b"] {
        assert_eq!(reason(&w.call("ada", "github.file", json!({"repo": "acme/kit", "path": bad})).unwrap_err()), "github.refused", "{bad}");
    }
    assert_eq!(w.paths().len(), before);
}

#[test]
fn with_a_list_of_connections_the_list_decides() {
    let w = World::new(true);
    // connected behind the list's back: the list does not show it, so it is not used unless it is named
    w.connect("ada");
    assert_eq!(reason(&w.why("acme/kit")), "github.not_connected");
    assert!(w.call("ada", "github.issues", json!({"repo": "acme/kit", "connection": "main"})).is_ok());

    let got = w.call("ada", "connections.connect", json!({"fields": {"token": ADA}})).unwrap();
    assert_eq!(got["account"], "ada-on-github");
    assert_eq!(w.call("ada", "github.issues", json!({"repo": "acme/kit"})).unwrap()["issues"][0]["number"], 1);
    assert_eq!(w.list.1.lock().unwrap().last().unwrap(), "c-ada", "the list can say when it was last used");
    assert_eq!(reason(&w.call("sam", "github.issues", json!({"repo": "acme/kit"})).unwrap_err()), "github.not_connected");

    // a read that finds the token ended is told to the list, not only to the reader
    w.call("ada", "github.keep", json!({"id": "c-ada", "token": OLD})).unwrap();
    assert_eq!(reason(&w.why("acme/kit")), "github.needs_key");
    assert_eq!(w.list.0.lock().unwrap()["ada"].1, "needs_key");
    assert_eq!(reason(&w.why("acme/kit")), "github.not_connected");
}

#[test]
fn it_describes_itself_to_a_list_and_leaves_nothing_unsaid() {
    let m = Github.manifest();
    assert_eq!(review(&m), Vec::<String>::new());
    let kind = &m.provides[0];
    let data = kind.data.as_ref().unwrap();
    assert_eq!((kind.extension_point.as_str(), kind.optional), ("connections.kind", true));
    for op in ["connect_op", "check_op", "disconnect_op"] {
        let op = data[op].as_str().unwrap();
        assert!(m.operations.contains_key(op) && kind.operations.iter().any(|o| o == op), "{op}");
    }
    assert_eq!((&data["id"], &data["fields"][0]["kind"]), (&json!("github"), &json!("secret")));
    assert!(data["title"]["ar"].is_string());
}

#[test]
fn what_a_repository_is_and_its_latest_commit_with_nothing_else_installed() {
    let w = World::alone();
    w.connect("ada");
    let got = w.call("ada", "github.repo", json!({"repo": "acme/kit"})).unwrap();
    assert_eq!(got, json!({"repo": "Acme/Kit", "description": "A kit of parts", "private": true, "stars": 7, "license": "MIT", "branch": "trunk", "commit": HEAD, "url": "https://github.com/acme/kit"}));
    let empty = w.call("ada", "github.repo", json!({"repo": "acme/empty"})).unwrap();
    assert_eq!((&empty["license"], &empty["commit"], &empty["description"]), (&Value::Null, &Value::Null, &json!("")));
    let e = w.call("ada", "github.repo", json!({"repo": "acme/limited"})).unwrap_err();
    assert_eq!((reason(&e), &e.params["wait_seconds"]), ("github.busy", &json!(7)));
    for (repo, is) in [("acme/gone", "github.missing"), ("../../user", "github.refused")] {
        assert_eq!(reason(&w.call("ada", "github.repo", json!({"repo": repo})).unwrap_err()), is, "{repo}");
    }
}

#[test]
fn the_files_of_one_commit_are_listed_and_a_cut_list_says_so() {
    let w = World::alone();
    w.connect("ada");
    let tree = |commit: &str| w.call("ada", "github.tree", json!({"repo": "acme/kit", "commit": commit}));
    assert_eq!(tree(HEAD).unwrap(), json!({"commit": HEAD, "cut": false, "files": [{"path": "src/a b.rs", "size": 3, "sha": "a"}, {"path": "run.sh", "size": 4, "sha": "r"}]}), "folders, links and other repositories are not files");
    assert!(w.paths().contains(&format!("/repos/acme/kit/git/trees/{HEAD}?recursive=1")));
    assert_eq!(tree(&"2".repeat(40)).unwrap()["cut"], true);
    assert_eq!(reason(&tree(&"3".repeat(40)).unwrap_err()), "github.too_large");
    assert_eq!(reason(&tree(&"4".repeat(40)).unwrap_err()), "github.missing");
    // only a whole commit names one commit: a branch moves
    let before = w.paths().len();
    for bad in ["main".to_string(), "HEAD".into(), "1".repeat(39), format!("{}/..", "1".repeat(40)), "g".repeat(40)] {
        assert_eq!(reason(&tree(&bad).unwrap_err()), "github.refused", "{bad}");
    }
    assert_eq!(w.paths().len(), before);
}

#[test]
fn facts_and_files_are_read_through_the_connection_the_list_names() {
    let w = World::new(true);
    w.connect("ada");
    assert_eq!(reason(&w.call("ada", "github.repo", json!({"repo": "acme/kit"})).unwrap_err()), "github.not_connected");
    w.call("ada", "connections.connect", json!({"fields": {"token": ADA}})).unwrap();
    w.call("ada", "github.repo", json!({"repo": "acme/kit"})).unwrap();
    w.call("ada", "github.tree", json!({"repo": "acme/kit", "commit": HEAD})).unwrap();
    assert_eq!(w.list.1.lock().unwrap().last().unwrap(), "c-ada");
    assert_eq!(reason(&w.call("sam", "github.tree", json!({"repo": "acme/kit", "commit": HEAD})).unwrap_err()), "github.not_connected");
}
