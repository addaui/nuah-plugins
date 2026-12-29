// SPDX-License-Identifier: Apache-2.0
//! What a vendor offers beside questions: pictures, a search, what is left. A product names one of the calls its vendor declared; the key
//! stays inside, and a paid one goes only on money that was kept aside for it. Over real lines to a small server on this machine, beside the
//! real limits; every key here is made up.
use nuah_adapters::*;
use nuah_ai_accounts::*;
use nuah_kernel::*;
use nuah_usage::{Budgets, Usage};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const KEY: &str = "made-up-key-abcdef-1234";
type Heard = Arc<Mutex<Vec<String>>>;

fn who(name: &str) -> Identity {
    // kim may ask models and keep accounts, and was given nothing more
    let roles: &[&str] = match name {
        "boss" => &["admin"],
        "kim" => &["member"],
        _ => &["member", "caller"],
    };
    Identity::new(name, name, roles)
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
struct Log(Heard);
impl LogAdapter for Log {
    fn name(&self) -> &str {
        "@test/log"
    }
    fn min_level(&self) -> Level {
        Level::Trace
    }
    fn record(&self, r: &Record) {
        self.0.lock().push(format!("{r:?}"));
    }
}
/// One plugin that fills a port with what it is given.
struct Port(&'static str, &'static str, Box<dyn Fn() -> PortImpl + Send + Sync>);
impl Plugin for Port {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": self.0, "version": "1", "fills": self.1})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some((self.2)()))
    }
}
/// The real network client, which reaches this machine and nothing else.
struct Near(Arc<dyn Net>);
impl Net for Near {
    fn name(&self) -> &str {
        "@test/near"
    }
    fn fetch(&self, r: &NetRequest) -> Result<NetResponse> {
        assert!(r.url.starts_with("http://127.0.0.1:"), "a test wanted to leave this machine");
        self.0.fetch(r)
    }
    fn open_socket(&self, r: &NetRequest) -> Result<NetOpened> {
        assert!(r.url.starts_with("ws://127.0.0.1:"), "a test wanted to leave this machine");
        self.0.open_socket(r)
    }
}

