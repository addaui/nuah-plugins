// SPDX-License-Identifier: Apache-2.0
//! Ada sets the app up, she and Ben sign in, and a pass opens one repository for as long as one send. Against a pretend GitHub on the
//! network Port, which checks the signature, the one-time codes and who may write.
use base64::{engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD}, Engine};
use nuah_adapters::*;
use nuah_github_app::GithubApp;
use nuah_kernel::*;
use serde_json::{json, Value};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

const START: i64 = 1_800_000_000_000;
const BACK: &str = "https://numas.example/";
const SECRET: &str = "pretend-client-secret";

/// A key made for this run of the tests; none is kept in the repository.
fn pem() -> &'static (String, Vec<u8>) {
    static PEM: OnceLock<(String, Vec<u8>)> = OnceLock::new();
    PEM.get_or_init(|| {
        let private = Command::new("openssl").args(["genrsa", "-traditional", "2048"]).output().expect("openssl makes the key of the tests").stdout;
        let private = String::from_utf8(private).unwrap();
        let body: String = private.lines().filter(|l| !l.starts_with("---")).collect();
        let pair = ring::rsa::KeyPair::from_der(&STANDARD.decode(body).unwrap()).unwrap();
        (private, pair.public().as_ref().to_vec())
    })
}

#[derive(Default)]
struct Hub {
    clock: Option<Arc<FixedClock>>,
    /// every request: method, address, authorization, body
    asked: Vec<(String, String, String, String)>,
    /// the refresh key that works now, by person
    renews: std::collections::HashMap<String, usize>,
    challenge: String,
    ended: Vec<String>,
    revoked: bool,
    installed: bool,
    down: bool,
    lure: bool,
    slow: bool,
}
type Shared = Arc<Mutex<Hub>>;

fn claims(auth: &str, now: i64) -> bool {
    let Some(t) = auth.strip_prefix("Bearer ") else { return false };
    let p: Vec<&str> = t.split('.').collect();
    if p.len() != 3 {
        return false;
    }
    let key = ring::signature::UnparsedPublicKey::new(&ring::signature::RSA_PKCS1_2048_8192_SHA256, &pem().1);
    let ok = key.verify(format!("{}.{}", p[0], p[1]).as_bytes(), &URL_SAFE_NO_PAD.decode(p[2]).unwrap()).is_ok();
    let c: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(p[1]).unwrap()).unwrap();
    let (iat, exp) = (c["iat"].as_i64().unwrap(), c["exp"].as_i64().unwrap());
    ok && c["iss"] == "Iv1.app" && iat <= now / 1000 && exp > now / 1000 && exp <= now / 1000 + 600
}

fn form(body: &str) -> std::collections::HashMap<String, String> {
    body.split('&').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.into(), v.replace("%2F", "/").replace("%3A", ":"))).collect()
}

