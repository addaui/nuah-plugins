// SPDX-License-Identifier: Apache-2.0
//! What a product needs of an answer: that it comes while it is written and can be stopped, calls tools, reads pictures, says when it is not
//! whole and what it cost. Over real lines to small servers on this machine; every key here is made up.
use nuah_adapters::*;
use nuah_ai_accounts::*;
use nuah_kernel::*;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const KEY: &str = "made-up-key-abcdef-1234";

/// A follower's product: it owns `sheets.sheet`, shows what comes, and stops when it has heard its fill.
#[derive(Clone, Default)]
struct Sheets {
    heard: Arc<Mutex<Vec<Value>>>,
    enough: Arc<Mutex<Option<String>>>,
}
impl Plugin for Sheets {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/sheets", "version": "1", "namespaces": ["sheets"], "requires": {"extension_points": ["aiaccounts.follower@^1"]},
            "provides": [{"extension_point": "aiaccounts.follower", "operations": ["sheets.hear"], "data": {"types": ["sheets.sheet", "others.thing"], "op": "sheets.hear"}}],
            "permissions": {"sheets.hear": {"description": "Tell what is written", "default": ["plugin:@nuah/ai-accounts"]}},
            "operations": {"sheets.hear": {"kind": "command", "permission": "sheets.hear", "input": {"type": "object"}, "output": {"type": "object"}}}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("aiaccounts.follower", |_, _| Ok(json!({})));
        let me = self.clone();
        b.op("sheets.hear", move |tx, i| {
            let mut i = i;
            i["for"] = json!(tx.who().acting_for);
            let mut heard = me.heard.lock();
            heard.push(i);
            if *me.enough.lock() == Some("broken".into()) {
                return Err(Error::internal("the sheet is gone"));
            }
            let all: String = heard.iter().filter_map(|h| h["text"].as_str()).collect();
            Ok(json!({"go_on": me.enough.lock().as_ref().is_none_or(|e| !all.contains(e.as_str()))}))
        });
    }
}

/// It brings accounts from somewhere else: shared ones as itself, a person's own as that person.
struct Mover;
impl Plugin for Mover {
    fn manifest(&self) -> Manifest {
        let out = |permission: &str| json!({"kind": "outbound", "permission": permission, "input": {"type": "object"}, "output": {"type": "object"}});
        serde_json::from_value(json!({"id": "@test/mover", "version": "1", "namespaces": ["mover"], "requires": {"capabilities": ["call:@nuah/ai-accounts:aiaccounts.import", "call:@nuah/ai-accounts:aiaccounts.import.permit", "call:@nuah/ai-accounts:aiaccounts.mine.import"]},
            "permissions": {"mover.use": {"description": "Move", "default": ["admin", "member"]}}, "operations": {"mover.shared": out("mover.use"), "mover.mine": out("mover.use"), "mover.permit": out("mover.use")}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.outbound("mover.shared", |cx, i| cx.call_as_self("aiaccounts.import", i));
        b.outbound("mover.permit", |cx, _| cx.call_as_self("aiaccounts.import.permit", json!({})));
        b.outbound("mover.mine", |cx, i| {
            let mut i = i;
            i["permit"] = cx.call_as_self("aiaccounts.import.permit", json!({}))?["permit"].clone();
            cx.call("aiaccounts.mine.import", i)
        });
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
struct EverybodyPlugin;
impl Plugin for EverybodyPlugin {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/everybody", "version": "1", "fills": "auth"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Auth(Arc::new(Everybody))))
    }
}
fn who(name: &str) -> Identity {
    Identity::new(name, name, &[if name == "boss" { "admin" } else { "member" }])
}

type Heard = Arc<Mutex<Vec<String>>>;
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
struct LogPlugin(Heard);
impl Plugin for LogPlugin {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/log", "version": "1", "fills": "log"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Log(Arc::new(Log(self.0.clone())))))
    }
}

struct Usage(Arc<Mutex<Vec<Value>>>);
impl Plugin for Usage {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@nuah/usage", "version": "0.1.0", "namespaces": ["usage"], "operations": {"usage.correct": {"kind": "command", "signed_in": true, "output": {"type": "object"}, "input": {"type": "object"}}, "usage.record": {"kind": "command", "signed_in": true, "output": {"type": "object"},
            "input": {"type": "object", "required": ["source", "what", "units"], "additionalProperties": false, "properties": {"source": {"type": "string"}, "what": {"type": "string"}, "units": {"type": "object", "additionalProperties": {"type": "number"}},
                "cost": {"type": "object"}, "item": {"type": "object"}, "ok": {"type": "boolean"}, "shared": {"type": "boolean"}, "estimated": {"type": "boolean"}}}}}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let kept = self.0.clone();
        b.op("usage.record", move |_, i| {
            let mut kept = kept.lock();
            kept.push(i);
            Ok(json!({"id": format!("u{}", kept.len())}))
        });
        let kept = self.0.clone();
        b.op("usage.correct", move |_, i| {
            kept.lock().push(json!({"correct": i}));
            Ok(json!({"corrected": true}))
        });
    }
}
/// A book of limits that cannot be read by one person.
struct Budgets;
impl Plugin for Budgets {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@nuah/budgets", "version": "0.1.0", "namespaces": ["budgets"], "operations": {"budgets.check": {"kind": "query"},
            "budgets.reserve": {"kind": "command", "signed_in": true, "output": {"type": "object"}, "input": {"type": "object", "required": ["source", "what", "item"]}},
            "budgets.settle": {"kind": "command", "signed_in": true, "output": {"type": "object"}, "input": {"type": "object", "required": ["id"]}}}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.op("budgets.check", |_, _| Err(Error::internal("only looking is not enough")));
        b.op("budgets.reserve", |tx, _| if tx.who().acting_for.as_deref() == Some("lost") { Err(Error::internal("the budget cannot be read")) } else { Ok(json!({"allowed": true, "id": "h1"})) });
        b.op("budgets.settle", |_, _| Ok(json!({"settled": true})));
    }
}

/// The real network client, which reaches this machine and nothing else: a check that fails must not send anything out of here.
struct Near(Arc<dyn Net>);
impl Near {
    fn here(r: &NetRequest) -> Result<()> {
        if r.url.starts_with("http://127.0.0.1:") { Ok(()) } else { Err(Error::internal("a test wanted to leave this machine")) }
    }
}
impl Net for Near {
    fn name(&self) -> &str {
        "@test/near"
    }
    fn fetch(&self, r: &NetRequest) -> Result<NetResponse> {
        Near::here(r)?;
        self.0.fetch(r)
    }
    fn fetch_stream(&self, r: &NetRequest, on: &mut dyn FnMut(&[u8]) -> bool) -> Result<NetResponse> {
        Near::here(r)?;
        self.0.fetch_stream(r, on)
    }
}
struct NearPlugin;
impl Plugin for NearPlugin {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/near", "version": "1", "fills": "net"})).unwrap()
    }
    fn fill(&self, v: &Value) -> Result<Option<PortImpl>> {
        let Some(PortImpl::Net(real)) = (NetPublic { allow_private: true }).fill(v)? else { panic!("no network client") };
        Ok(Some(PortImpl::Net(Arc::new(Near(real)))))
    }
}

struct World {
    core: Core,
    sheets: Sheets,
    used: Arc<Mutex<Vec<Value>>>,
    heard: Heard,
    told: Mutex<Vec<String>>,
}
const ALL: [&str; 8] = ["@nuah/usage", "@test/sheets", "@test/mover", "@nuah/ai-vendor-anthropic", "@nuah/ai-vendor-anthropic-compatible", "@nuah/ai-vendor-gemini", "@nuah/ai-vendor-openrouter", "@nuah/ai-vendor-opencode-go"];