struct Lab;
impl Plugin for Lab {
    fn manifest(&self) -> Manifest {
        let c = |name: &str, method: &str, path: &str, paid: bool| json!({"name": name, "method": method, "path": path, "paid": paid});
        serde_json::from_value(json!({"id": "@test/lab", "version": "1", "requires": {"extension_points": ["aiaccounts.vendor@^1.6"]}, "provides": [{"extension_point": "aiaccounts.vendor", "data":
            {"id": "lab", "title": "Lab", "wire": "openai", "max_as": "max_completion_tokens", "calls": [c("talk", "SOCKET", "/talk", false), c("dear", "SOCKET", "/talk", true), c("images", "POST", "/images", true), c("key", "GET", "/key", false), c("out", "GET", "/../admin", false), c("ask", "GET", "/key?all=1", false)],
                "fields": [{"key": "address", "title": "Address", "kind": "text", "required": true}, {"key": "key", "title": "Key", "kind": "secret", "required": true},
                    {"key": "key_in", "title": "Where", "kind": "choice", "required": false, "options": [{"value": "authorization", "title": "A"}, {"value": "x-api-key", "title": "B"}]}]}}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("aiaccounts.vendor", |_, _| Ok(json!({})));
    }
}
/// A vendor with one address of its own, and a list beside it on the same server.
struct Fixed(String);
impl Plugin for Fixed {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/fixed", "version": "1", "requires": {"extension_points": ["aiaccounts.vendor@^1.6"]}, "provides": [{"extension_point": "aiaccounts.vendor", "data":
            {"id": "fixed", "title": "Fixed", "wire": "openai", "address": self.0, "calls": [{"name": "live", "method": "GET", "path": "/alpha/live/models", "paid": false, "at": "server"}, {"name": "talk", "method": "SOCKET", "path": "/alpha/live", "paid": false, "at": "server", "protocol": "with-costs"}],
                "fields": [{"key": "key", "title": "Key", "kind": "secret", "required": true}]}}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("aiaccounts.vendor", |_, _| Ok(json!({})));
    }
}
/// A product that makes pictures: it keeps money aside as itself, and calls as the person.
struct Studio;
impl Plugin for Studio {
    fn manifest(&self) -> Manifest {
        let op = |kind: &str| json!({"kind": kind, "signed_in": true, "input": {"type": "object"}, "output": {"type": "object"}});
        serde_json::from_value(json!({"id": "@test/studio", "version": "1", "namespaces": ["studio"],
            "imports": {"budgets": {"plugin": "@nuah/budgets", "version": "^0.1", "operations": ["budgets.reserve", "budgets.settle"], "optional": true}, "accounts": {"plugin": "@nuah/ai-accounts", "version": "^0.1", "operations": ["aiaccounts.call"]}},
            "operations": {"studio.call": op("outbound"), "studio.keep": op("outbound"), "studio.end": op("outbound")}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.outbound("studio.keep", |cx, i| cx.call_as_self("budgets.reserve", i));
        b.outbound("studio.call", |cx, i| cx.call_as_self("aiaccounts.call", i));
        b.outbound("studio.end", |cx, i| cx.call_as_self("budgets.settle", i));
    }
}

/// Answers each request with the next of these, whole as it goes over the line, and keeps what it was asked.
fn server(answers: Vec<String>) -> (String, Arc<Mutex<Vec<String>>>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let (at, got) = (format!("http://{}/v1", l.local_addr().unwrap()), Arc::new(Mutex::new(vec![])));
    let g: Arc<Mutex<Vec<String>>> = got.clone();
    std::thread::spawn(move || {
        for a in answers {
            let (mut s, _) = l.accept().unwrap();
            let (mut all, mut buf) = (String::new(), [0u8; 65536]);
            loop {
                let n = s.read(&mut buf).unwrap_or(0);
                all.push_str(&String::from_utf8_lossy(&buf[..n]));
                let long = all.to_lowercase().lines().find_map(|l| l.strip_prefix("content-length: ").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
                if n == 0 || all.split_once("\r\n\r\n").is_some_and(|(_, b)| b.len() >= long) {
                    break;
                }
            }
            g.lock().push(all);
            let _ = s.write_all(a.as_bytes());
        }
    });
    (at, got)
}
fn page(status: &str, more: &str, body: &str) -> String {
    format!("HTTP/1.1 {status}\r\n{more}content-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len())
}
fn yes() -> String {
    page("200 OK", "", &json!({"data": [1]}).to_string())
}

struct World {
    core: Core,
    heard: Heard,
    told: Mutex<Vec<String>>,
}
impl World {
    fn new() -> World {
        World::with(true)
    }
    fn with(limits: bool) -> World {
        World::beside(limits, None)
    }
    fn beside(limits: bool, more: Option<Arc<dyn Plugin>>) -> World {
        static N: AtomicUsize = AtomicUsize::new(0);
        let file = std::env::temp_dir().join(format!("nuah-ai-calls-{}-{}.key", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let heard = Heard::default();
        let log = heard.clone();
        let mut all: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(SecretsFile), Arc::new(PolicyRoles), Arc::new(StdClock), Arc::new(StdIds), Arc::new(AiAccounts), Arc::new(Lab), Arc::new(VendorAnthropic), Arc::new(VendorAnthropicCompatible), Arc::new(Studio), Arc::new(Usage),
            Arc::new(Port("@test/everybody", "auth", Box::new(|| PortImpl::Auth(Arc::new(Everybody))))), Arc::new(Port("@test/log", "log", Box::new(move || PortImpl::Log(Arc::new(Log(log.clone())))))),
            Arc::new(Port("@test/near", "net", Box::new(|| {
                let Ok(Some(PortImpl::Net(real))) = (NetPublic { allow_private: true }).fill(&Value::Null) else { panic!("no network client") };
                PortImpl::Net(Arc::new(Near(real)))
            })))];
        all.extend(more);
        if limits {
            all.push(Arc::new(Budgets));
        }
        let cards: Vec<Manifest> = all.iter().map(|p| p.manifest()).collect();
        let mut p = Profile { name: "t".into(), enabled: cards.iter().map(|m| m.id.clone()).collect(), ..Default::default() };
        for m in &cards {
            p.grants.insert(m.id.clone(), asks(m, cards.iter()).into_iter().map(|a| a.grant).filter(|g| !g.starts_with("hook:")).collect());
        }
        // an operator gave it to those who sign in here
        p.permissions.insert("aiaccounts.call".into(), vec!["admin".into(), "caller".into(), "plugin:@test/studio".into()]);
        p.settings.insert("@nuah/secrets-file".into(), json!({"key_file": file}));
        p.telemetry.level = Some("trace".into());
        let core = Core::start(&Distribution { name: "t".into(), catalog: Catalog(all), profile: p }).unwrap_or_else(|p| panic!("{:#?}", p.iter().map(|x| &x.message).collect::<Vec<_>>()));
        World { core, heard, told: Default::default() }
    }
    fn call(&self, w: &str, op: &str, i: Value) -> Result<Value> {
        let r = self.core.call_as(&who(w), op, i, None).map(|r| r.output);
        self.told.lock().push(r.as_ref().map_or_else(|e| format!("{}{e:?}", json!(e)), |v| v.to_string()));
        r
    }
    fn ok(&self, w: &str, op: &str, i: Value) -> Value {
        self.call(w, op, i).unwrap_or_else(|e| panic!("{op}: {e:?}"))
    }
    /// An account at this address, written down without asking the service.
    fn account(&self, w: &str, shared: bool, at: &str) -> String {
        let i = json!({"vendor": "lab", "title": "Here", "address": at, "key": KEY});
        let id = if shared {
            self.core.call_as(&Identity::new("@nuah/ai-accounts", "p", &["plugin:@nuah/ai-accounts"]), "aiaccounts.shared.keep", i, None).unwrap().output
        } else {
            // only who looks after accounts may point one at this machine
            self.core.call_as(&Identity::new(w, w, &["admin"]), "aiaccounts.mine.keep", i, None).unwrap().output
        };
        id["id"].as_str().unwrap().into()
    }
    fn keep(&self, w: &str, account: Option<&str>, amount: f64) -> Value {
        let mut i = json!({"source": "studio", "what": "picture", "cost": {"amount": amount, "currency": "USD"}});
        if let Some(a) = account {
            i["item"] = json!({"type": "aiaccounts.account", "id": a});
        }
        self.ok(w, "studio.keep", i)["id"].clone()
    }
    fn paint(&self, w: &str, account: &str, hold: Option<&Value>) -> Result<Value> {
        let mut i = json!({"account": account, "call": "images", "body": {"prompt": "a lighthouse"}});
        if let Some(h) = hold {
            i["hold"] = h.clone();
        }
        self.call(w, "aiaccounts.call", i)
    }
    fn nowhere(&self, secret: &str) {
        while self.core.drain_listeners().unwrap() > 0 {}
        self.core.flush_telemetry(std::time::Duration::from_secs(2));
        let all = format!("{:?}{:?}", self.told.lock(), self.heard.lock());
        assert!(!all.contains(secret), "a key got out");
    }
}
fn why(r: Result<Value>) -> String {
    let e = r.expect_err("refused");
    e.reason.unwrap_or(e.key)
}

#[test]
fn a_declared_call_reaches_its_place_with_the_key_and_answers_as_it_came() {
    let echo = json!({"label": format!("key {KEY}"), KEY: [KEY], "left": 1.5}).to_string();
    let (at, got) = server(vec![page("200 OK", "x-secret-thing: 1\r\n", &echo), page("429 Too Many Requests", &format!("retry-after: 7 {KEY}\r\n"), &json!({"error": {"message": format!("slow down, {KEY}")}}).to_string()), page("502 Bad Gateway", "", "<html>")]);
    let w = World::new();
    let id = w.account("ada", false, &at);
    let ask = || w.ok("ada", "aiaccounts.call", json!({"account": id, "call": "key"}));
    assert_eq!(ask(), json!({"status": 200, "body": {"label": "key [secret]", "[secret]": ["[secret]"], "left": 1.5}, "headers": {}}));
    // a refusal is an answer: the product knows what it means
    assert_eq!(ask(), json!({"status": 429, "body": {"error": {"message": "slow down, [secret]"}}, "headers": {"retry-after": "7 [secret]"}}));
    assert_eq!(ask(), json!({"status": 502, "body": null, "headers": {}}));
    let sent = got.lock()[0].clone();
    assert!(sent.starts_with("GET /v1/key HTTP/1.1\r\n") && sent.to_lowercase().contains(&format!("authorization: bearer {KEY}\r\n")), "{sent}");
    // free, so nothing was kept aside and nothing counted
    assert_eq!(w.ok("ada", "usage.list", json!({"from": 0, "to": 9_000_000_000_000i64}))["records"], json!([]));
    w.nowhere(KEY);
}

#[test]
fn an_account_that_is_not_yours_is_not_there() {
    let (at, got) = server(vec![yes(), yes(), yes()]);
    let w = World::new();
    let (mine, shared) = (w.account("ada", false, &at), w.account("boss", true, &at));
    let ask = |who: &str, id: &str| w.call(who, "aiaccounts.call", json!({"account": id, "call": "key"}));
    let said = |r: Result<Value>| json!(r.unwrap_err()).to_string();
    let nothing = said(ask("sam", "m-nothing"));
    for (who, id) in [("sam", &mine), ("boss", &mine)] {
        assert_eq!(said(ask(who, id)), nothing, "{who}");
        // nor is it told by what a call that is not declared answers
        assert_eq!(said(w.call(who, "aiaccounts.call", json!({"account": id, "call": "nonsense"}))), nothing);
    }
    ask("sam", &shared).unwrap();
    w.ok("boss", "aiaccounts.enable", json!({"id": shared, "on": false}));
    assert_eq!(said(ask("sam", &shared)), nothing);
    ask("boss", &shared).unwrap();
    assert_eq!(got.lock().len(), 2);
    w.nowhere(KEY);
}

#[test]
fn nobody_may_until_an_operator_says_so() {
    let m = AiAccounts.manifest();
    assert!(m.permissions["aiaccounts.call"].default.is_empty());
    let w = World::new();
    let (at, got) = server(vec![yes()]);
    let id = w.account("ada", false, &at);
    let ada = Identity::new("ada", "ada", &["guest"]);
    assert_eq!(w.core.call_as(&ada, "aiaccounts.call", json!({"account": id, "call": "key"}), None).unwrap_err().category, Category::Denied);
    assert!(got.lock().is_empty());
}

#[test]
fn only_a_declared_name_goes_out_and_a_declaration_cannot_leave_its_address() {
    let (at, got) = server(vec![yes()]);
    let w = World::new();
    let id = w.account("ada", false, &at);
    for call in ["models", "/key", "key?x=1", "../key", "KEY", "out", "ask"] {
        assert_eq!(why(w.call("ada", "aiaccounts.call", json!({"account": id, "call": call}))), "aiaccounts.no_such_call", "{call}");
    }
    for more in [json!({"path": "/x"}), json!({"address": "https://thief.example"}), json!({"headers": {}})] {
        let mut i = json!({"account": id, "call": "key"});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        assert_eq!(w.call("ada", "aiaccounts.call", i).unwrap_err().category, Category::Invalid);
    }
    assert_eq!(w.call("ada", "aiaccounts.call", json!({"account": id, "call": "key", "body": {}})).unwrap_err().category, Category::Invalid, "a GET has no body");
    assert!(got.lock().is_empty());
}

#[test]
fn a_service_that_sends_it_elsewhere_is_not_followed() {
    let (other, there) = server(vec![yes()]);
    let moved = || page("307 Temporary Redirect", &format!("location: {other}/images\r\n"), "{}");
    let (at, _) = server(vec![moved(), moved()]);
    let w = World::new();
    let id = w.account("ada", false, &at);
    assert_eq!(why(w.call("ada", "aiaccounts.call", json!({"account": id, "call": "key"}))), "aiaccounts.moved");
    let hold = w.keep("ada", Some(&id), 1.0);
    assert_eq!(why(w.paint("ada", &id, Some(&hold))), "aiaccounts.moved");
    assert!(there.lock().is_empty(), "neither the key nor the words went on");
    w.nowhere(KEY);
}

#[test]
fn a_paid_call_goes_once_on_money_that_was_kept_aside_for_it() {
    let (at, got) = server(vec![yes(), yes(), yes()]);
    let w = World::new();
    let (id, other) = (w.account("ada", false, &at), w.account("ada", false, &at));
    let shared = w.account("boss", true, &at);
    assert_eq!(why(w.paint("ada", &id, None)), "aiaccounts.hold_needed");
    assert_eq!(why(w.paint("ada", &id, Some(&json!("made-up")))), "aiaccounts.hold_refused");
    // of another person, or for another account
    let sams = w.keep("sam", Some(&shared), 1.0);
    assert_eq!(why(w.paint("ada", &shared, Some(&sams))), "aiaccounts.hold_refused");
    let elsewhere = w.keep("ada", Some(&other), 1.0);
    assert_eq!(why(w.paint("ada", &id, Some(&elsewhere))), "aiaccounts.hold_refused");
    // that has ended
    let ended = w.keep("ada", Some(&id), 1.0);
    w.ok("ada", "studio.end", json!({"id": ended}));
    assert_eq!(why(w.paint("ada", &id, Some(&ended))), "aiaccounts.hold_refused");
    assert!(got.lock().is_empty());
    let hold = w.keep("ada", Some(&id), 1.0);
    assert_eq!(w.paint("ada", &id, Some(&hold)).unwrap()["body"], json!({"data": [1]}));
    assert!(got.lock()[0].starts_with("POST /v1/images ") && got.lock()[0].ends_with(r#"{"prompt":"a lighthouse"}"#));
    assert_eq!(why(w.paint("ada", &id, Some(&hold))), "aiaccounts.hold_refused", "once");
    // the product says how it ended, as with any money it kept aside
    assert_eq!(w.ok("ada", "studio.end", json!({"id": hold, "use": {"units": {"pictures": 1}}}))["settled"], true);
    // sam's own still works for sam: a try by another did not use it up
    w.paint("sam", &shared, Some(&sams)).unwrap();
    assert_eq!(got.lock().len(), 2);
}

#[test]
fn of_two_calls_at_once_on_one_hold_one_goes() {
    for _ in 0..5 {
        let (at, got) = server(vec![yes(), yes()]);
        let w = World::new();
        let id = w.account("ada", false, &at);
        let hold = w.keep("ada", Some(&id), 1.0);
        let line = std::sync::Barrier::new(2);
        let ends: Vec<bool> = std::thread::scope(|s| {
            let all: Vec<_> = (0..2).map(|_| s.spawn(|| { line.wait(); w.paint("ada", &id, Some(&hold)).is_ok() })).collect();
            all.into_iter().map(|t| t.join().unwrap()).collect()
        });
        assert_eq!((ends.iter().filter(|e| **e).count(), got.lock().len()), (1, 1));
    }
}

/// Money kept aside without naming the account is not counted by a limit on that account, so it does not get past one.
#[test]
fn money_that_names_no_account_does_not_get_past_a_limit_on_one() {
    let (at, got) = server(vec![yes()]);
    let w = World::new();
    let id = w.account("ada", false, &at);
    let item = json!({"type": "aiaccounts.account", "id": id});
    w.ok("boss", "budgets.set", json!({"source": "studio", "item": item, "period": "month", "amount": 1, "currency": "USD", "stop": true}));
    let hold = w.keep("ada", None, 5.0);
    assert_eq!(why(w.paint("ada", &id, Some(&hold))), "aiaccounts.hold_refused");
    let l = w.ok("boss", "budgets.list", json!({}))["budgets"][0]["id"].clone();
    w.ok("boss", "budgets.remove", json!({"id": l}));
    w.paint("ada", &id, Some(&hold)).unwrap();
    assert_eq!(got.lock().len(), 1);
}

#[test]
fn without_limits_installed_a_paid_call_needs_no_hold() {
    let (at, got) = server(vec![yes()]);
    let w = World::with(false);
    let id = w.account("ada", false, &at);
    w.paint("ada", &id, None).unwrap();
    assert_eq!(got.lock().len(), 1);
}

#[test]
fn an_answer_that_is_too_large_or_never_comes_says_that_it_may_have_been_paid() {
    let big = page("200 OK", "", &json!({"data": "x".repeat(5000)}).to_string());
    let (at, _) = server(vec![big.clone(), big, String::new()]);
    let w = World::new();
    let id = w.account("ada", false, &at);
    let paint = |max: u64| {
        let hold = w.keep("ada", Some(&id), 1.0);
        w.call("ada", "aiaccounts.call", json!({"account": id, "call": "images", "body": {}, "hold": hold, "max_bytes": max, "timeout_ms": 5000}))
    };
    let e = paint(1000).unwrap_err();
    assert_eq!((e.reason.as_deref(), &e.params["outcome"]), (Some("aiaccounts.bad_answer"), &json!("unknown")));
    paint(100_000).unwrap();
    let e = paint(100_000).unwrap_err();
    assert_eq!((e.reason.as_deref(), &e.params["outcome"]), (Some("aiaccounts.no_answer"), &json!("unknown")));
    for more in [json!({"max_bytes": 1u64 << 40}), json!({"timeout_ms": 3_600_000})] {
        let mut i = json!({"account": id, "call": "key"});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        assert_eq!(w.call("ada", "aiaccounts.call", i).unwrap_err().category, Category::Invalid);
    }
    w.nowhere(KEY);
}

#[test]
fn a_refusal_by_a_limit_says_why_and_an_answer_says_who_gave_it_and_its_list_price() {
    let answer = json!({"id": "g", "provider": "Somebody", "choices": [{"message": {"content": "ok"}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 1, "completion_tokens": 1, "opencode": {"list_cost": 0.02}}});
    let (at, got) = server(vec![page("200 OK", "", &answer.to_string()), page("200 OK", "", &json!({"choices": [{"message": {"content": "ok"}, "finish_reason": "stop"}]}).to_string())]);
    let w = World::new();
    let id = w.account("ada", false, &at);
    w.ok("ada", "aiaccounts.choose", json!({"id": id, "models": [{"model": "small"}]}));
    let ask = || w.call("ada", "aiaccounts.ask", json!({"model": format!("{id}:small"), "messages": [{"role": "user", "content": "Hi"}]}));
    let a = ask().unwrap();
    assert_eq!((&a["provider"], &a["list_cost"]), (&json!("Somebody"), &json!({"amount": 0.02, "currency": "USD"})));
    let a = ask().unwrap();
    assert!(a.get("provider").is_none() && a.get("list_cost").is_none());
    w.ok("boss", "budgets.set", json!({"period": "month", "amount": 1, "currency": "USD", "stop": true}));
    let e = ask().unwrap_err();
    assert_eq!((e.reason.as_deref(), &e.params["why"]), (Some("aiaccounts.budget"), &json!("no_price")));
    w.ok("ada", "usage.record", json!({"source": "x", "what": "x", "units": {}, "cost": {"amount": 1, "currency": "USD"}}));
    assert_eq!(ask().unwrap_err().params["why"], "used_up");
    assert_eq!(got.lock().len(), 2);
}

/// Some services that speak Anthropic's format take the key in the one header, some in the other.
#[test]
fn an_account_says_in_which_header_its_key_goes() {
    let listed = || page("200 OK", "", &json!({"data": [{"id": "small"}]}).to_string());
    let said = || page("200 OK", "", &json!({"content": [{"type": "text", "text": "ok"}], "stop_reason": "end_turn", "usage": {"input_tokens": 1, "output_tokens": 1}}).to_string());
    let (at, got) = server(vec![listed(), said(), listed(), listed(), said(), listed()]);
    let w = World::new();
    let in_header = |n: usize| {
        let r = got.lock()[n].to_lowercase();
        (r.contains(&format!("\r\nauthorization: bearer {KEY}\r\n")), r.contains(&format!("\r\nx-api-key: {KEY}\r\n")))
    };
    let (bearer, own) = ((true, false), (false, true));
    let connect = |way: Option<&str>| {
        let mut f = json!({"address": at, "key": KEY});
        if let Some(way) = way {
            f["key_in"] = json!(way);
        }
        w.call("boss", "aiaccounts.connect", json!({"vendor": "anthropic-compatible", "fields": f}))
    };
    let ask = |id: &str| {
        w.ok("boss", "aiaccounts.choose", json!({"id": id, "models": [{"model": "small"}]}));
        w.ok("boss", "aiaccounts.ask", json!({"model": format!("{id}:small"), "messages": [{"role": "user", "content": "Hi"}], "max": 5}))
    };
    let shown = |id: &str| w.ok("boss", "aiaccounts.list", json!({}))["accounts"].as_array().unwrap().iter().find(|a| a["id"] == id).unwrap()["key_in"].clone();
    // nothing said: as it always was
    let old = connect(None).unwrap()["id"].as_str().unwrap().to_string();
    ask(&old);
    assert_eq!((in_header(0), in_header(1), shown(&old)), (bearer, bearer, json!("authorization")));
    // changed later: the address is the same, so the key is not needed again
    w.ok("boss", "aiaccounts.update", json!({"id": old, "fields": {"key_in": "x-api-key"}}));
    w.ok("boss", "aiaccounts.models", json!({"id": old}));
    assert_eq!((in_header(2), shown(&old)), (own, json!("x-api-key")));
    let id = connect(Some("x-api-key")).unwrap()["id"].as_str().unwrap().to_string();
    ask(&id);
    assert_eq!((in_header(3), in_header(4)), (own, own));
    // a new key is tried in the header that was chosen before
    w.ok("boss", "aiaccounts.update", json!({"id": id, "fields": {"key": KEY}}));
    assert_eq!((in_header(5), shown(&id)), (own, json!("x-api-key")));
    // only what the vendor offers, and only where it offers it
    assert_eq!(connect(Some("x-goog-api-key")).unwrap_err().category, Category::Invalid);
    assert_eq!(w.call("boss", "aiaccounts.update", json!({"id": id, "fields": {"key_in": "x-goog-api-key"}})).unwrap_err().category, Category::Invalid);
    assert_eq!(w.call("boss", "aiaccounts.connect", json!({"vendor": "anthropic", "fields": {"key": KEY, "key_in": "x-api-key"}})).unwrap_err().category, Category::Invalid);
    assert_eq!(got.lock().len(), 6);
    w.nowhere(KEY);
}

#[test]
fn a_declared_call_and_an_account_that_is_moved_keep_to_the_chosen_header() {
    let (at, got) = server(vec![yes(), yes()]);
    let w = World::new();
    let i = json!({"id": "s-old", "vendor": "lab", "address": at, "key": KEY, "key_in": "x-api-key", "models": []});
    let me = Identity::new("@nuah/ai-accounts", "p", &["plugin:@nuah/ai-accounts"]);
    w.core.call_as(&me, "aiaccounts.shared.import", i.clone(), None).unwrap();
    let mut other = i;
    (other["id"], other["key_in"]) = (json!("s-other"), json!("x-goog-api-key"));
    assert_eq!(w.core.call_as(&me, "aiaccounts.shared.import", other, None).unwrap_err().category, Category::Invalid);
    w.ok("sam", "aiaccounts.call", json!({"account": "s-old", "call": "key"}));
    w.ok("boss", "aiaccounts.update", json!({"id": "s-old", "fields": {"key_in": "authorization"}}));
    w.ok("sam", "aiaccounts.call", json!({"account": "s-old", "call": "key"}));
    let sent: Vec<String> = got.lock().iter().map(|r| r.to_lowercase()).collect();
    assert!(sent[0].contains(&format!("x-api-key: {KEY}")) && !sent[0].contains("authorization:"));
    assert!(sent[1].contains(&format!("authorization: bearer {KEY}")) && !sent[1].contains("x-api-key:"));
    w.nowhere(KEY);
}

/// Your own key is yours to use. What others share is not, until an operator says so, and it looks as if it were not there.
#[test]
fn your_own_account_needs_only_the_right_to_have_one_and_a_shared_one_the_right_to_call() {
    let (at, got) = server(vec![yes(), yes(), yes(), yes(), yes()]);
    let w = World::new();
    let (own, adas, shared) = (w.account("kim", false, &at), w.account("ada", false, &at), w.account("boss", true, &at));
    let i = |id: &str, call: &str| json!({"account": id, "call": call});
    let said = |r: Result<Value>| json!(r.unwrap_err()).to_string();
    w.ok("kim", "aiaccounts.call", i(&own, "key"));
    // paid is paid, also with your own key
    assert_eq!(why(w.paint("kim", &own, None)), "aiaccounts.hold_needed");
    let hold = w.keep("kim", Some(&own), 1.0);
    w.paint("kim", &own, Some(&hold)).unwrap();
    assert_eq!(got.lock().len(), 2);
    // kim sees the shared one in the list, and still learns nothing here, not even which calls it has
    let nothing = said(w.call("kim", "aiaccounts.call", i("s-nothing", "key")));
    for (id, call) in [(&shared, "key"), (&shared, "nonsense"), (&adas, "key"), (&adas, "nonsense")] {
        for op in ["aiaccounts.call", "aiaccounts.call.may"] {
            assert_eq!(said(w.call("kim", op, i(id, call))), nothing, "{op} {call}");
        }
    }
    let hold = w.keep("kim", Some(&shared), 1.0);
    assert_eq!(said(w.paint("kim", &shared, Some(&hold))), nothing);
    // no way round it
    for (op, i) in [("aiaccounts.shared.run", json!({"id": shared, "call": "key"})), ("aiaccounts.shared.target", json!({"id": shared, "call": "key"}))] {
        for who in ["kim", "ada", "boss"] {
            assert_eq!(w.call(who, op, i.clone()).unwrap_err().category, Category::Denied, "{op}");
        }
    }
    assert_eq!(w.call("kim", "aiaccounts.mine.target", json!({"id": shared, "call": "key"})).unwrap_err().category, Category::NotFound);
    assert_eq!(got.lock().len(), 2);
    // a plugin that was given the right calls as itself, for whoever asks it, and holds no other right here
    w.ok("kim", "studio.call", i(&shared, "key"));
    let hold = w.keep("kim", Some(&shared), 1.0);
    let mut paid = i(&shared, "images");
    (paid["hold"], paid["body"]) = (hold, json!({}));
    w.ok("kim", "studio.call", paid);
    // and never reaches anybody's own, not even that of the one it works for
    for id in [&own, &adas] {
        assert_eq!(said(w.call("kim", "studio.call", i(id, "key"))), nothing);
    }
    assert_eq!(got.lock().len(), 4);
    w.nowhere(KEY);
}

/// The bodies a service at this address is sent for one question with an end.
struct Listens(Mutex<Vec<Value>>);
impl Net for Listens {
    fn name(&self) -> &str {
        "@test/listens"
    }
    fn fetch(&self, r: &NetRequest) -> Result<NetResponse> {
        self.0.lock().push(serde_json::from_slice(r.body.as_deref().unwrap()).unwrap());
        let body = json!({"choices": [{"message": {"content": "ok"}, "finish_reason": "stop"}]}).to_string().into_bytes();
        Ok(NetResponse { status: 200, url: r.url.clone(), headers: vec![], body, truncated: false })
    }
}

/// OpenAI's newer models know only the new name for the end of an answer, and many others only the old one.
#[test]
fn the_end_of_an_answer_goes_by_the_name_the_service_knows() {
    use nuah_ai_accounts::wires::{Line, Wire};
    let (old, new) = (("max_tokens", "max_completion_tokens"), ("max_completion_tokens", "max_tokens"));
    let none = json!({});
    let says = |n: &str| json!({"max_as": n});
    for (address, ways, (there, not)) in [
        ("https://api.openai.com/v1", &none, new),
        ("https://API.openai.com:443/v1/", &none, new),
        ("https://api.openai.com", &none, new),
        ("https://api.openai.com.evil.example/v1", &none, old),
        ("https://eu.api.openai.com/v1", &none, old),
        ("https://notapi.openai.com/v1", &none, old),
        ("https://proxy.example/https://api.openai.com/v1", &none, old),
        ("http://api.openai.com/v1", &none, old),
        ("https://api.openai.com:8443/v1", &none, old),
        ("https://ai.example/v1", &none, old),
        ("https://ai.example/v1", &says("max_completion_tokens"), new),
        ("https://api.openai.com/v1", &says("max_tokens"), old),
    ] {
        let net = Listens(Default::default());
        let line = Line { net: &net, wire: Wire::OpenAi, address, key: Some(KEY), tell: true, ways };
        line.ask(&json!({"model": "m", "messages": [{"role": "user", "content": "Hi"}], "max": 7}), None, None).unwrap();
        line.ask(&json!({"model": "m", "messages": [{"role": "user", "content": "Hi"}]}), None, None).unwrap();
        let sent = net.0.lock();
        assert_eq!((&sent[0][there], sent[0].get(not)), (&json!(7), None), "{address} {ways}");
        assert!(sent[1].get(there).is_none() && sent[1].get(not).is_none());
    }
    // and from the data of a vendor to the line
    let (at, got) = server(vec![page("200 OK", "", &json!({"choices": [{"message": {"content": "ok"}, "finish_reason": "stop"}]}).to_string())]);
    let w = World::new();
    let id = w.account("ada", false, &at);
    w.ok("ada", "aiaccounts.choose", json!({"id": id, "models": [{"model": "small"}]}));
    w.ok("ada", "aiaccounts.ask", json!({"model": format!("{id}:small"), "messages": [{"role": "user", "content": "Hi"}], "max": 7}));
    assert!(got.lock()[0].contains(r#""max_completion_tokens":7"#) && !got.lock()[0].contains("max_tokens"));
}

#[test]
fn a_call_may_start_at_the_vendors_own_server_and_nowhere_else() {
    let (at, got) = server(vec![yes()]);
    let w = World::beside(true, Some(Arc::new(Fixed(at.clone()))));
    let keep = |address: &str| {
        let i = json!({"vendor": "fixed", "title": "Here", "address": address, "key": KEY});
        w.core.call_as(&Identity::new("ada", "ada", &["admin"]), "aiaccounts.mine.keep", i, None).map(|r| r.output["id"].as_str().unwrap().to_string())
    };
    let id = keep(&at).unwrap();
    assert_eq!(w.ok("ada", "aiaccounts.call", json!({"account": id, "call": "live"}))["status"], 200);
    assert!(got.lock()[0].starts_with("GET /alpha/live/models HTTP/1.1\r\n"), "{}", got.lock()[0]);
    // on an address that is not the vendor's own, the rest of the server may be somebody else's
    if let Ok(other) = keep(&format!("{at}/tenant")) {
        assert_eq!(why(w.call("ada", "aiaccounts.call", json!({"account": other, "call": "live"}))), "aiaccounts.no_such_call");
    }
    assert_eq!(got.lock().len(), 1);
}

#[test]
fn an_answer_that_is_a_sound_comes_whole_when_it_is_asked_for() {
    let sound = "HTTP/1.1 200 OK\r\ncontent-type: audio/mpeg\r\ncontent-length: 4\r\nconnection: close\r\n\r\nID3!".to_string();
    let leaky = format!("HTTP/1.1 200 OK\r\ncontent-type: audio/mpeg\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{KEY}", KEY.len());
    let (at, _) = server(vec![sound.clone(), sound, yes(), page("402 Payment Required", "", r#"{"error":"no"}"#), leaky]);
    let w = World::new();
    let id = w.account("ada", false, &at);
    let ask = |raw: bool| w.call("ada", "aiaccounts.call", json!({"account": id, "call": "key", "raw": raw}));
    assert_eq!(why(ask(false)), "aiaccounts.bad_answer");
    assert_eq!(ask(true).unwrap(), json!({"status": 200, "body": null, "headers": {}, "mime": "audio/mpeg", "data": "SUQzIQ=="}));
    // JSON stays JSON, and a refusal says why
    assert_eq!(ask(true).unwrap(), json!({"status": 200, "body": {"data": [1]}, "headers": {}}));
    assert_eq!(ask(true).unwrap(), json!({"status": 402, "body": {"error": "no"}, "headers": {}}));
    assert_eq!(why(ask(true)), "aiaccounts.bad_answer");
    w.nowhere(KEY);
}

#[test]
fn openrouter_lists_its_live_models_beside_its_address() {
    let v = VendorOpenRouter.manifest();
    let calls = serde_json::to_value(&v).unwrap()["provides"][0]["data"]["calls"].clone();
    assert!(calls.as_array().unwrap().contains(&json!({"name": "live_models", "method": "GET", "path": "/api/alpha/realtime/models", "paid": false, "at": "server"})), "{calls}");
}

/// A service that speaks and listens on an open line: it says back what it hears, and `bye` ends it.
fn talker() -> (String, Arc<Mutex<Vec<String>>>) {
    use tungstenite::{accept_hdr, handshake::server::{Request, Response}, Message};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let (at, got) = (format!("http://{}/v1", l.local_addr().unwrap()), Arc::new(Mutex::new(vec![])));
    let g: Arc<Mutex<Vec<String>>> = got.clone();
    std::thread::spawn(move || {
        while let Ok((s, _)) = l.accept() {
            let g = g.clone();
            std::thread::spawn(move || {
                #[allow(clippy::result_large_err)]
                let Ok(mut ws) = accept_hdr(s, |r: &Request, mut a: Response| {
                    g.lock().push(format!("{} {}", r.uri(), r.headers()["authorization"].to_str().unwrap()));
                    if let Some(p) = r.headers().get("sec-websocket-protocol") {
                        a.headers_mut().insert("sec-websocket-protocol", p.clone());
                    }
                    Ok(a)
                }) else { return };
                while let Ok(m) = ws.read() {
                    if m.is_close() {
                        g.lock().push("closed".into());
                    }
                    let _ = match &m {
                        Message::Text(t) if t.as_str() == "bye" => ws.close(Some(tungstenite::protocol::CloseFrame { code: 1000.into(), reason: "bye".into() })),
                        Message::Text(t) if t.as_str() == "key" => ws.send(Message::text(format!("your key is {KEY}"))),
                        Message::Text(_) | Message::Binary(_) => ws.send(m),
                        _ => Ok(()),
                    };
                }
            });
        }
    });
    (at, got)
}
/// Opens a line in the background, as the page of a call does.
fn hold(w: &Arc<World>, who: &'static str, i: Value) -> std::thread::JoinHandle<Result<Value>> {
    let w = w.clone();
    std::thread::spawn(move || w.call(who, "aiaccounts.line", i))
}

#[test]
fn a_line_stays_open_and_both_sides_speak() {
    let w = Arc::new(World::new());
    for shared in [false, true] {
        // a service of its own each time: the end of the line before may be noted late
        let (at, got) = talker();
        let name = if shared { "line-0001-shared" } else { "line-0001-own" };
        let id = w.account("ada", shared, &at);
        let held = hold(&w, "ada", json!({"account": id, "call": "talk", "line": name, "params": {"model": "in/stt 1:free"}, "messages": [{"text": "first"}], "remember": ["cost", "nowhere"]}));
        let line = |more: Value| {
            let mut i = json!({"line": name});
            i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            i
        };
        w.ok("ada", "aiaccounts.line.send", line(json!({"begin": true, "messages": [{"text": "hello"}, {"data": "AQID"}, {"text": "key"}]})));
        let mut came = vec![];
        while came.len() < 4 {
            came.extend(w.ok("ada", "aiaccounts.line.next", line(json!({"wait_ms": 5000})))["messages"].as_array().unwrap().clone());
        }
        assert_eq!(came, [json!({"text": "first"}), json!({"text": "hello"}), json!({"data": "AQID"}), json!({"text": "your key is [secret]"})]);
        assert!(got.lock()[0].starts_with(&format!("/v1/talk?model=in/stt%201:free Bearer {KEY}")), "{:?}", got.lock());
        // it is nobody else's, and its name is taken while it is open
        assert_eq!(why(w.call("kim", "aiaccounts.line.next", line(json!({})))), "aiaccounts.no_line");
        assert_eq!(why(w.call("ada", "aiaccounts.line", json!({"account": id, "call": "talk", "line": name}))), "aiaccounts.line_taken");
        // the service ends it, and that can be read once more by whoever waits
        w.ok("ada", "aiaccounts.line.send", line(json!({"messages": [{"text": "cost 1"}, {"text": "cost 2"}, {"text": "bye"}]})));
        let mut end = json!({"open": true});
        while end["open"] == true {
            end = w.ok("ada", "aiaccounts.line.next", line(json!({"wait_ms": 5000})));
        }
        assert_eq!((end["open"].clone(), end["ended"]["ended"].clone(), end["ended"]["code"].clone()), (json!(false), json!("closed"), json!(1000)));
        let done = held.join().unwrap().unwrap();
        assert_eq!((done["opened"].clone(), done["reason"].clone(), done["last"].clone()), (json!(true), json!("bye"), json!({"cost": "cost 2"})));
        assert_eq!(why(w.call("ada", "aiaccounts.line.send", line(json!({"messages": []})))), "aiaccounts.no_line");
    }
    w.nowhere(KEY);
}

#[test]
fn a_line_at_the_vendors_own_server_asks_for_its_protocol() {
    let (at, got) = talker();
    let w = Arc::new(World::beside(true, Some(Arc::new(Fixed(at.clone())))));
    let i = json!({"vendor": "fixed", "title": "Here", "address": at, "key": KEY});
    let id = w.core.call_as(&Identity::new("ada", "ada", &["admin"]), "aiaccounts.mine.keep", i, None).unwrap().output["id"].clone();
    let r = w.ok("ada", "aiaccounts.line", json!({"account": id, "call": "talk", "line": "line-0005", "messages": [{"text": "bye"}]}));
    assert_eq!((r["opened"].clone(), r["ended"].clone()), (json!(true), json!("closed")));
    assert!(got.lock()[0].starts_with("/alpha/live "), "{:?}", got.lock());
}

#[test]
fn enough_ends_a_line_after_the_last_word() {
    let (at, got) = talker();
    let w = Arc::new(World::new());
    let id = w.account("ada", false, &at);
    let held = hold(&w, "ada", json!({"account": id, "call": "talk", "line": "line-0002", "remember": ["cost"]}));
    w.ok("ada", "aiaccounts.line.send", json!({"line": "line-0002", "begin": true, "messages": [{"text": "last cost"}], "enough": true}));
    let done = held.join().unwrap().unwrap();
    // what the service said after it was enough still counts
    assert_eq!((done["ended"].clone(), done["last"].clone()), (json!("enough"), json!({"cost": "last cost"})));
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert_eq!(got.lock().last().unwrap(), "closed");
}

#[test]
fn a_line_needs_the_rights_and_the_money_of_a_call_and_is_not_one() {
    let (at, got) = talker();
    let w = Arc::new(World::new());
    let (own, shared) = (w.account("ada", false, &at), w.account("ada", true, &at));
    let line = |account: &str, call: &str| json!({"account": account, "call": call, "line": "line-0003"});
    // kim may not call with shared accounts
    assert_eq!(why(w.call("kim", "aiaccounts.line", line(&shared, "talk"))), "aiaccounts.not_found");
    assert_eq!(why(w.call("ada", "aiaccounts.line", line(&own, "dear"))), "aiaccounts.hold_needed");
    assert_eq!(why(w.call("ada", "aiaccounts.line", line(&own, "key"))), "aiaccounts.no_such_call");
    assert_eq!(why(w.call("ada", "aiaccounts.call", json!({"account": own, "call": "talk"}))), "aiaccounts.no_such_call");
    assert!(got.lock().is_empty());
}

#[test]
fn a_refused_line_says_with_what() {
    let (at, _) = server(vec![page("402 Payment Required", "", "{}")]);
    let w = World::new();
    let id = w.account("ada", false, &at);
    let r = w.ok("ada", "aiaccounts.line", json!({"account": id, "call": "talk", "line": "line-0004"}));
    assert_eq!((r["opened"].clone(), r["ended"].clone(), r["status"].clone()), (json!(false), json!("refused"), json!(402)));
    let end = w.ok("ada", "aiaccounts.line.next", json!({"line": "line-0004"}));
    assert_eq!(end["ended"]["status"], 402);
}