fn github(h: &mut Hub, method: &str, url: &str, auth: &str, body: &str) -> (u16, Value) {
    let now = h.clock.as_ref().unwrap().now();
    let person = auth.strip_prefix("Bearer ghu_").and_then(|t| t.split('-').next()).map(String::from);
    if let Some(p) = &person {
        let turn: usize = auth.rsplit('-').next().unwrap().parse().unwrap();
        if h.revoked || h.renews.get(p) != Some(&turn) {
            return (401, json!({"message": "Bad credentials"}));
        }
    }
    let give = |h: &mut Hub, p: &str| {
        let n = h.renews.entry(p.into()).or_default();
        *n += 1;
        (200, json!({"access_token": format!("ghu_{p}-{n}"), "expires_in": 28800, "refresh_token": format!("ghr_{p}-{n}"), "refresh_token_expires_in": 15897600, "scope": "", "token_type": "bearer"}))
    };
    let repo = |name: &str, id: u64, push: bool| json!({"id": id, "full_name": name, "private": true, "default_branch": "main", "updated_at": "2026-12-02T10:00:00Z", "permissions": {"admin": false, "push": push, "pull": true}});
    match (method, url) {
        ("POST", "https://api.github.com/app-manifests/setup-code/conversions") => (201, json!({"id": 7, "slug": "numas-x", "name": "Numas x", "client_id": "Iv1.app", "client_secret": SECRET, "webhook_secret": null, "pem": pem().0, "owner": {"login": "ada-hub"}})),
        ("POST", "https://github.com/login/oauth/access_token") => {
            let f = form(body);
            if f["client_id"] != "Iv1.app" || f["client_secret"] != SECRET {
                return (200, json!({"error": "incorrect_client_credentials"}));
            }
            if f.get("grant_type").map(String::as_str) == Some("refresh_token") {
                let (p, n) = f["refresh_token"].strip_prefix("ghr_").unwrap().split_once('-').unwrap();
                return if h.renews.get(p) == Some(&n.parse().unwrap()) && !h.revoked { give(h, p) } else { (200, json!({"error": "bad_refresh_token"})) };
            }
            let hash = URL_SAFE_NO_PAD.encode(ring::digest::digest(&ring::digest::SHA256, f["code_verifier"].as_bytes()));
            match f["code"].strip_prefix("code-of-") {
                Some(p) if hash == h.challenge && f["redirect_uri"] == BACK => give(h, p),
                _ => (200, json!({"error": "bad_verification_code", "error_description": "secret words"})),
            }
        }
        ("GET", "https://api.github.com/user") => person.map_or((401, json!({})), |p| (200, json!({"login": format!("{p}-hub")}))),
        ("GET", u) if u.starts_with("https://api.github.com/user/installations?") => (200, json!({"total_count": 1, "installations": if h.installed && person.as_deref() != Some("cat") { json!([{"id": 55, "account": {"login": "ada-hub"}}]) } else { json!([]) }})),
        ("GET", u) if u.starts_with("https://api.github.com/user/installations/55/repositories?") => {
            let may = person.as_deref() == Some("ada");
            (200, json!({"total_count": 2, "repositories": [repo("ada-hub/shop", 101, may), repo("ada-hub/read-only", 102, false)]}))
        }
        ("GET", "https://api.github.com/repos/ada-hub/shop") if h.lure => (302, json!({})),
        ("GET", "https://api.github.com/repos/ada-hub/shop") => match person.as_deref() {
            Some("ada" | "cat") => (200, repo("ada-hub/shop", 101, true)),
            Some(_) => (200, repo("ada-hub/shop", 101, false)),
            None => (401, json!({})),
        },
        ("GET", "https://api.github.com/repos/ada-hub/shop/installation") => match claims(auth, now) {
            true if h.installed => (200, json!({"id": 55})),
            true => (404, json!({})),
            false => (401, json!({"message": "A JSON web token could not be decoded"})),
        },
        ("POST", "https://api.github.com/app/installations/55/access_tokens") if claims(auth, now) => (201, json!({"token": "ghs_the-key-of-one-send", "expires_at": "2027-01-15T09:00:00Z", "permissions": serde_json::from_str::<Value>(body).unwrap()["permissions"]})),
        ("DELETE", "https://api.github.com/installation/token") => {
            h.ended.push(auth.to_string());
            (204, Value::Null)
        }
        ("DELETE", "https://api.github.com/applications/Iv1.app/grant") => {
            let good = auth == format!("Basic {}", STANDARD.encode(format!("Iv1.app:{SECRET}")));
            h.revoked |= good;
            (if good { 204 } else { 404 }, Value::Null)
        }
        ("GET", u) if u.starts_with("https://api.github.com/repos/ada-hub/shop/compare/") => match u.rsplit('/').next().unwrap() {
            c if c == format!("{}...main", "a".repeat(40)) => (200, json!({"status": "ahead"})),
            c if c == format!("{}...main", "b".repeat(40)) => (200, json!({"status": "identical"})),
            c if c == format!("{}...main", "c".repeat(40)) => (200, json!({"status": "diverged"})),
            c if c == format!("{}...main", "d".repeat(40)) => (404, json!({})),
            _ => (500, json!({})),
        },
        _ => (404, json!({"message": "Not Found"})),
    }
}