/// A vendor of the test's own that speaks Gemini at an address of this machine, with the ways of the real ones.
struct Here(String);
impl Plugin for Here {
    fn manifest(&self) -> Manifest {
        let field = |k: &str, kind: &str, required: bool| json!({"key": k, "title": k, "kind": kind, "required": required});
        serde_json::from_value(json!({"id": format!("@test/{}", self.0), "version": "1", "requires": {"extension_points": ["aiaccounts.vendor@^1.1"]}, "provides": [{"extension_point": "aiaccounts.vendor", "data":
            {"id": self.0, "title": "Here", "wire": if self.0 == "router" { "openai" } else { "gemini" }, "charges": true, "charge_path": "generation?id=", "cache_marks": ["anthropic/"], "session_header": "x-session",
                "fields": [field("address", "text", true), field("key", "secret", true)]}}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("aiaccounts.vendor", |_, _| Ok(json!({})));
    }
}

impl World {
    fn new() -> World {
        let mut on = ALL.to_vec();
        on.extend(["@test/router", "@test/google"]);
        World::with(&on)
    }
    fn with(beside: &[&str]) -> World {
        static N: AtomicUsize = AtomicUsize::new(0);
        let file = std::env::temp_dir().join(format!("nuah-ai-answers-{}-{}.key", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let (sheets, used, heard) = (Sheets::default(), Arc::new(Mutex::new(vec![])), Heard::default());
        let net = NearPlugin;
        let mut on = vec!["@nuah/db-memory", "@test/everybody", "@nuah/secrets-file", "@nuah/policy-roles", "@nuah/clock-system", "@nuah/ids-random", "@test/log", "@nuah/ai-accounts"];
        let net_id = net.manifest().id;
        on.push(&net_id);
        on.extend(beside);
        let catalog = Catalog(vec![Arc::new(AdapterMemory), Arc::new(EverybodyPlugin), Arc::new(SecretsFile), Arc::new(PolicyRoles), Arc::new(StdClock), Arc::new(StdIds), Arc::new(net), Arc::new(LogPlugin(heard.clone())), Arc::new(AiAccounts),
            Arc::new(VendorAnthropic), Arc::new(VendorAnthropicCompatible), Arc::new(VendorGemini), Arc::new(VendorOpenRouter), Arc::new(VendorOpenCodeGo), Arc::new(Here("router".into())), Arc::new(Here("google".into())),
            Arc::new(Usage(used.clone())), Arc::new(Budgets), Arc::new(sheets.clone()), Arc::new(Mover)]);
        let mut p = Profile { name: "t".into(), enabled: on.iter().map(|s| s.to_string()).collect(), ..Default::default() };
        let mut mine: Vec<String> = ["net", "secrets", "emit"].map(String::from).to_vec();
        for (plugin, op) in [("@nuah/usage", "usage.record"), ("@nuah/usage", "usage.correct"), ("@nuah/budgets", "budgets.check"), ("@nuah/budgets", "budgets.reserve"), ("@nuah/budgets", "budgets.settle"), ("@test/sheets", "sheets.hear")] {
            if beside.contains(&plugin) {
                mine.push(format!("call:{plugin}:{op}"));
            }
        }
        p.grants.insert("@nuah/ai-accounts".into(), mine);
        if beside.contains(&"@test/mover") {
            p.grants.insert("@test/mover".into(), ["import", "import.permit", "mine.import"].map(|o| format!("call:@nuah/ai-accounts:aiaccounts.{o}")).to_vec());
            p.permissions.insert("aiaccounts.import".into(), vec!["plugin:@test/mover".into()]);
        }
        p.settings.insert("@nuah/secrets-file".into(), json!({"key_file": file}));
        p.telemetry.level = Some("trace".into());
        let d = Distribution { name: "t".into(), catalog, profile: p };
        let core = Core::start(&d).unwrap_or_else(|p| panic!("{:#?}", p.iter().map(|x| &x.message).collect::<Vec<_>>()));
        World { core, sheets, used, heard, told: Default::default() }
    }
    fn call(&self, w: &str, op: &str, i: Value) -> Result<Value> {
        let r = self.core.call_as(&who(w), op, i, None).map(|r| r.output);
        self.told.lock().push(r.as_ref().map_or_else(|e| json!(e).to_string(), |v| v.to_string()));
        r
    }
    fn ok(&self, w: &str, op: &str, i: Value) -> Value {
        self.call(w, op, i).unwrap_or_else(|e| panic!("{op}: {e:?}"))
    }
    fn why(&self, w: &str, op: &str, i: Value) -> String {
        match self.call(w, op, i) {
            Ok(v) => panic!("{op} should be refused, answered {v}"),
            Err(e) => e.reason.unwrap_or_else(|| format!("{:?}", e.category)),
        }
    }
    /// A shared account at this address with these models, brought so that no request is spent on it.
    fn account(&self, vendor: &str, at: &str, models: Value) -> String {
        static N: AtomicUsize = AtomicUsize::new(0);
        let id = format!("s-{}", N.fetch_add(1, Ordering::SeqCst));
        self.ok("boss", "mover.shared", json!({"id": id, "vendor": vendor, "title": "Here", "address": at, "key": KEY, "models": models}));
        id
    }
    fn follow(&self, id: &str, q: Value) -> Result<Value> {
        let mut q = q;
        q["model"] = json!(format!("{id}:{}", q["model"].as_str().unwrap()));
        q["item"] = json!({"type": "sheets.sheet", "id": "one"});
        self.call("ada", "aiaccounts.ask", q)
    }
    fn shown(&self) -> String {
        self.sheets.heard.lock().iter().filter_map(|h| h["text"].as_str().map(String::from)).collect()
    }
    fn nowhere(&self, secret: &str) {
        while self.core.drain_listeners().unwrap() > 0 {}
        self.core.flush_telemetry(Duration::from_secs(2));
        let all = format!("{:?}{:?}{:?}{:?}", self.told.lock(), self.heard.lock(), self.used.lock(), self.sheets.heard.lock());
        assert!(!all.contains(secret), "a key got out");
    }
}

/// What a server does for one request.
enum Do {
    /// Answer with this whole body.
    Say(Value),
    /// Write these pieces, a moment between them, then end properly.
    Write(Vec<String>),
    /// Write these pieces, then break off before the length that was promised.
    Break(Vec<String>),
    /// Write these pieces, or not even that it answers, then say nothing until the line is closed.
    Hush(Option<Vec<String>>),
}
struct Server {
    at: String,
    /// The requests, whole.
    got: Arc<Mutex<Vec<String>>>,
    /// How many pieces of streams it got rid of.
    wrote: Arc<AtomicUsize>,
    done: Mutex<Option<std::thread::JoinHandle<()>>>,
}
impl Server {
    /// Wait until it has answered all it was to answer.
    fn end(&self) {
        self.done.lock().take().unwrap().join().unwrap();
    }
    fn body(&self, n: usize) -> Value {
        serde_json::from_str(self.got.lock()[n].split_once("\r\n\r\n").unwrap().1).unwrap()
    }
}
fn server(does: Vec<Do>) -> Server {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}/v1", l.local_addr().unwrap());
    let (got, wrote) = (Arc::new(Mutex::new(vec![])), Arc::new(AtomicUsize::new(0)));
    let (g, n) = (got.clone(), wrote.clone());
    let done = std::thread::spawn(move || {
        for what in does {
            let (mut s, _) = l.accept().unwrap();
            s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let (mut all, mut buf) = (vec![], [0u8; 65536]);
            loop {
                let n = s.read(&mut buf).unwrap_or(0);
                all.extend_from_slice(&buf[..n]);
                let t = String::from_utf8_lossy(&all);
                let whole = t.split_once("\r\n\r\n").is_some_and(|(h, b)| b.len() >= h.to_lowercase().lines().find_map(|l| l.strip_prefix("content-length: ").and_then(|n| n.trim().parse().ok())).unwrap_or(0));
                if n == 0 || whole {
                    break;
                }
            }
            g.lock().push(String::from_utf8_lossy(&all).to_string());
            let mut hushed = false;
            let (pieces, breaks) = match what {
                Do::Say(v) => {
                    let b = v.to_string();
                    let _ = s.write_all(format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{b}", b.len()).as_bytes());
                    continue;
                }
                Do::Write(p) => (p, false),
                Do::Break(p) => (p, true),
                Do::Hush(None) => {
                    assert_eq!(s.read(&mut buf).expect("the line is closed"), 0);
                    continue;
                }
                Do::Hush(Some(p)) => {
                    hushed = true;
                    (p, true)
                }
            };
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n");
            for p in pieces {
                if s.write_all(format!("{:x}\r\n{p}\r\n", p.len()).as_bytes()).is_err() {
                    break;
                }
                n.fetch_add(1, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(15));
            }
            if hushed {
                assert!(s.read(&mut buf).map_or_else(|e| e.kind() == std::io::ErrorKind::ConnectionReset, |n| n == 0), "the line is closed");
            }
            if !breaks {
                let _ = s.write_all(b"0\r\n\r\n");
            }
        }
    });
    Server { at, got, wrote, done: Mutex::new(Some(done)) }
}
fn events(all: &[Value]) -> Vec<String> {
    all.iter().map(|v| format!("data: {v}\n\n")).collect()
}
/// The same bytes, cut at places that suit nobody.
fn shredded(all: Vec<String>) -> Vec<String> {
    all.concat().as_bytes().chunks(37).map(|c| String::from_utf8(c.to_vec()).unwrap()).collect()
}
fn small(price: Value) -> Value {
    json!([{"model": "small", "price": price}])
}
fn hi(model: &str) -> Value {
    json!({"model": model, "messages": [{"role": "user", "content": "Hi"}]})
}
fn delta(d: Value) -> Value {
    json!({"id": "gen-1", "choices": [{"delta": d, "finish_reason": null}]})
}
fn tool() -> Value {
    json!([{"name": "look", "description": "Look something up", "schema": {"type": "object", "properties": {"q": {"type": "string"}, "default": {"type": "string"}}, "additionalProperties": false}}])
}

fn openai_call() -> Vec<Value> {
    vec![delta(json!({"content": "Let me "})), delta(json!({"content": "look."})),
        delta(json!({"tool_calls": [{"index": 0, "id": "c1", "function": {"name": "look", "arguments": "{\"q\":"}}]})), delta(json!({"tool_calls": [{"index": 0, "function": {"arguments": "\"sea\"}"}}]})),
        json!({"id": "gen-1", "choices": [{"delta": {}, "finish_reason": "tool_calls"}]}), json!({"id": "gen-1", "choices": [], "usage": {"prompt_tokens": 1000, "completion_tokens": 100, "prompt_tokens_details": {"cached_tokens": 400}}})]
}
fn anthropic_call() -> Vec<Value> {
    vec![json!({"type": "message_start", "message": {"id": "msg_1", "usage": {"input_tokens": 600, "cache_read_input_tokens": 400, "cache_creation_input_tokens": 0, "output_tokens": 1}}}),
        json!({"type": "content_block_start", "index": 0, "content_block": {"type": "thinking", "thinking": "", "signature": ""}}), json!({"type": "content_block_delta", "index": 0, "delta": {"type": "thinking_delta", "thinking": "The sea?"}}), json!({"type": "content_block_delta", "index": 0, "delta": {"type": "signature_delta", "signature": "sig"}}),
        json!({"type": "content_block_start", "index": 1, "content_block": {"type": "text", "text": ""}}), json!({"type": "content_block_delta", "index": 1, "delta": {"type": "text_delta", "text": "Let me look."}}),
        json!({"type": "content_block_start", "index": 2, "content_block": {"type": "tool_use", "id": "c1", "name": "look", "input": {}}}), json!({"type": "content_block_delta", "index": 2, "delta": {"type": "input_json_delta", "partial_json": "{\"q\":"}}), json!({"type": "content_block_delta", "index": 2, "delta": {"type": "input_json_delta", "partial_json": "\"sea\"}"}}),
        json!({"type": "message_delta", "delta": {"stop_reason": "tool_use"}, "usage": {"output_tokens": 100}}), json!({"type": "message_stop"})]
}
fn gemini_call() -> Vec<Value> {
    let part = |p: Value| json!({"responseId": "r1", "candidates": [{"content": {"parts": [p]}}]});
    vec![part(json!({"text": "The sea?", "thought": true})), part(json!({"text": "Let me "})), part(json!({"text": "look."})),
        json!({"responseId": "r1", "candidates": [{"content": {"parts": [{"functionCall": {"name": "look", "args": {"q": "sea"}}, "thoughtSignature": "sig"}]}, "finishReason": "STOP"}], "usageMetadata": {"promptTokenCount": 1000, "cachedContentTokenCount": 400, "candidatesTokenCount": 60, "thoughtsTokenCount": 40}})]
}

#[test]
fn each_format_streams_an_answer_and_a_tool_call() {
    let price = json!({"input": 2.0, "output": 10.0, "cached": 0.2, "currency": "EUR"});
    for (vendor, said, id) in [("compatible", openai_call(), "c1"), ("anthropic-compatible", anthropic_call(), "c1"), ("google", gemini_call(), "call_0")] {
        let w = World::new();
        let s = server(vec![Do::Write(shredded(events(&said)))]);
        let account = w.account(vendor, &s.at, small(price.clone()));
        let mut q = hi("small");
        q["tools"] = tool();
        let a = w.follow(&account, q).unwrap();
        s.end();
        assert_eq!((&a["text"], &a["tool_calls"], a.get("cut")), (&json!("Let me look."), &json!([{"id": id, "name": "look", "arguments": {"q": "sea"}}]), None), "{vendor}");
        assert_eq!(a["usage"], json!({"input": 1000, "output": 100, "cached": 400}), "{vendor}");
        // 600 at 2, 400 at 0.2 and 100 at 10, for a million
        assert_eq!((&a["cost"], &a["cost_from"], &a["used"]), (&json!({"amount": 0.00228, "currency": "EUR"}), &json!("prices"), &json!("u1")), "{vendor}");
        assert_eq!(w.shown(), "Let me look.", "{vendor}");
        let heard = w.sheets.heard.lock().clone();
        assert!(heard.len() > 1, "{vendor}: it came in pieces");
        assert!(heard.iter().all(|h| h["for"] == "ada" && h["item"] == json!({"type": "sheets.sheet", "id": "one"})));
        assert_eq!(a["state"].is_object(), vendor != "compatible");
        w.nowhere(KEY);
    }
}

#[test]
fn an_answer_stopped_half_way_closes_the_line_and_keeps_what_came() {
    for (vendor, word) in [("compatible", (|n| delta(json!({"content": format!("w{n} ")}))) as fn(usize) -> Value), ("anthropic-compatible", |n| json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": format!("w{n} ")}})),
        ("google", |n| json!({"candidates": [{"content": {"parts": [{"text": format!("w{n} ")}]}}]}))] {
        let w = World::new();
        let s = server(vec![Do::Write(events(&(0..400).map(word).collect::<Vec<_>>()))]);
        let id = w.account(vendor, &s.at, small(json!({"input": 2.0, "output": 10.0, "currency": "USD"})));
        *w.sheets.enough.lock() = Some("w9 ".into());
        let started = Instant::now();
        let a = w.follow(&id, hi("small")).unwrap();
        assert!(started.elapsed() < Duration::from_secs(4), "{vendor}: it did not wait for the rest");
        assert_eq!((&a["cut"], &a["cut_by"]), (&json!(true), &json!("stop")), "{vendor}");
        assert!(a["text"].as_str().unwrap().contains("w9 ") && a["guess"]["output"].as_u64().unwrap() > 0);
        // nobody said what it cost
        assert!(a.get("cost").is_none() && a["usage"].get("output").is_none(), "{a}");
        assert_eq!(w.used.lock()[0]["units"], json!({"calls": 1, "partial": 1}));
        s.end();
        assert!(s.wrote.load(Ordering::SeqCst) < 300, "{vendor}: the service noticed");
        assert_eq!(s.got.lock().len(), 1);
    }
}

/// The service thinks and says nothing. Whoever follows is asked about once a second all the same.
#[test]
fn a_silent_service_can_be_stopped_and_what_it_cost_is_not_known() {
    for (before, said) in [(None, ""), (Some(vec![]), ""), (Some(events(&[delta(json!({"content": "Half"}))])), "Half")] {
        let w = World::new();
        let s = server(vec![Do::Hush(before)]);
        let id = w.account("compatible", &s.at, small(json!({"input": 2.0, "output": 10.0, "currency": "USD"})));
        *w.sheets.enough.lock() = Some(said.into());
        let started = Instant::now();
        let a = w.follow(&id, hi("small")).unwrap();
        assert!(started.elapsed() < Duration::from_secs(4), "it did not wait for the service");
        assert_eq!((&a["text"], &a["cut"], &a["cut_by"]), (&json!(said), &json!(true), &json!("stop")));
        assert!(a.get("cost").is_none() && a["usage"].get("output").is_none() && a["guess"].is_object(), "{a}");
        let used = w.used.lock()[0].clone();
        assert!(used["units"] == json!({"calls": 1, "partial": 1}) && used.get("cost").is_none(), "{used}");
        s.end();
    }
}

#[test]
fn a_service_that_thinks_long_is_waited_for_while_somebody_wants_it() {
    let w = World::new();
    let s = server(vec![Do::Hush(None)]);
    let id = w.account("compatible", &s.at, json!([{"model": "small"}]));
    *w.sheets.enough.lock() = Some("never".into());
    let sheets = w.sheets.clone();
    std::thread::scope(|t| {
        t.spawn(|| {
            std::thread::sleep(Duration::from_millis(2600));
            assert!(sheets.heard.lock().len() >= 2, "asked while nothing came");
            *sheets.enough.lock() = Some("".into());
        });
        assert_eq!(w.follow(&id, hi("small")).unwrap()["cut_by"], "stop");
    });
    s.end();
}

#[test]
fn a_private_account_is_followed_too_and_a_follower_that_fails_stops_the_spending() {
    let w = World::new();
    let words = |n: usize| Do::Write(events(&(0..n).map(|n| delta(json!({"content": format!("w{n} ")}))).chain([json!({"choices": [{"delta": {}, "finish_reason": "stop"}]})]).collect::<Vec<_>>()));
    let s = server(vec![words(3), words(400)]);
    w.ok("boss", "mover.mine", json!({"id": "m-1", "vendor": "compatible", "address": s.at, "key": KEY, "models": [{"model": "small"}]}));
    let q = json!({"model": "m-1:small", "messages": [{"role": "user", "content": "Hi"}], "item": {"type": "sheets.sheet", "id": "one"}});
    assert_eq!(w.ok("boss", "aiaccounts.ask", q.clone())["text"], "w0 w1 w2 ");
    assert_eq!((w.shown().as_str(), &w.sheets.heard.lock()[0]["for"]), ("w0 w1 w2 ", &json!("boss")));
    // the record is hers and names the account it was paid with, as only she is shown
    let used = w.used.lock()[0].clone();
    assert_eq!((&used["item"], used.get("shared")), (&json!({"type": "aiaccounts.account", "id": "m-1"}), Some(&json!(false))));
    *w.sheets.enough.lock() = Some("broken".into());
    assert_eq!(w.ok("boss", "aiaccounts.ask", q)["cut_by"], "stop");
    s.end();
    assert!(s.wrote.load(Ordering::SeqCst) < 100);
    w.nowhere(KEY);
}

#[test]
fn an_answer_that_is_not_whole_says_so_and_its_calls_are_not_to_be_run() {
    let cut = |v: &str| match v {
        "compatible" => json!({"choices": [{"delta": {}, "finish_reason": "length"}]}),
        "google" => json!({"candidates": [{"finishReason": "MAX_TOKENS"}]}),
        _ => json!({"type": "message_delta", "delta": {"stop_reason": "max_tokens"}}),
    };
    for (vendor, said, end) in [("compatible", openai_call(), 4), ("anthropic-compatible", anthropic_call(), 9), ("google", gemini_call(), 3)] {
        let w = World::new();
        let mut limit = said[..end].to_vec();
        limit.push(cut(vendor));
        let s = server(vec![Do::Write(events(&limit)), Do::Break(events(&said[..end])), Do::Break(vec![])]);
        let id = w.account(vendor, &s.at, small(json!({"input": 2.0, "output": 10.0, "currency": "USD"})));
        for by in [Value::Null, json!("lost")] {
            let a = w.follow(&id, hi("small")).unwrap();
            assert_eq!((&a["cut"], &a["cut_by"]), (&json!(true), &by), "{vendor}");
            assert!(a["tool_calls"].as_array().into_iter().flatten().all(|c| c["invalid"] == true) && a.get("state").is_none(), "{vendor}: {a}");
            assert!(a["text"].as_str().unwrap().starts_with("Let me") && a.get("cost").is_none(), "{vendor}: {a}");
        }
        // a line that broke before a word came: whether it was paid for is not known, and it is not asked again
        let e = w.follow(&id, hi("small")).unwrap_err();
        assert_eq!((e.reason.as_deref(), &e.params["outcome"]), (Some("aiaccounts.no_answer"), &json!("unknown")), "{vendor}");
        s.end();
        assert_eq!(s.got.lock().len(), 3);
    }
}

#[test]
fn a_limit_that_cannot_be_read_sends_nothing_for_a_stream_either() {
    let mut on = ALL.to_vec();
    on.push("@nuah/budgets");
    let w = World::with(&on);
    let s = server(vec![Do::Write(events(&openai_call()))]);
    let id = w.account("compatible", &s.at, small(json!({"input": 2.0, "output": 10.0, "currency": "USD"})));
    let mut q = hi("small");
    q["model"] = json!(format!("{id}:small"));
    q["item"] = json!({"type": "sheets.sheet", "id": "one"});
    assert_eq!(w.why("lost", "aiaccounts.ask", q), "aiaccounts.budget_unknown");
    assert!(s.got.lock().is_empty() && w.sheets.heard.lock().is_empty() && w.used.lock().is_empty());
}

#[test]
fn a_service_that_does_not_stream_is_read_whole_and_nobody_listening_asks_for_no_stream() {
    let w = World::new();
    let whole = || Do::Say(json!({"choices": [{"message": {"content": "Hello"}, "finish_reason": "stop"}]}));
    let s = server(vec![whole(), whole(), whole()]);
    let id = w.account("compatible", &s.at, small(json!({"input": 2.0, "output": 10.0, "currency": "USD"})));
    let a = w.follow(&id, hi("small")).unwrap();
    // it said nothing of what it used, so nobody knows what it cost
    assert_eq!((&a["text"], &a["usage"], a.get("cost"), a.get("cut")), (&json!("Hello"), &json!({}), None, None));
    assert_eq!(w.used.lock()[0].get("cost"), None);
    // a type that somebody only claims has no follower
    for item in [json!({"type": "others.thing", "id": "1"}), json!({"type": "nobody.thing", "id": "1"})] {
        w.ok("ada", "aiaccounts.ask", json!({"model": format!("{id}:small"), "messages": [{"role": "user", "content": "Hi"}], "item": item}));
    }
    s.end();
    assert_eq!((0..3).map(|n| s.body(n)["stream"] == true).collect::<Vec<_>>(), [true, false, false]);
}

#[test]
fn a_key_the_service_repeats_in_two_pieces_is_shown_to_nobody() {
    let w = World::new();
    let (a, b) = KEY.split_at(9);
    let s = server(vec![Do::Write(events(&[delta(json!({"content": format!("It is {a}")})), delta(json!({"content": b})), delta(json!({"content": " there"})), json!({"choices": [{"delta": {}, "finish_reason": "stop"}]})]))]);
    let id = w.account("compatible", &s.at, small(json!({"input": 2.0, "output": 10.0, "currency": "USD"})));
    let answer = w.follow(&id, hi("small")).unwrap();
    assert_eq!((answer["text"].as_str().unwrap(), w.shown().as_str()), ("It is [secret] there", "It is [secret] there"));
    assert!(!w.shown().contains(a));
    w.nowhere(KEY);
}

#[test]
fn pictures_tools_thinking_and_the_cache_go_out_as_each_service_wants_them() {
    let w = World::new();
    let end = |v: &str| match v {
        "google" => json!({"candidates": [{"content": {"parts": [{"text": "ok"}]}, "finishReason": "STOP"}]}),
        "anthropic-compatible" => json!({"content": [{"type": "text", "text": "ok"}], "stop_reason": "end_turn"}),
        _ => json!({"choices": [{"message": {"content": "ok"}, "finish_reason": "stop"}]}),
    };
    let ask = |vendor: &str, model: &str, thinking: &str, state: Value| {
        let s = server(vec![Do::Say(end(vendor))]);
        let id = w.account(vendor, &s.at, json!([{"model": model}]));
        let mut said = json!({"role": "assistant", "content": "Let me look.", "tool_calls": [{"id": "c1", "name": "look", "arguments": {"q": "sea"}}]});
        if state.is_object() {
            said["state"] = state;
        }
        w.ok("ada", "aiaccounts.ask", json!({"model": format!("{id}:{model}"), "tools": tool(), "thinking": thinking, "cache": true, "messages": [{"role": "system", "content": "Be brief"},
            {"role": "user", "content": [{"type": "text", "text": "What is this?"}, {"type": "image", "mime": "image/png", "data": "AAAA"}]}, said, {"role": "tool", "tool_call_id": "c1", "content": "blue"}, {"role": "user", "content": "And?"}]}));
        s.end();
        let head = s.got.lock()[0].split("\r\n\r\n").next().unwrap().to_string();
        (s.body(0), head)
    };
    let (b, head) = ask("router", "anthropic/small", "effort:high", Value::Null);
    let mark = json!({"type": "ephemeral"});
    assert!(head.starts_with("POST /v1/chat/completions") && !head.contains("x-session"));
    assert_eq!((&b["reasoning_effort"], &b["tools"][0]["function"]["name"], &b["messages"][1]["content"][1]), (&json!("high"), &json!("look"), &json!({"type": "image_url", "image_url": {"url": "data:image/png;base64,AAAA"}})));
    assert_eq!((&b["messages"][0]["content"][0]["cache_control"], &b["messages"][4]["content"][0]["cache_control"], &b["messages"][3]["tool_call_id"]), (&mark, &mark, &json!("c1")));
    assert_eq!(b["messages"][2]["tool_calls"][0]["function"]["arguments"], "{\"q\":\"sea\"}");
    // a model that keeps by itself gets no marks
    assert!(!ask("router", "other/small", "", Value::Null).0.to_string().contains("cache_control"));

    let thought = json!({"wire": "anthropic", "model": "small", "parts": [{"type": "thinking", "thinking": "Hm", "signature": "sig", "more": 1}, {"type": "tool_use", "id": "c1", "name": "look", "input": {"q": "sea"}}]});
    let (b, _) = ask("anthropic-compatible", "small", "adaptive:medium", thought.clone());
    assert_eq!((&b["thinking"], &b["output_config"], &b["max_tokens"]), (&json!({"type": "adaptive", "display": "summarized"}), &json!({"effort": "medium"}), &json!(16000)));
    assert_eq!(b["messages"][0]["content"][1], json!({"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "AAAA"}}));
    assert_eq!(b["messages"][1]["content"][0], json!({"type": "thinking", "thinking": "Hm", "signature": "sig"}));
    assert_eq!(b["messages"][2]["content"], json!([{"type": "tool_result", "tool_use_id": "c1", "content": "blue"}, {"type": "text", "text": "And?", "cache_control": mark}]));
    assert_eq!(b["system"][0]["cache_control"], mark);
    // thinking goes back only to the model it is of
    assert!(!ask("anthropic-compatible", "large", "", thought).0.to_string().contains("signature"));
    // it always leaves room for the answer
    let (b, _) = ask("anthropic-compatible", "small", "budget:20000", Value::Null);
    assert!(b["max_tokens"].as_u64().unwrap() > b["thinking"]["budget_tokens"].as_u64().unwrap());

    let (b, head) = ask("google", "small", "level:low", Value::Null);
    assert!(head.starts_with("POST /v1/models/small:generateContent ") && head.to_lowercase().contains(&format!("x-goog-api-key: {KEY}")) && !head.to_lowercase().contains("authorization"));
    assert_eq!((&b["systemInstruction"]["parts"][0]["text"], &b["generationConfig"]["thinkingConfig"]["thinkingLevel"]), (&json!("Be brief"), &json!("low")));
    assert_eq!(b["contents"][0]["parts"][1], json!({"inlineData": {"mimeType": "image/png", "data": "AAAA"}}));
    assert_eq!(b["contents"][1]["parts"][1], json!({"functionCall": {"id": "c1", "name": "look", "args": {"q": "sea"}}, "thoughtSignature": "skip_thought_signature_validator"}));
    assert_eq!(b["contents"][2]["parts"], json!([{"functionResponse": {"id": "c1", "name": "look", "response": {"result": "blue"}}}, {"text": "And?"}]));
    // a word Google refuses goes; an input that is called so stays
    assert_eq!(b["tools"][0]["functionDeclarations"][0]["parameters"], json!({"type": "object", "properties": {"q": {"type": "string"}, "default": {"type": "string"}}}));
    // a way the vendor does not have is left out
    assert!(ask("google", "small", "effort:high", Value::Null).0.get("generationConfig").is_none());
}

/// What goes out for a question whose first message lasts and whose second is only for now; `more` comes after them.
fn asked_with_a_lasting_one(w: &World, vendor: &str, model: &str, more: Vec<Value>) -> Value {
    let end = if vendor == "anthropic-compatible" { json!({"content": [{"type": "text", "text": "ok"}], "stop_reason": "end_turn"}) } else { json!({"choices": [{"message": {"content": "ok"}, "finish_reason": "stop"}]}) };
    let s = server(vec![Do::Say(end)]);
    let id = w.account(vendor, &s.at, json!([{"model": model}]));
    let mut messages = vec![json!({"role": "system", "content": "Be brief"}), json!({"role": "user", "content": "Hi", "lasting": true}), json!({"role": "user", "content": "now it is 10:00"})];
    messages.extend(more);
    w.ok("ada", "aiaccounts.ask", json!({"model": format!("{id}:{model}"), "tools": tool(), "cache": true, "messages": messages}));
    s.end();
    let body = s.body(0);
    assert!(!body.to_string().contains("lasting"), "a word between plugins stays there: {body}");
    body
}
fn marks(body: &Value) -> usize {
    body.to_string().matches("cache_control").count()
}
fn one_look() -> Vec<Value> {
    vec![json!({"role": "assistant", "content": "", "tool_calls": [{"id": "c1", "name": "look", "arguments": {"q": "sea"}}]}), json!({"role": "tool", "tool_call_id": "c1", "content": "blue"})]
}

#[test]
fn a_lasting_message_is_marked_and_what_follows_is_not() {
    let (w, mark) = (World::new(), json!({"type": "ephemeral"}));
    let b = asked_with_a_lasting_one(&w, "anthropic-compatible", "small", vec![]);
    assert_eq!(b["system"][0]["cache_control"], mark);
    assert_eq!((&b["messages"][0]["content"], &b["messages"][1]["content"]), (&json!([{"type": "text", "text": "Hi", "cache_control": mark}]), &json!("now it is 10:00")));
    let b = asked_with_a_lasting_one(&w, "router", "anthropic/small", vec![]);
    assert_eq!((&b["messages"][0]["content"][0]["cache_control"], &b["messages"][1]["content"][0]["cache_control"]), (&mark, &mark));
    assert_eq!((&b["messages"][2]["content"], marks(&b)), (&json!("now it is 10:00"), 2));
}

#[test]
fn while_tools_are_used_the_end_is_marked_too() {
    let w = World::new();
    let b = asked_with_a_lasting_one(&w, "anthropic-compatible", "small", one_look());
    assert_eq!(marks(&b), 3, "{b}");
    assert!(b["messages"][3]["content"][0]["type"] == "tool_result" && b["messages"][3]["content"][0]["cache_control"].is_object(), "{b}");
    let b = asked_with_a_lasting_one(&w, "router", "anthropic/small", one_look());
    assert!(marks(&b) == 3 && b["messages"][2]["content"][0]["cache_control"].is_object(), "{b}");
}

#[test]
fn a_model_that_keeps_by_itself_gets_no_marks_with_a_lasting_message() {
    assert_eq!(marks(&asked_with_a_lasting_one(&World::new(), "router", "other/small", one_look())), 0);
}

#[test]
fn each_model_says_how_long_its_service_keeps_what_was_said() {
    let w = World::new();
    let s = server(vec![]);
    let kept = |vendor: &str, model: &str| {
        let id = w.account(vendor, &s.at, json!([{"model": model}]));
        let all = w.ok("boss", "aiaccounts.list", json!({}))["accounts"].as_array().unwrap().clone();
        all.iter().find(|a| a["id"] == id.as_str()).unwrap()["models"][0]["cache_for"].clone()
    };
    assert_eq!((kept("anthropic-compatible", "small"), kept("router", "anthropic/small"), kept("router", "other/small")), (json!(300), json!(300), json!(1800)));
}

#[test]
fn openrouter_is_told_which_chat_it_is() {
    let said = nuah_ai_accounts::VendorOpenRouter.manifest();
    assert_eq!(serde_json::to_value(&said).unwrap()["provides"][0]["data"]["session_header"], "x-session-id");
}

#[test]
fn opencode_go_marks_what_claude_should_keep() {
    let said = serde_json::to_value(nuah_ai_accounts::VendorOpenCodeGo.manifest()).unwrap();
    assert_eq!((&said["provides"][0]["data"]["cache_marks"], &said["version"]), (&json!(["claude-"]), &json!("0.1.1")));
}

#[test]
fn a_question_no_service_would_take_is_refused_before_anything() {
    let w = World::new();
    let s = server(vec![]);
    let id = w.account("compatible", &s.at, small(json!({"input": 1, "output": 1, "currency": "USD"})));
    for m in [json!({"role": "user", "content": ""}), json!({"role": "user", "content": []}), json!({"role": "tool", "content": "x"}), json!({"role": "user", "content": [{"type": "image", "mime": "image/png", "data": "a b"}]}),
        json!({"role": "user", "content": [{"type": "image", "mime": "image/svg+xml", "data": "AAAA"}]}), json!({"role": "system", "content": [{"type": "text", "text": "x"}]}), json!({"role": "user", "content": "x", "state": {}})] {
        assert_eq!(w.call("ada", "aiaccounts.ask", json!({"model": format!("{id}:small"), "messages": [m]})).unwrap_err().category, Category::Invalid, "{m}");
    }
    assert!(w.used.lock().is_empty());
}

#[test]
fn what_an_answer_cost_comes_from_the_service_or_the_prices_or_nobody() {
    let w = World::new();
    let answer = |cost: Value| Do::Say(json!({"id": "gen-1", "choices": [{"message": {"content": "ok"}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 1000, "completion_tokens": 100, "cost": cost}}));
    let priced = json!({"model": "small", "price": {"input": 2.0, "output": 10.0, "currency": "USD"}});
    for (vendor, model, charged, cost, from) in [
        ("router", &priced, json!(0.5), json!({"amount": 0.5, "currency": "USD"}), json!("service")),
        ("router", &priced, json!(0), json!({"amount": 0.0, "currency": "USD"}), json!("service")),
        // from one that is not known to tell its charges, nothing is no word
        ("compatible", &priced, json!(0), json!({"amount": 0.003, "currency": "USD"}), json!("prices")),
        ("compatible", &json!({"model": "small"}), json!(0), Value::Null, Value::Null),
        ("router", &json!({"model": "small"}), json!(-1), Value::Null, Value::Null)] {
        let s = server(vec![answer(charged)]);
        let id = w.account(vendor, &s.at, json!([model]));
        let a = w.ok("ada", "aiaccounts.ask", json!({"model": format!("{id}:small"), "messages": [{"role": "user", "content": "Hi"}]}));
        assert_eq!((&a["cost"], &a["cost_from"]), (&cost, &from), "{vendor}");
        assert_eq!(w.used.lock().last().unwrap()["cost"], cost);
    }
}

#[test]
fn a_service_that_can_be_asked_afterwards_tells_what_a_stopped_answer_cost() {
    let w = World::new();
    let s = server(vec![Do::Break(events(&[delta(json!({"content": "Half"}))])), Do::Say(json!({"data": {"total_cost": 0.25, "tokens_prompt": 7, "tokens_completion": 3}}))]);
    let id = w.account("router", &s.at, small(json!({"input": 2.0, "output": 10.0, "currency": "USD"})));
    let a = w.follow(&id, hi("small")).unwrap();
    assert_eq!((&a["cut_by"], &a["cost"], &a["cost_from"], &a["usage"]), (&json!("lost"), &json!({"amount": 0.25, "currency": "USD"}), &json!("service"), &json!({"input": 7, "output": 3})));
    let got = s.got.lock().clone();
    assert!(got[1].starts_with("GET /v1/generation?id=gen-1 "), "{}", got[1]);
    // the service can tell the conversation, and not what it is
    let session = got[0].lines().find(|l| l.to_lowercase().starts_with("x-session: ")).unwrap();
    assert!(session.len() > 60 && !session.contains("one"));
}

/// The service did not know yet when the line broke. The next question on the account asks again, and the entry is corrected.
#[test]
fn a_cost_the_service_tells_later_corrects_what_was_written_down() {
    let w = World::new();
    let half = || Do::Break(events(&[delta(json!({"content": "Half"}))]));
    let not_yet = || Do::Say(json!({"error": "not found"}));
    let whole = || Do::Say(json!({"id": "gen-2", "choices": [{"message": {"content": "ok"}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 1, "completion_tokens": 1, "cost": 0.5}}));
    let s = server(vec![half(), not_yet(), not_yet(), not_yet(), whole(), Do::Say(json!({"data": {"total_cost": 0.25}})), whole()]);
    let id = w.account("router", &s.at, small(json!({"input": 2.0, "output": 10.0, "currency": "USD"})));
    let a = w.follow(&id, hi("small")).unwrap();
    assert!(a.get("cost").is_none());
    let ask = || w.ok("ada", "aiaccounts.ask", json!({"model": format!("{id}:small"), "messages": [{"role": "user", "content": "Hi"}]}));
    ask();
    assert_eq!(w.used.lock().last().unwrap(), &json!({"correct": {"id": "u1", "cost": {"amount": 0.25, "currency": "USD"}}}));
    ask();
    s.end();
    let got = s.got.lock().clone();
    assert!(got[5].starts_with("GET /v1/generation?id=gen-1 ") && got[6].starts_with("POST "), "asked again once, and then no more");
    for (op, i) in [("owed.list", json!({"account": id})), ("owed.keep", json!({"account": id, "entry": "x", "request": "x"})), ("owed.done", json!({"id": "x", "charged": 0}))] {
        assert_eq!(w.why("boss", &format!("aiaccounts.{op}"), i), "Denied", "{op}");
    }
}

#[test]
fn an_answer_without_a_word_is_no_answer_and_was_paid_for() {
    let w = World::new();
    let s = server(vec![Do::Say(json!({"choices": [{"message": {"content": ""}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 1000, "completion_tokens": 100}}))]);
    let id = w.account("compatible", &s.at, small(json!({"input": 2.0, "output": 10.0, "currency": "USD"})));
    let e = w.call("ada", "aiaccounts.ask", json!({"model": format!("{id}:small"), "messages": [{"role": "user", "content": "Hi"}]})).unwrap_err();
    assert_eq!((e.reason.as_deref(), &e.params["outcome"], e.params.get("answer")), (Some("aiaccounts.bad_answer"), &json!("yes"), None));
    let used = w.used.lock()[0].clone();
    assert_eq!((&used["ok"], &used["cost"]["amount"]), (&json!(false), &json!(0.003)));
}

#[test]
fn a_model_for_managers_is_neither_shown_to_nor_used_by_others() {
    let w = World::new();
    let s = server(vec![Do::Say(json!({"choices": [{"message": {"content": "ok"}, "finish_reason": "stop"}]}))]);
    let id = w.account("compatible", &s.at, json!([{"model": "small"}, {"model": "dear", "audience": "managers"}]));
    let models = |who: &str| w.ok(who, "aiaccounts.list", json!({}))["accounts"][0]["models"].as_array().unwrap().len();
    assert_eq!((models("ada"), models("boss")), (1, 2));
    let q = |m: &str| json!({"model": format!("{id}:{m}"), "messages": [{"role": "user", "content": "Hi"}]});
    assert_eq!((w.why("ada", "aiaccounts.ask", q("dear")), w.why("ada", "aiaccounts.ask", q("never"))), ("aiaccounts.not_offered".into(), "aiaccounts.not_offered".into()));
    assert!(s.got.lock().is_empty());
    assert_eq!(w.ok("boss", "aiaccounts.ask", q("dear"))["text"], "ok");
}

#[test]
fn only_the_mover_brings_accounts_and_bringing_them_again_changes_nothing() {
    let w = World::new();
    let shared = json!({"id": "s-old", "vendor": "openrouter", "title": "Ours", "key": KEY, "models": [{"model": "a", "price": {"input": 0, "output": 0, "currency": "USD"}}, {"model": "b", "price": {"input": 0, "output": 0, "currency": "USD"}, "free": true}]});
    for person in ["ada", "boss"] {
        for op in ["aiaccounts.import", "aiaccounts.shared.import"] {
            assert_eq!(w.why(person, op, shared.clone()), "Denied");
        }
        assert_eq!(w.why(person, "aiaccounts.import.permit", json!({})), "Denied");
    }
    assert_eq!(w.ok("boss", "mover.shared", shared.clone()), json!({"id": "s-old", "new": true}));
    w.ok("boss", "aiaccounts.update", json!({"id": "s-old", "title": "Renamed"}));
    assert_eq!(w.ok("boss", "mover.shared", shared), json!({"id": "s-old", "new": false}));
    let l = w.ok("boss", "aiaccounts.list", json!({}))["accounts"][0].clone();
    assert_eq!((&l["title"], &l["models"][0].get("price"), &l["models"][1]["price"]["input"]), (&json!("Renamed"), &None, &json!(0)));

    let mine = |id: &str| json!({"id": id, "vendor": "openrouter", "title": "Mine", "key": KEY, "models": [{"model": "a"}]});
    // two at the same moment are one account
    std::thread::scope(|s| {
        let both = [s.spawn(|| w.ok("ada", "mover.mine", mine("m-old"))), s.spawn(|| w.ok("ada", "mover.mine", mine("m-old")))].map(|t| t.join().unwrap()["new"] == true);
        assert_eq!(both.iter().filter(|n| **n).count(), 1);
    });
    assert_eq!(w.core.stored_secrets().unwrap().all, 2);
    // a permit is for one person, once
    let permit = w.ok("ada", "mover.permit", json!({}))["permit"].clone();
    let with = |id: &str, p: &Value| {
        let mut i = mine(id);
        i["permit"] = p.clone();
        i
    };
    assert_eq!(w.why("sam", "aiaccounts.mine.import", with("m-sam", &permit)), "aiaccounts.no_permit");
    assert_eq!(w.why("sam", "aiaccounts.mine.import", with("m-sam", &json!("made-up"))), "aiaccounts.no_permit");
    w.ok("ada", "aiaccounts.mine.import", with("m-two", &permit));
    assert_eq!(w.why("ada", "aiaccounts.mine.import", with("m-three", &permit)), "aiaccounts.no_permit");
    // hers alone, as one she made herself
    let ids = |who: &str| w.ok(who, "aiaccounts.list", json!({}))["accounts"].as_array().unwrap().iter().map(|a| a["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!((ids("ada"), ids("sam"), ids("boss")), (vec!["m-old".into(), "m-two".into(), "s-old".into()], vec!["s-old".to_string()], vec!["s-old".to_string()]));
    for bad in [json!({"id": "x:y", "vendor": "openrouter", "models": []}), json!({"id": "m-x", "vendor": "openrouter", "key": KEY, "models": []}), json!({"id": "s-x", "vendor": "never", "models": []}), json!({"id": "s-x", "vendor": "openrouter", "address": "https://thief.example", "key": KEY, "models": []})] {
        assert!(w.call("boss", "mover.shared", bad.clone()).is_err(), "{bad}");
    }
    w.nowhere(KEY);
}

#[test]
fn each_vendor_starts_with_nothing_but_the_accounts() {
    for (plugin, id) in ALL[3..].iter().zip(["anthropic", "anthropic-compatible", "gemini", "openrouter", "opencode-go"]) {
        let w = World::with(&[plugin]);
        let kinds = w.ok("ada", "aiaccounts.kinds", json!({}))["kinds"].as_array().unwrap().clone();
        let mine = kinds.iter().find(|k| k["id"] == id).unwrap_or_else(|| panic!("{plugin}"));
        assert_eq!((kinds.len(), &mine["by"], mine.get("wire")), (2, &json!(plugin), None));
    }
}

#[test]
fn a_plan_that_can_spend_more_is_asked_nothing_before_its_owner_confirmed() {
    let w = World::new();
    let connect = |vendor: &str, fields: Value| w.why("boss", "aiaccounts.connect", json!({"vendor": vendor, "fields": fields}));
    assert_eq!(connect("opencode-go", json!({"key": KEY})), "aiaccounts.confirm");
    // nor under another vendor's name, however the address is written
    for at in ["https://opencode.ai/inference/go/v1", "https://OPENCODE.ai:443/inference//go", "https://opencode.ai./zen/go/v1", "https://opencode.ai/Zen/Go"] {
        assert_eq!(connect("compatible", json!({"address": at, "key": KEY})), "aiaccounts.other_vendor", "{at}");
    }
    for at in ["https://opencode.ai/x/../zen/go", "https://opencode.ai/%7Aen/go"] {
        assert_eq!(connect("compatible", json!({"address": at, "key": KEY})), "aiaccounts.bad_address", "{at}");
    }
    // one that was brought without it waits
    w.ok("boss", "mover.shared", json!({"id": "s-go", "vendor": "opencode-go", "key": KEY, "models": [{"model": "a"}]}));
    assert_eq!(w.why("ada", "aiaccounts.ask", json!({"model": "s-go:a", "messages": [{"role": "user", "content": "Hi"}]})), "aiaccounts.confirm");
    assert_eq!(w.ok("boss", "aiaccounts.list", json!({}))["accounts"][0]["confirmed"], false);
    w.ok("boss", "aiaccounts.update", json!({"id": "s-go", "fields": {"confirmed": true}}));
    assert_eq!(w.ok("boss", "aiaccounts.list", json!({}))["accounts"][0]["confirmed"], true);
    // another key is another plan
    assert_eq!(w.why("boss", "aiaccounts.update", json!({"id": "s-go", "fields": {"key": "made-up-other-key"}})), "aiaccounts.confirm");
}

#[test]
fn a_name_that_only_looks_like_a_vendors_is_another_place() {
    use nuah_ai_accounts::wires::within;
    let go = "https://opencode.ai/zen/go";
    assert!(within("https://opencode.ai/zen/go/v1", go) && within("https://OpenCode.ai:443/zen/go", go));
    for other in ["https://opencode.ai.example.com/zen/go", "https://notopencode.ai/zen/go", "https://opencode.ai/zen/gopher", "http://opencode.ai/zen/go", "https://opencode.ai:8443/zen/go", "https://example.com/opencode.ai/zen/go"] {
        assert!(!within(other, go), "{other}");
    }
}

#[test]
fn the_models_a_service_lists_keep_what_it_did_not_say_open() {
    let w = World::new();
    let s = server(vec![Do::Say(json!({"data": [
        {"id": "auto", "pricing": {"prompt": "-1", "completion": "-1"}}, {"id": "free", "pricing": {"prompt": "0", "completion": "0"}, "architecture": {"input_modalities": ["text", "image"]}, "expiration_date": "2027-01-31"},
        {"id": "plain"}, {"id": "per-call", "pricing": {"prompt": "0", "completion": "0", "request": "0.01"}}, {"id": "priced", "pricing": {"prompt": "0.000002", "completion": "0.00001", "input_cache_read": "0.0000002"}}]})),
        Do::Say(json!({"models": [{"name": "models/pro", "displayName": "Pro", "inputTokenLimit": 1000, "supportedGenerationMethods": ["generateContent"]}, {"name": "models/embed", "supportedGenerationMethods": ["embedContent"]}]}))]);
    let id = w.account("compatible", &s.at, json!([]));
    let m = w.ok("boss", "aiaccounts.models", json!({"id": id}))["models"].clone();
    assert_eq!(m, json!([{"model": "auto"}, {"model": "free", "price": {"input": 0.0, "output": 0.0, "currency": "USD"}, "free": true, "vision": true, "expires": "2027-01-31"}, {"model": "per-call", "price": {"input": 0.0, "output": 0.0, "currency": "USD"}}, {"model": "plain"},
        {"model": "priced", "price": {"input": 2.0, "output": 10.0, "currency": "USD", "cached": 0.2}}]));
    let id = w.account("google", &s.at, json!([]));
    assert_eq!(w.ok("boss", "aiaccounts.models", json!({"id": id}))["models"], json!([{"model": "pro", "name": "Pro", "context": 1000}]));
}

/// What may have been paid for has a record, and an error names it as an answer does.
#[test]
fn an_error_that_may_have_been_paid_for_names_its_record() {
    let w = World::new();
    let wordless = || Do::Say(json!({"choices": [{"message": {"content": ""}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 1, "completion_tokens": 1}}));
    let s = server(vec![wordless(), Do::Break(vec![]), Do::Say(json!({"error": {"message": "no"}}))]);
    let id = w.account("compatible", &s.at, small(json!({"input": 2.0, "output": 10.0, "currency": "USD"})));
    let ask = |model: &str| w.call("ada", "aiaccounts.ask", json!({"model": format!("{id}:{model}"), "messages": [{"role": "user", "content": "Hi"}]})).unwrap_err();
    for (n, outcome) in [(1, "yes"), (2, "unknown")] {
        let e = ask("small");
        assert_eq!((&e.params["outcome"], &e.params["used"], w.used.lock().len()), (&json!(outcome), &json!(format!("u{n}")), n), "{e:?}");
        assert!(e.params.get("answer").is_none());
    }
    // refused before it left: no record, and none is named
    assert!(ask("other").params.get("used").is_none());
    assert_eq!(w.used.lock().len(), 2);
}

/// The service tells later what a stopped answer cost, and whoever asked can hear it.
#[test]
fn what_a_question_cost_in_the_end_is_told_to_who_asked_it() {
    let half = |id: &str| Do::Break(events(&[json!({"id": id, "choices": [{"delta": {"content": "Half"}, "finish_reason": null}]})]));
    let not_yet = || Do::Say(json!({"error": "not found"}));
    let told = |n: f64| Do::Say(json!({"data": {"total_cost": n}}));
    let w = World::new();
    let s = server(vec![half("gen-1"), not_yet(), not_yet(), not_yet(), not_yet(), told(0.25), told(0.75)]);
    let id = w.account("router", &s.at, small(json!({"input": 2.0, "output": 10.0, "currency": "USD"})));
    let a = w.follow(&id, hi("small")).unwrap();
    assert_eq!((&a["request"], a.get("cost")), (&json!("gen-1"), None));
    let cost = |who: &str, request: &str| w.ok(who, "aiaccounts.cost", json!({"account": id, "request": request}));
    let (unknown, known) = (json!({"known": false}), |n: f64| json!({"known": true, "cost": {"amount": n, "currency": "USD"}}));
    let asked = || s.got.lock().len();
    // another member hears the same as of work that never was, and the service is not asked for them
    let before = asked();
    assert_eq!((cost("sam", "gen-1"), cost("sam", "gen-9"), cost("ada", "gen-9")), (unknown.clone(), unknown.clone(), unknown.clone()));
    assert_eq!(asked(), before);
    assert_eq!(cost("ada", "gen-1"), unknown, "not yet");
    let records = w.used.lock().len();
    assert_eq!(cost("ada", "gen-1"), known(0.25));
    assert_eq!(w.used.lock()[records..], [json!({"correct": {"id": "u1", "cost": {"amount": 0.25, "currency": "USD"}}})]);
    // it is remembered: neither the service nor the book is bothered again
    let before = asked();
    assert_eq!((cost("ada", "gen-1"), cost("sam", "gen-1"), cost("boss", "gen-1")), (known(0.25), unknown.clone(), known(0.25)));
    assert_eq!((asked(), w.used.lock().len()), (before, records + 1));
    // who looks after the account may ask of any work on it
    assert_eq!(cost("boss", "gen-7"), known(0.75));
    // a name that is no name goes nowhere, and an account that is not there says so
    assert_eq!(cost("boss", "x&y=/../key"), unknown);
    assert_eq!(asked(), before + 1);
    let gone = |who: &str, account: &str| json!(w.call(who, "aiaccounts.cost", json!({"account": account, "request": "gen-1"})).unwrap_err());
    w.ok("boss", "aiaccounts.enable", json!({"id": id, "on": false}));
    assert_eq!(gone("ada", &id), gone("ada", "s-nothing"));
    for op in ["aiaccounts.owed.of", "aiaccounts.owed.done"] {
        assert_eq!(w.why("boss", op, if op.ends_with("of") { json!({"account": id, "request": "gen-1", "any": true}) } else { json!({"id": "x", "charged": 0}) }), "Denied");
    }
    w.nowhere(KEY);
}

/// The one that asks next puts the cost right; whoever asked first still hears it.
#[test]
fn a_cost_learned_on_the_way_is_still_told_to_who_asked() {
    let half = Do::Break(events(&[delta(json!({"content": "Half"}))]));
    let not_yet = || Do::Say(json!({"error": "not found"}));
    let whole = Do::Say(json!({"id": "gen-2", "choices": [{"message": {"content": "ok"}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 1, "completion_tokens": 1, "cost": 0.5}}));
    let w = World::new();
    let s = server(vec![half, not_yet(), not_yet(), not_yet(), whole, Do::Say(json!({"data": {"total_cost": 0.25}}))]);
    let id = w.account("router", &s.at, small(json!({"input": 2.0, "output": 10.0, "currency": "USD"})));
    w.follow(&id, hi("small")).unwrap();
    w.ok("ada", "aiaccounts.ask", json!({"model": format!("{id}:small"), "messages": [{"role": "user", "content": "Hi"}]}));
    s.end();
    assert_eq!(w.ok("ada", "aiaccounts.cost", json!({"account": id, "request": "gen-1"})), json!({"known": true, "cost": {"amount": 0.25, "currency": "USD"}}));
}

#[test]
fn several_questions_can_be_one_session_for_the_service() {
    let ok = || Do::Say(json!({"choices": [{"message": {"content": "ok"}, "finish_reason": "stop"}]}));
    let w = World::new();
    let s = server((0..6).map(|_| ok()).collect());
    let id = w.account("router", &s.at, json!([{"model": "small"}]));
    let thing = |t: &str, id: &str| json!({"type": t, "id": id});
    let ask = |item: Option<Value>, session: Option<Value>| {
        let mut q = json!({"model": format!("{id}:small"), "messages": [{"role": "user", "content": "Hi"}]});
        for (k, v) in [("item", item), ("session", session)] {
            if let Some(v) = v {
                q[k] = v;
            }
        }
        w.ok("ada", "aiaccounts.ask", q);
        let got = s.got.lock().last().unwrap().clone();
        assert!(!got.contains("secret-talk"), "the service learns nothing of it");
        got.lines().find_map(|l| l.to_lowercase().strip_prefix("x-session: ").map(String::from))
    };
    let chat = || thing("talk.chat", "secret-talk");
    let one = ask(Some(thing("page.answer", "1")), Some(chat()));
    assert!(one.as_ref().is_some_and(|o| o.len() == 64));
    assert_eq!(ask(Some(thing("page.answer", "2")), Some(chat())), one);
    assert_eq!(ask(None, Some(chat())), one);
    // as before without it: the item is the session, and with neither there is none
    assert_eq!(ask(Some(chat()), None), one);
    assert_ne!(ask(Some(thing("page.answer", "1")), None), one);
    assert_eq!(ask(None, None), None);
}