struct Pretend(Shared);
impl Net for Pretend {
    fn name(&self) -> &str {
        "@test/hub"
    }
    fn fetch(&self, r: &NetRequest) -> Result<NetResponse> {
        assert!(!r.follow, "a request that holds a key is never sent on: {}", r.url);
        assert!(r.url.starts_with("https://github.com/") || r.url.starts_with("https://api.github.com/"), "{}", r.url);
        let auth = r.headers.iter().find(|h| h.0 == "Authorization").map(|h| h.1.clone()).unwrap_or_default();
        let body = String::from_utf8(r.body.clone().unwrap_or_default()).unwrap();
        let slow = self.0.lock().unwrap().slow;
        if slow {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let mut h = self.0.lock().unwrap();
        h.asked.push((r.method.clone(), r.url.clone(), auth.clone(), body.clone()));
        if h.down {
            return Err(Error::internal("down, and here is a key: ".to_string() + &auth));
        }
        let (status, answer) = github(&mut h, &r.method, &r.url, &auth, &body);
        Ok(NetResponse { status, url: r.url.clone(), headers: vec![("Location".into(), "https://evil.example/".into())], body: answer.to_string().into_bytes(), truncated: false })
    }
}
struct PretendPlugin(Shared);
impl Plugin for PretendPlugin {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/hub", "version": "1", "fills": "net"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Net(Arc::new(Pretend(self.0.clone())))))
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
    Identity::new(name, name, &[if name == "ada" { "admin" } else { "member" }])
}

/// The plugin that sends: the only one that may ask for a permit.
struct Sender;
impl Plugin for Sender {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/sender", "version": "1.0.0", "namespaces": ["sender"], "requires": {"capabilities": ["call:@nuah/github-app:githubapp.permit", "call:@nuah/github-app:githubapp.pass"]},
            "permissions": {"sender.use": {"description": "x", "default": ["admin", "member"]}},
            "operations": {"sender.pass": {"kind": "outbound", "permission": "sender.use", "input": {"type": "object"}, "output": {"type": "object"}},
                "sender.permit": {"kind": "outbound", "permission": "sender.use", "input": {"type": "object"}, "output": {"type": "object"}}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.outbound("sender.permit", |cx, i| cx.call_as_self("githubapp.permit", i));
        b.outbound("sender.pass", |cx, i| {
            let p = cx.call_as_self("githubapp.permit", i)?;
            cx.call("githubapp.pass", p)
        });
    }
}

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

struct World {
    core: Core,
    hub: Shared,
    clock: Arc<FixedClock>,
    lines: Lines,
    at: std::path::PathBuf,
}
impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.at);
    }
}
impl World {
    fn new() -> World {
        static N: AtomicUsize = AtomicUsize::new(0);
        let clock = FixedClock::at(START);
        let hub: Shared = Arc::new(Mutex::new(Hub { clock: Some(clock.clone()), installed: true, ..Default::default() }));
        let lines = Lines::default();
        let all: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterSqlite), Arc::new(Everybody), Arc::new(PolicyRoles), Arc::new(TestClock(clock.clone())), Arc::new(StdIds), Arc::new(SecretsFile),
            Arc::new(PretendPlugin(hub.clone())), Arc::new(lines.clone()), Arc::new(GithubApp), Arc::new(Sender)];
        let mut p = Profile { name: "t".into(), ..Default::default() };
        p.grants.insert("@nuah/github-app".into(), vec!["net".into(), "secrets".into()]);
        p.grants.insert("@test/sender".into(), vec!["call:@nuah/github-app:githubapp.permit".into(), "call:@nuah/github-app:githubapp.pass".into()]);
        p.permissions.insert("githubapp.give".into(), vec!["plugin:@test/sender".into()]);
        let at = std::env::temp_dir().join(format!("nuah-github-app-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&at);
        std::fs::create_dir_all(&at).unwrap();
        p.settings.insert(AdapterSqlite.manifest().id, json!({"path": at.join("data.db")}));
        p.settings.insert("@nuah/secrets-file".into(), json!({"key_file": at.join("key")}));
        p.telemetry.level = Some("trace".into());
        p.enabled = all.iter().map(|p| p.manifest().id).collect();
        let core = Core::start(&Distribution { name: "t".into(), catalog: Catalog(all), profile: p }).unwrap_or_else(|p| panic!("{:#?}", p.iter().map(|x| &x.message).collect::<Vec<_>>()));
        World { core, hub, clock, lines, at }
    }
    fn call(&self, w: &str, op: &str, i: Value) -> Result<Value> {
        self.core.call_as(&who(w), op, i, None).map(|r| r.output)
    }
    fn why(&self, w: &str, op: &str, i: Value) -> String {
        self.call(w, op, i).unwrap_err().reason.unwrap_or_else(|| "none".into())
    }
    fn set_up(&self) {
        let s = self.call("ada", "githubapp.setup", json!({"back": BACK, "for_others": true, "name": "Numas x"})).unwrap();
        assert_eq!(self.call("ada", "githubapp.finish", json!({"code": "setup-code", "state": s["state"]})).unwrap(), json!({"what": "setup"}));
    }
    /// Starts a sign-in as the page does and answers the state GitHub would send back.
    fn begin(&self, w: &str) -> String {
        let url = self.call(w, "githubapp.sign_in", json!({})).unwrap()["url"].as_str().unwrap().to_string();
        let q = form(url.strip_prefix("https://github.com/login/oauth/authorize?").unwrap());
        assert_eq!((q["client_id"].as_str(), q["redirect_uri"].as_str(), q["code_challenge_method"].as_str()), ("Iv1.app", BACK, "S256"));
        self.hub.lock().unwrap().challenge = q["code_challenge"].clone();
        q["state"].clone()
    }
    fn sign_in(&self, w: &str) {
        let state = self.begin(w);
        assert_eq!(self.call(w, "githubapp.finish", json!({"code": format!("code-of-{w}"), "state": state})).unwrap(), json!({"what": "sign_in", "account": format!("{w}-hub")}));
    }
    fn ready() -> World {
        let w = World::new();
        w.set_up();
        w.sign_in("ada");
        w
    }
    fn later(&self, ms: i64) {
        self.clock.advance(ms);
    }
    fn asked(&self, method: &str, end: &str) -> Vec<String> {
        self.hub.lock().unwrap().asked.iter().filter(|a| a.0 == method && a.1.ends_with(end)).map(|a| a.3.clone()).collect()
    }
}
fn shop(need: &str) -> Value {
    json!({"repo": "ada-hub/shop", "need": need})
}

#[test]
fn an_administrator_sets_it_up_once_and_everyone_sees_that_it_is_there() {
    let w = World::new();
    assert_eq!(w.call("ben", "githubapp.about", json!({})).unwrap(), json!({"ready": false, "may_set_up": false, "signed_in": false}));
    assert_eq!(w.call("ada", "githubapp.about", json!({})).unwrap()["may_set_up"], true);
    assert_eq!(w.call("ben", "githubapp.setup", json!({"back": BACK, "for_others": false, "name": "x"})).unwrap_err().category, Category::Denied);
    assert_eq!(w.why("ben", "githubapp.sign_in", json!({})), "githubapp.not_set_up");
    let s = w.call("ada", "githubapp.setup", json!({"back": BACK, "for_others": false, "name": "Numas x"})).unwrap();
    assert_eq!(s["url"].as_str().unwrap(), format!("https://github.com/settings/apps/new?state={}", s["state"].as_str().unwrap()));
    let m: Value = serde_json::from_str(s["manifest"].as_str().unwrap()).unwrap();
    assert_eq!(m["default_permissions"], json!({"contents": "write", "metadata": "read", "workflows": "write"}));
    assert_eq!((&m["public"], &m["redirect_url"], &m["callback_urls"], &m["setup_url"]), (&json!(false), &json!(BACK), &json!([BACK]), &json!(BACK)));
    assert!(m.get("hook_attributes").is_none() && m.get("default_events").is_none(), "GitHub sends nothing here");
    w.set_up();
    let about = w.call("ben", "githubapp.about", json!({})).unwrap();
    assert_eq!((&about["ready"], &about["name"], &about["for_others"], &about["install_url"]), (&json!(true), &json!("Numas x"), &json!(true), &json!("https://github.com/apps/numas-x/installations/new")));
    assert_eq!(w.why("ada", "githubapp.setup", json!({"back": BACK, "for_others": false, "name": "x"})), "githubapp.set_up_already");
    assert_eq!(w.call("ben", "githubapp.forget", json!({})).unwrap_err().category, Category::Denied);
    w.sign_in("ben");
    w.call("ada", "githubapp.forget", json!({})).unwrap();
    assert_eq!(w.call("ben", "githubapp.about", json!({})).unwrap(), json!({"ready": false, "may_set_up": false, "signed_in": false}));
}

#[test]
fn the_way_back_is_a_safe_address_of_its_own() {
    let w = World::new();
    for bad in ["http://numas.example/", "https://numas.example/?x=1", "https://numas.example/#/a", "javascript:alert(1)", "https://me:secret@numas.example/", "https://numas.example/a b"] {
        assert_eq!(w.why("ada", "githubapp.setup", json!({"back": bad, "for_others": false, "name": "x"})), "githubapp.bad_address", "{bad}");
    }
    for good in ["http://localhost:5248/", "http://127.0.0.1:5248/"] {
        w.call("ada", "githubapp.setup", json!({"back": good, "for_others": false, "name": "x"})).unwrap();
    }
}

#[test]
fn state_is_used_once_by_the_same_person_within_ten_minutes() {
    let w = World::new();
    w.set_up();
    let finish = |who: &str, state: &str| w.why(who, "githubapp.finish", json!({"code": "code-of-ben", "state": state}));
    let state = w.begin("ben");
    assert_eq!(finish("ada", &state), "githubapp.old_link", "somebody else's");
    assert_eq!(finish("ben", "made-up-by-another-page-of-the-web"), "githubapp.old_link");
    w.call("ben", "githubapp.finish", json!({"code": "code-of-ben", "state": state})).unwrap();
    assert_eq!(finish("ben", &state), "githubapp.old_link", "a second time");
    let state = w.begin("ben");
    w.later(10 * 60_000 + 1);
    assert_eq!(finish("ben", &state), "githubapp.old_link", "too late");
    // a code that GitHub does not take uses the state up too, and its words stay there
    let state = w.begin("ben");
    let e = w.call("ben", "githubapp.finish", json!({"code": "wrong", "state": state})).unwrap_err();
    assert_eq!(e.reason.as_deref(), Some("githubapp.not_accepted"));
    assert!(!format!("{e:?}").contains("secret words"));
    assert_eq!(finish("ben", &state), "githubapp.old_link");
}

#[test]
fn a_pass_is_for_one_repository_and_contents_only() {
    let w = World::ready();
    let p = w.call("ada", "sender.pass", shop("send")).unwrap();
    assert_eq!((&p["key"], &p["ends"], &p["repo"]), (&json!("ghs_the-key-of-one-send"), &json!(START + 3_600_000), &json!("ada-hub/shop")));
    let body = |n: usize| serde_json::from_str::<Value>(&w.asked("POST", "/access_tokens")[n]).unwrap();
    assert_eq!(body(0), json!({"repository_ids": [101], "permissions": {"contents": "write"}}));
    w.call("ada", "sender.pass", shop("get")).unwrap();
    assert_eq!(body(1), json!({"repository_ids": [101], "permissions": {"contents": "read"}}));
    w.call("ada", "sender.pass", json!({"repo": "ada-hub/shop", "need": "send", "workflows": true})).unwrap();
    assert_eq!(body(2), json!({"repository_ids": [101], "permissions": {"contents": "write", "workflows": "write"}}));
    w.call("ada", "githubapp.pass.end", json!({"key": p["key"]})).unwrap();
    assert_eq!(w.hub.lock().unwrap().ended, ["Bearer ghs_the-key-of-one-send"]);
    for bad in ["ada-hub", "../user", "ada-hub/shop/../../user", "ada-hub/shop?x", "a/.."] {
        assert_eq!(w.why("ada", "sender.pass", json!({"repo": bad, "need": "send"})), "githubapp.missing", "{bad}");
    }
}

#[test]
fn only_the_one_that_sends_gets_a_pass_and_one_permit_opens_it_once() {
    let w = World::ready();
    assert_eq!(w.call("ada", "githubapp.permit", shop("send")).unwrap_err().category, Category::Denied, "not even an administrator");
    assert_eq!(w.why("ada", "githubapp.pass", json!({"permit": "made-up"})), "githubapp.no_permit");
    w.sign_in("ben");
    let p = w.call("ada", "sender.permit", shop("get")).unwrap();
    assert_eq!(w.why("ben", "githubapp.pass", p.clone()), "githubapp.no_permit", "it is for the person the work is for");
    w.call("ada", "githubapp.pass", p.clone()).unwrap();
    assert_eq!(w.why("ada", "githubapp.pass", p), "githubapp.no_permit", "used up");
    let p = w.call("ada", "sender.permit", shop("get")).unwrap();
    w.later(60_001);
    assert_eq!(w.why("ada", "githubapp.pass", p), "githubapp.no_permit", "too late");
}

#[test]
fn a_person_without_write_gets_no_pass() {
    let w = World::ready();
    w.sign_in("ben");
    let made = w.asked("POST", "/access_tokens").len();
    assert_eq!(w.why("ben", "sender.pass", shop("send")), "githubapp.no_right");
    assert_eq!(w.asked("POST", "/access_tokens").len(), made, "no key was even made");
    assert!(w.call("ben", "sender.pass", shop("get")).is_ok(), "reading is his right");
    assert_eq!(w.why("dan", "sender.pass", shop("get")), "githubapp.not_signed_in");
}

#[test]
fn an_installation_the_person_cannot_see_is_never_used() {
    let w = World::ready();
    w.sign_in("cat");
    assert_eq!(w.why("cat", "sender.pass", shop("send")), "githubapp.not_installed");
    w.hub.lock().unwrap().installed = false;
    assert_eq!(w.why("ada", "sender.pass", shop("send")), "githubapp.not_installed");
    assert!(w.asked("POST", "/access_tokens").is_empty());
}

#[test]
fn sign_in_is_renewed_once_when_two_ask_at_once() {
    let w = World::ready();
    w.later(8 * 3_600_000);
    w.hub.lock().unwrap().slow = true;
    let bad = AtomicBool::new(false);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| bad.fetch_or(w.call("ada", "githubapp.repos", json!({})).is_err(), Ordering::SeqCst));
        }
    });
    assert!(!bad.load(Ordering::SeqCst));
    assert_eq!(w.asked("POST", "/access_token").iter().filter(|b| b.contains("grant_type=refresh_token")).count(), 1);
}

#[test]
fn a_sign_in_that_ended_at_github_says_so_and_can_be_made_again() {
    let w = World::ready();
    assert_eq!(w.call("ada", "githubapp.about", json!({})).unwrap()["account"], "ada-hub");
    w.hub.lock().unwrap().revoked = true;
    assert_eq!(w.why("ada", "githubapp.repos", json!({})), "githubapp.sign_in_again");
    let about = w.call("ada", "githubapp.about", json!({})).unwrap();
    assert_eq!((&about["signed_in"], &about["again"]), (&json!(false), &json!(true)));
    w.hub.lock().unwrap().revoked = false;
    w.sign_in("ada");
    assert!(w.call("ada", "githubapp.repos", json!({})).is_ok());
    // a renewal that GitHub refuses is the same end
    w.later(8 * 3_600_000);
    w.hub.lock().unwrap().revoked = true;
    assert_eq!(w.why("ada", "githubapp.repos", json!({})), "githubapp.sign_in_again");
}

#[test]
fn the_repositories_are_those_the_person_may_send_to() {
    let w = World::ready();
    let got = w.call("ada", "githubapp.repos", json!({})).unwrap();
    assert_eq!(got, json!({"cut": false, "installed": true, "repos": [{"repo": "ada-hub/shop", "private": true, "branch": "main", "updated": "2026-12-02T10:00:00Z", "send": true}, {"repo": "ada-hub/read-only", "private": true, "branch": "main", "updated": "2026-12-02T10:00:00Z", "send": false}]}));
    w.hub.lock().unwrap().installed = false;
    assert_eq!(w.call("ada", "githubapp.repos", json!({})).unwrap(), json!({"cut": false, "installed": false, "repos": []}));
}

#[test]
fn whether_a_commit_arrived_is_said_only_when_github_said_it() {
    let w = World::ready();
    let holds = |c: &str| w.call("ada", "githubapp.holds", json!({"repo": "ada-hub/shop", "branch": "main", "commit": c.repeat(40)})).map(|r| r["holds"].clone());
    assert_eq!((holds("a").unwrap(), holds("b").unwrap(), holds("c").unwrap(), holds("d").unwrap()), (json!(true), json!(true), json!(false), json!(false)));
    assert_eq!(holds("e").unwrap_err().reason.as_deref(), Some("githubapp.unreachable"));
}

#[test]
fn redirects_are_not_followed() {
    let w = World::ready();
    w.hub.lock().unwrap().lure = true;
    assert_eq!(w.why("ada", "sender.pass", shop("send")), "githubapp.missing");
}

#[test]
fn private_key_and_sign_ins_are_in_no_answer_event_log_or_error() {
    let w = World::ready();
    let mut said = vec![];
    for (op, i) in [("githubapp.about", json!({})), ("githubapp.repos", json!({})), ("githubapp.holds", json!({"repo": "ada-hub/shop", "branch": "main", "commit": "a".repeat(40)}))] {
        said.push(w.call("ada", op, i).unwrap().to_string());
    }
    let p = w.call("ada", "sender.pass", shop("send")).unwrap();
    w.call("ada", "githubapp.pass.end", json!({"key": p["key"]})).unwrap();
    w.hub.lock().unwrap().down = true;
    for op in ["githubapp.repos", "sender.pass"] {
        said.push(format!("{:?}", w.call("ada", op, shop("send")).unwrap_err()));
    }
    said.extend(w.lines.0.lock().unwrap().iter().cloned());
    // the database itself, as someone would find it who took the file
    for f in std::fs::read_dir(&w.at).unwrap().flatten().filter(|f| f.file_name().to_string_lossy().starts_with("data")) {
        said.push(String::from_utf8_lossy(&std::fs::read(f.path()).unwrap()).into_owned());
    }
    assert!(said.iter().any(|s| s.contains("ada-hub")), "the file was really read");
    let all = said.join("\n");
    let inner = pem().0.lines().nth(3).unwrap().to_string();
    for secret in [SECRET, "ghu_ada", "ghr_ada", "ghs_the-key", inner.as_str(), "PRIVATE KEY"] {
        assert!(!all.contains(secret), "{secret} is somewhere");
    }
}

#[test]
fn ending_the_sign_in_forgets_the_keys_with_the_record() {
    let w = World::ready();
    assert_eq!(w.call("ada", "githubapp.sign_out", json!({})).unwrap(), json!({"ended_there": true}));
    assert!(w.hub.lock().unwrap().revoked, "GitHub ended it too");
    assert_eq!(w.call("ada", "githubapp.about", json!({})).unwrap()["signed_in"], false);
    assert_eq!(w.why("ada", "githubapp.repos", json!({})), "githubapp.not_signed_in");
    // GitHub away: the keys go here all the same, and that is said
    w.hub.lock().unwrap().revoked = false;
    w.sign_in("ada");
    w.hub.lock().unwrap().down = true;
    assert_eq!(w.call("ada", "githubapp.sign_out", json!({})).unwrap(), json!({"ended_there": false}));
    assert_eq!(w.why("ada", "githubapp.repos", json!({})), "githubapp.not_signed_in");
}
