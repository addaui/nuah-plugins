// SPDX-License-Identifier: Apache-2.0
//! One bot of one's own: what the person writes to it reaches their products once, what others write reaches nobody, and it sends only for
//! the person who connected it. Against a pretend Telegram on this machine, never the real one.
use nuah_actions::Actions;
use nuah_adapters::*;
use nuah_channels::Channels;
use nuah_kernel::*;
use nuah_telegram::Telegram;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const DAY: i64 = 86_400_000;
const START: i64 = 1_800_000_000_000;
const TOKEN: &str = "1001:pretend-token-of-ada";
const ID: &str = "@nuah/channel-telegram";

// ---- a pretend Telegram -------------------------------------------------------------------------------------------------

#[derive(Default)]
struct World {
    /// By token: what waits to be fetched. As the real one does, asking from an offset forgets everything before it.
    waiting: HashMap<String, Vec<Value>>,
    sent: Vec<(String, Value)>,
    /// Everything else that was asked, with its method.
    did: Vec<(String, Value)>,
    /// The bot has topics in its private chats.
    topics: bool,
    /// Formatting cannot be read.
    plain_only: bool,
    /// Come again later, once.
    busy: bool,
    /// The offset of each look, by token.
    looks: Vec<(String, Option<i64>)>,
    revoked: bool,
    webhook: bool,
    /// Close the line without an answer.
    silent: bool,
    /// Refuse, and say the token in the reason.
    rude: bool,
    /// Hand over what was handed over already, whatever offset is asked for.
    forgetful: bool,
    /// What was sent as a form: its method and the whole of it.
    forms: Vec<(String, String)>,
    /// Refuse a form for this method.
    no: String,
    /// The bytes of the file that is asked for, and the path Telegram names for it.
    file: (String, Vec<u8>),
    /// Every request that arrived.
    hits: usize,
    /// Send every request on to the same path there, with this status.
    moved: Option<(u16, String)>,
}

#[derive(Clone)]
struct Pretend {
    world: Arc<Mutex<World>>,
    url: String,
}

impl Pretend {
    fn start() -> Pretend {
        let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", door.local_addr().unwrap());
        let world = Arc::new(Mutex::new(World::default()));
        let w = world.clone();
        std::thread::spawn(move || {
            for s in door.incoming().flatten() {
                let w = w.clone();
                std::thread::spawn(move || answer(s, &w));
            }
        });
        Pretend { world, url }
    }
    fn says(&self, token: &str, update: Value) {
        self.world.lock().waiting.entry(token.into()).or_default().push(update);
    }
    fn sent(&self) -> Vec<String> {
        self.world.lock().sent.iter().map(|(_, b)| b["text"].as_str().unwrap_or("").to_string()).collect()
    }
}

fn answer(mut s: std::net::TcpStream, w: &Mutex<World>) {
    let (mut got, mut buf) = (vec![], [0u8; 4096]);
    let (head, body) = loop {
        let n = s.read(&mut buf).unwrap_or(0);
        if n == 0 {
            return;
        }
        got.extend_from_slice(&buf[..n]);
        let Some(end) = got.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
        let head = String::from_utf8_lossy(&got[..end]).to_string();
        let long: usize = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse().ok())).unwrap_or(0);
        if got.len() >= end + 4 + long {
            break (head, got[end + 4..].to_vec());
        }
    };
    let path = head.split_whitespace().nth(1).unwrap_or("").to_string();
    if let Some(asked) = path.strip_prefix("/file/bot") {
        let bytes = w.lock().file.clone();
        assert_eq!(asked, format!("{TOKEN}/{}", bytes.0));
        let _ = write!(s, "HTTP/1.1 200 X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", bytes.1.len());
        let _ = s.write_all(&bytes.1);
        return;
    }
    let (token, rest) = path.trim_start_matches("/bot").split_once('/').unwrap_or(("", ""));
    let (method, query) = rest.split_once('?').unwrap_or((rest, ""));
    let mut w = w.lock();
    w.hits += 1;
    if let Some((status, to)) = &w.moved {
        let _ = write!(s, "HTTP/1.1 {status} X\r\nlocation: {to}{path}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
        return;
    }
    let (status, v) = if w.silent {
        return;
    } else if w.revoked {
        (401, json!({"ok": false, "error_code": 401, "description": "Unauthorized"}))
    } else if w.rude {
        (400, json!({"ok": false, "error_code": 400, "description": format!("Bad Request: /bot{token}/{method}")}))
    } else {
        match method {
            "getMe" => (200, json!({"ok": true, "result": {"id": token.split(':').next().unwrap().parse::<i64>().unwrap(), "is_bot": true, "username": format!("bot{}", token.split(':').next().unwrap())}})),
            "sendMessage" => {
                w.sent.push((token.into(), serde_json::from_slice(&body).unwrap()));
                let n = w.sent.len();
                (200, json!({"ok": true, "result": {"message_id": 9000 + n}}))
            }
            "sendRichMessage" | "editMessageText" | "sendRichMessageDraft" | "sendMessageDraft" | "createForumTopic" | "editForumTopic" | "setMySettings" | "setMyCommands" | "answerCallbackQuery" => {
                let b: Value = serde_json::from_slice(&body).unwrap();
                let refused = method == "createForumTopic" && !w.topics || w.plain_only && b["rich_message"].is_object();
                w.topics |= method == "setMySettings" && b["has_topics_enabled"] == true;
                w.did.push((method.into(), b));
                if std::mem::take(&mut w.busy) {
                    (429, json!({"ok": false, "error_code": 429, "description": "Too Many Requests", "parameters": {"retry_after": 1}}))
                } else if refused {
                    (400, json!({"ok": false, "error_code": 400, "description": "Bad Request"}))
                } else {
                    (200, json!({"ok": true, "result": if method == "createForumTopic" { json!({"message_thread_id": 77, "name": "x"}) } else if method.contains("Draft") || method.starts_with("set") { json!(true) } else { json!({"message_id": 500}) }}))
                }
            }
            "getFile" => {
                w.did.push((method.into(), serde_json::from_slice(&body).unwrap()));
                (200, json!({"ok": true, "result": {"file_id": "F", "file_path": w.file.0}}))
            }
            "sendPhoto" | "sendDocument" | "sendVoice" => {
                w.forms.push((method.into(), String::from_utf8_lossy(&body).to_string()));
                if w.no == method { (400, json!({"ok": false, "error_code": 400, "description": "Bad Request: PHOTO_INVALID_DIMENSIONS"})) } else { (200, json!({"ok": true, "result": {"message_id": 600}})) }
            }
            "getUpdates" if w.webhook => (409, json!({"ok": false, "error_code": 409, "description": "Conflict"})),
            "getUpdates" => {
                let from = query.split('&').find_map(|p| p.strip_prefix("offset=")).map(|o| o.parse::<i64>().unwrap());
                w.looks.push((token.into(), from));
                let all = w.waiting.entry(token.into()).or_default().clone();
                let left: Vec<Value> = if w.forgetful { all } else { all.into_iter().filter(|u| from.is_none_or(|f| u["update_id"].as_i64().unwrap() >= f)).collect() };
                w.waiting.insert(token.into(), left.clone());
                (200, json!({"ok": true, "result": left}))
            }
            _ => (404, json!({"ok": false, "description": "Not Found"})),
        }
    };
    let b = v.to_string();
    let _ = write!(s, "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{b}", b.len());
}

fn said_at(update: i64, chat: i64, kind: &str, text: &str, at: i64) -> Value {
    json!({"update_id": update, "message": {"message_id": update, "date": at / 1000, "chat": {"id": chat, "type": kind, "title": "Family"}, "from": {"id": chat, "first_name": "Someone"}, "text": text}})
}
fn said(update: i64, chat: i64, text: &str) -> Value {
    said_at(update, chat, "private", text, START + 5_000)
}

// ---- the instance -------------------------------------------------------------------------------------------------------

/// Sign-in that knows everybody by name, but for those who are gone.
#[derive(Clone, Default)]
struct Everybody(Arc<Mutex<Vec<String>>>);
impl Auth for Everybody {
    fn name(&self) -> &str {
        "everybody"
    }
    fn authenticate(&self, _: &dyn DbRead, credential: &str, _: Millis) -> Result<Option<Identity>> {
        Ok(Some(who(credential)))
    }
    fn person(&self, _: &dyn DbRead, subject: &str) -> Result<Option<Identity>> {
        Ok((!self.0.lock().iter().any(|g| g == subject)).then(|| who(subject)))
    }
}
impl Plugin for Everybody {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/everybody", "version": "1.0.0", "fills": "auth"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Auth(Arc::new(self.clone()))))
    }
}

/// Every line of the log, down to the smallest.
#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<String>>>);
impl telemetry::LogAdapter for Lines {
    fn name(&self) -> &str {
        "lines"
    }
    fn min_level(&self) -> telemetry::Level {
        telemetry::Level::Trace
    }
    fn record(&self, r: &telemetry::Record) {
        self.0.lock().push(serde_json::to_string(r).unwrap());
    }
}
impl Plugin for Lines {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/lines", "version": "1.0.0", "fills": "log"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Log(Arc::new(self.clone()))))
    }
}

/// A product that talks: it writes down all it is told, topics and buttons too.
#[derive(Clone, Default)]
struct Talker(Arc<Mutex<Vec<Value>>>);
impl Plugin for Talker {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/talker", "version": "1.0.0", "namespaces": ["talker"], "permissions": {"talker.use": {"default": ["member"]}}, "requires": {"capabilities": ["delegate"]},
            "provides": [{"extension_point": "channels.inbound", "operations": ["talker.heard"]}, {"extension_point": "channels.later", "operations": ["talker.work"]}],
            "operations": {"talker.heard": {"kind": "command", "permission": "talker.use", "input": {"type": "object"}},
                "talker.work": {"kind": "command", "permission": "talker.use", "description": "Do the work", "input": {"type": "object"}}, "talker.unlisted": {"kind": "command", "permission": "talker.use", "input": {"type": "object"}}}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let heard = self.0.clone();
        b.provide("channels.later", |_, _| Ok(json!({})));
        // `talker.unlisted` was never granted, so nobody's yes holds it
        b.provide("channels.inbound", |_, _| Ok(json!({"op": "talker.heard", "more": true, "later": ["talker.work", "talker.unlisted"]})));
        b.op("talker.heard", move |tx, i| {
            // work that goes on is started under a part of the yes the reader has
            if i["text"] == "work" {
                tx.delegate(NewDelegation { purpose: "Work".into(), operations: vec!["talker.work".into()], until: tx.now() + 1000 })?;
            }
            heard.lock().push(i);
            Ok(json!({"handled": true, "reply": "Heard."}))
        });
        b.op("talker.work", |_, _| Ok(json!({})));
        b.op("talker.unlisted", |_, _| Ok(json!({})));
    }
}

/// A made-up product: "buy milk" becomes a line on the list of whoever wrote it.
struct Shopping;
impl Plugin for Shopping {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/shopping", "version": "1.0.0", "namespaces": ["shopping"],
            "permissions": {"shopping.use": {"default": ["member"]}},
            "provides": [{"extension_point": "channels.inbound", "operations": ["shopping.heard"]}],
            "data": {"schema": {"version": 1, "collections": {"shopping.list": {"type": "object", "x-refs": "complete", "per_subject": true, "properties": {"what": {"type": "string"}, "at": {"type": "integer"}}}}}},
            "operations": {
                "shopping.heard": {"kind": "command", "permission": "shopping.use", "input": {"type": "object"}},
                "shopping.mine": {"kind": "query", "permission": "shopping.use"}}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("channels.inbound", |_, _| Ok(json!({"op": "shopping.heard"})));
        b.op("shopping.heard", |tx, i| {
            let Some(what) = i["text"].as_str().and_then(|t| t.strip_prefix("buy ")) else { return Ok(json!({"handled": false})) };
            tx.create("shopping.list", json!({"what": what, "at": tx.now()}))?;
            Ok(json!({"handled": true, "reply": format!("Added {what}.")}))
        });
        b.op("shopping.mine", |tx, _| Ok(json!({"list": tx.query("shopping.list", &Query::new().asc("what"))?.items.iter().map(|d| d.body["what"].clone()).collect::<Vec<_>>()})));
    }
}

/// Hears that something came, and writes down all it was told.
#[derive(Clone, Default)]
struct Ear(Arc<Mutex<Vec<Value>>>);
impl Plugin for Ear {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/ear", "version": "1.0.0", "namespaces": ["ear"],
            "listeners": [{"id": "ear.hear", "on": ["telegram.received"], "handler": "ear.hear"}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let heard = self.0.clone();
        b.listener("ear.hear", move |_, d| {
            heard.lock().push(json!({"audience": d.event.audience, "data": d.event.data}));
            Ok(())
        });
    }
}

/// A stand-in for the page of all connections: the same point, and it runs the kind's own Operations as the person.
struct Connections;
impl Plugin for Connections {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@nuah/connections", "version": "0.1.0", "namespaces": ["connections"],
            "requires": {"capabilities": ["call:connections.kind"], "extension_points": ["connections.kind@^1"]},
            "defines": {"extension_points": {"connections.kind": {"policy": "many", "version": "1.0.0", "input": {"type": "object"},
                "data": {"type": "object", "required": ["id", "title", "description", "abilities", "fields", "connect_op"], "additionalProperties": false, "properties": {
                    "id": {"type": "string"}, "title": {"type": "object"}, "description": {"type": "object"}, "icon": {"type": "string"}, "abilities": {"type": "array", "items": {"type": "string"}},
                    "fields": {"type": "array", "items": {"type": "object", "required": ["key", "title", "kind"], "additionalProperties": false, "properties": {"key": {"type": "string"}, "title": {"type": "object"}, "kind": {"type": "string", "enum": ["secret", "text"]}, "required": {"type": "boolean"}, "hint": {"type": "object"}}}},
                    "connect_op": {"type": "string"}, "check_op": {"type": "string"}, "disconnect_op": {"type": "string"}, "state_op": {"type": "string"}, "order": {"type": "integer"}, "docs": {"type": "object"}}}}}},
            "operations": {"connections.do": {"kind": "outbound", "input": {"type": "object"}}, "connections.kinds": {"kind": "query"}}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.op("connections.kinds", |tx, _| Ok(json!({"kinds": tx.provided("connections.kind")?})));
        b.outbound("connections.do", |cx, i| {
            let kinds = cx.call("connections.kinds", json!({}))?;
            cx.call(kinds["kinds"][0]["data"][i["what"].as_str().unwrap()].as_str().unwrap(), i["input"].clone())
        });
    }
}

/// The network, writing down where each request was meant to go. What is not on this machine is answered by the pretend service.
#[derive(Clone)]
struct Relay {
    to: String,
    meant: Arc<Mutex<Vec<String>>>,
}
struct Wire(Relay, Arc<dyn Net>);
impl Net for Wire {
    fn name(&self) -> &str {
        "relay"
    }
    fn fetch(&self, req: &NetRequest) -> Result<NetResponse> {
        self.0.meant.lock().push(req.url.clone());
        let path = req.url.splitn(4, '/').nth(3).unwrap_or("");
        let here = req.url.starts_with("http://127.0.0.1");
        let url = if here { req.url.clone() } else { format!("{}/{path}", self.0.to) };
        let mut r = self.1.fetch(&NetRequest { url, ..req.clone() })?;
        r.url = req.url.clone();
        Ok(r)
    }
}
impl Plugin for Relay {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/relay", "version": "1.0.0", "fills": "net"})).unwrap()
    }
    fn fill(&self, v: &Value) -> Result<Option<PortImpl>> {
        let Some(PortImpl::Net(under)) = NetPublic { allow_private: true }.fill(v)? else { panic!("a network") };
        Ok(Some(PortImpl::Net(Arc::new(Wire(self.clone(), under)))))
    }
}

struct Setup {
    /// The setting `api`, when it is not the pretend service's address; `Null` leaves the setting unset.
    api: Option<Value>,
    relay: Option<Relay>,
    pretend: Pretend,
    clock: Arc<FixedClock>,
    gone: Everybody,
    lines: Lines,
    ear: Ear,
    talker: Talker,
    dir: std::path::PathBuf,
}

impl Setup {
    fn new() -> Setup {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("nuah-telegram-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        std::fs::create_dir_all(&dir).unwrap();
        Setup { api: None, relay: None, pretend: Pretend::start(), clock: FixedClock::at(START), gone: Default::default(), lines: Default::default(), ear: Default::default(), talker: Default::default(), dir }
    }
    /// An instance on this setup's own database file, with these plugins beside the bot.
    fn with(&self, beside: &[&str]) -> Core {
        self.with_bot(Arc::new(Telegram), beside)
    }
    fn with_bot(&self, bot: Arc<dyn Plugin>, beside: &[&str]) -> Core {
        let mut cat: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterSqlite), Arc::new(self.gone.clone()), Arc::new(SecretsFile), Arc::new(PolicyRoles), Arc::new(TestClock(self.clock.clone())), Arc::new(StdIds), Arc::new(self.lines.clone()), bot];
        cat.push(match &self.relay {
            Some(r) => Arc::new(r.clone()),
            None => Arc::new(NetPublic { allow_private: true }),
        });
        for b in beside.iter().filter(|b| **b != "deaf") {
            cat.push(match *b {
                "channels" => Arc::new(Channels),
                "shopping" => Arc::new(Shopping),
                "ear" => Arc::new(self.ear.clone()),
                "talker" => Arc::new(self.talker.clone()),
                "connections" => Arc::new(Connections),
                "list" => Arc::new(nuah_connections::Connections),
                "actions" => Arc::new(Actions),
                "schedule" => Arc::new(nuah_schedule::Schedule),
                other => panic!("{other}"),
            });
        }
        let manifests: Vec<Manifest> = cat.iter().map(|p| p.manifest()).collect();
        let mut p = Profile { name: "test".into(), enabled: manifests.iter().map(|m| m.id.clone()).collect(), ..Default::default() };
        for m in &manifests {
            p.grants.insert(m.id.clone(), nuah_kernel::asks(m, manifests.iter()).into_iter().map(|a| a.grant).collect());
        }
        if beside.contains(&"deaf") {
            p.grants.get_mut(ID).unwrap().retain(|g| !g.contains("connections.check"));
        }
        p.settings.insert("@nuah/db-sqlite".into(), json!({"path": self.dir.join("test.db")}));
        p.settings.insert("@nuah/secrets-file".into(), json!({"key_file": self.dir.join("key")}));
        let mut set = json!({"poll_seconds": 1});
        let api = self.api.clone().unwrap_or_else(|| json!(self.pretend.url));
        if !api.is_null() {
            set["api"] = api;
        }
        p.settings.insert(ID.into(), set);
        Core::start(&Distribution { name: "test".into(), catalog: Catalog(cat), profile: p }).unwrap_or_else(|p| panic!("start failed: {p:#?}"))
    }
}
impl Drop for Setup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn who(n: &str) -> Identity {
    Identity::new(n, n, &["member"])
}
fn call(c: &Core, n: &str, op: &str, input: Value) -> Result<Value> {
    c.call_as(&who(n), op, input, None).map(|r| r.output)
}
fn ok(c: &Core, n: &str, op: &str, input: Value) -> Value {
    call(c, n, op, input).unwrap_or_else(|e| panic!("{op}: {e:?}"))
}
fn reason(r: Result<Value>) -> String {
    let e = r.unwrap_err();
    e.reason.unwrap_or(e.key)
}
fn view(c: &Core, n: &str) -> Value {
    ok(c, n, "telegram.list", json!({}))["connections"][0].clone()
}
/// Connected, with the person's own chat linked by the word only they were given.
fn linked(s: &Setup, c: &Core, n: &str, token: &str, chat: i64) -> String {
    let id = ok(c, n, "telegram.add", json!({"label": "me", "fields": {"token": token}}))["id"].as_str().unwrap().to_string();
    let code = ok(c, n, "telegram.link", json!({"id": id}))["code"].as_str().unwrap().to_string();
    s.pretend.world.lock().waiting.remove(token);
    s.pretend.says(token, said(1, chat, &format!("/start {code}")));
    ok(c, n, "telegram.poll", json!({"id": id}));
    assert_eq!(view(c, n)["state"], "active", "{}", view(c, n));
    id
}
fn list(c: &Core, n: &str) -> Value {
    ok(c, n, "shopping.mine", json!({}))["list"].clone()
}
fn until(what: &str, f: impl Fn() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(15), "never: {what}");
        std::thread::sleep(Duration::from_millis(25));
    }
}

// ---- the two sentences --------------------------------------------------------------------------------------------------

/// Ada writes "buy milk" to her own bot, and it is on her list.
#[test]
fn what_the_person_writes_to_their_bot_reaches_their_product_and_the_answer_comes_back() {
    let s = Setup::new();
    let c = s.with(&["channels", "shopping"]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    s.pretend.says(TOKEN, said(2, 42, "buy milk"));
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    assert_eq!((list(&c, "ada"), list(&c, "sam")), (json!(["milk"]), json!([])));
    assert_eq!(s.pretend.sent(), ["Added milk."]);
}

/// A stranger who finds the bot reaches nobody, and Sam cannot send with Ada's bot, even if he knows its id.
#[test]
fn a_stranger_reaches_nobody_and_nobody_else_sends_with_the_bot() {
    let s = Setup::new();
    let c = s.with(&["channels", "shopping", "ear"]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    for (n, u) in [said(2, 99, "buy poison"), said(3, 99, "/start guess"), said_at(4, -7, "group", "buy poison", START + 5_000)].into_iter().enumerate() {
        s.pretend.says(TOKEN, u);
        assert_eq!(ok(&c, "ada", "telegram.poll", json!({"id": id}))["received"], 0, "{n}");
    }
    c.drain_listeners().unwrap();
    assert!(s.pretend.sent().is_empty() && s.ear.0.lock().is_empty());
    assert_eq!((list(&c, "ada"), &ok(&c, "ada", "telegram.messages", json!({}))["messages"]), (json!([]), &json!([])), "their words are not even kept");
    for (op, input) in [("telegram.send", json!({"id": id, "text": "hi"})), ("telegram.poll", json!({"id": id})), ("telegram.link", json!({"id": id})), ("telegram.check", json!({"id": id})), ("telegram.remove", json!({"id": id})), ("telegram.update", json!({"id": id, "enabled": false}))] {
        assert_eq!(call(&c, "sam", op, input).unwrap_err().category, Category::NotFound, "{op}");
    }
    assert_eq!(ok(&c, "sam", "telegram.list", json!({}))["connections"], json!([]));
    assert!(s.pretend.sent().is_empty());
}

// ---- alone, and with each partner absent --------------------------------------------------------------------------------

#[test]
fn it_connects_writes_and_reads_with_no_other_plugin_there() {
    let s = Setup::new();
    let c = s.with(&[]);
    assert_eq!(reason(call(&c, "ada", "telegram.send", json!({"text": "hi"}))), "telegram.not_connected");
    let r = ok(&c, "ada", "telegram.add", json!({"fields": {"token": TOKEN}}));
    assert_eq!((&r["account"], &r["status"]), (&json!("@bot1001"), &json!("needs_chat")));
    assert_eq!(reason(call(&c, "ada", "telegram.send", json!({"text": "hi"}))), "telegram.needs_chat");
    // the address in the answer is all the person needs
    let code = r["message"].as_str().unwrap().split("start=").nth(1).unwrap().split(' ').next().unwrap();
    s.pretend.says(TOKEN, said(1, 42, &format!("/start {code}")));
    s.pretend.says(TOKEN, said(2, 42, "hello"));
    assert_eq!(ok(&c, "ada", "telegram.poll", json!({"id": r["id"]})), json!({"received": 1, "handed": 0}));
    let m = ok(&c, "ada", "telegram.messages", json!({}))["messages"][0].clone();
    assert_eq!((&m["text"], &m["state"], &m["from"]), (&json!("hello"), &json!("kept"), &json!("Someone")));
    ok(&c, "ada", "telegram.send", json!({"title": "News", "text": "It works", "link": "https://example.org"}));
    assert_eq!(s.pretend.sent(), ["News\nIt works\nhttps://example.org"]);
    ok(&c, "ada", "telegram.remove", json!({"id": r["id"]}));
    assert_eq!((&ok(&c, "ada", "telegram.list", json!({}))["connections"], &ok(&c, "ada", "telegram.messages", json!({}))["messages"]), (&json!([]), &json!([])));
}

#[test]
fn every_partner_may_be_absent() {
    for n in 0..8 {
        let beside: Vec<&str> = ["channels", "actions", "connections"].into_iter().enumerate().filter(|(b, _)| n & (1 << b) != 0).map(|(_, p)| p).collect();
        let s = Setup::new();
        let c = s.with(&beside);
        if beside.contains(&"connections") {
            let r = ok(&c, "ada", "connections.do", json!({"what": "connect_op", "input": {"id": "conn-1", "fields": {"token": TOKEN}}}));
            assert_eq!((&r["account"], &r["status"]), (&json!("@bot1001"), &json!("needs_chat")), "{beside:?}");
            ok(&c, "ada", "connections.do", json!({"what": "check_op", "input": {"id": "conn-1"}}));
            ok(&c, "ada", "connections.do", json!({"what": "disconnect_op", "input": {"id": "conn-1"}}));
        }
        let id = linked(&s, &c, "ada", TOKEN, 42);
        s.pretend.says(TOKEN, said(2, 42, "hello"));
        let r = ok(&c, "ada", "telegram.poll", json!({"id": id}));
        assert_eq!(r, json!({"received": 1, "handed": u8::from(beside.contains(&"channels"))}), "{beside:?}");
        if beside.contains(&"actions") {
            assert_eq!(ok(&c, "ada", "actions.run", json!({"action": "telegram.send", "input": {"text": "done"}}))["status"], "done");
        } else {
            ok(&c, "ada", "telegram.send", json!({"text": "done"}));
        }
        if beside.contains(&"channels") {
            ok(&c, "ada", "channels.notify", json!({"topic": "any", "title": "Approval needed", "text": "A tool waits.", "reply_hint": "Reply yes or no."}));
            assert_eq!(s.pretend.sent(), ["done", "Approval needed\nA tool waits.\nReply yes or no."], "an answer can come back, so the hint goes along");
        }
        assert_eq!(s.pretend.sent()[0], "done", "{beside:?}");
    }
}

#[test]
fn a_schedule_writes_with_the_bot_while_the_person_is_away() {
    let s = Setup::new();
    let c = s.with(&["actions", "schedule"]);
    linked(&s, &c, "ada", TOKEN, 42);
    ok(&c, "ada", "schedule.save", json!({"name": "Water", "action": "telegram.send", "input": {"text": "Drink water"}, "when": {"kind": "minutes", "minutes": 5}, "zone": "UTC"}));
    let _services = c.start_services().unwrap();
    s.clock.advance(6 * 60_000);
    until("sent", || s.pretend.sent() == ["Drink water"]);
}

// ---- secrets ------------------------------------------------------------------------------------------------------------

#[test]
fn the_token_is_in_no_answer_error_log_line_event_or_file() {
    let s = Setup::new();
    let c = s.with(&["channels", "shopping", "ear", "actions", "connections"]);
    c.set_log_level(None, telemetry::Level::Trace);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    s.pretend.says(TOKEN, said(2, 42, "buy milk"));
    let mut told = vec![];
    let mut everything = |c: &Core| {
        for (op, i) in [("telegram.poll", json!({"id": id})), ("telegram.send", json!({"text": "x"})), ("telegram.check", json!({"id": id})), ("telegram.list", json!({})), ("telegram.messages", json!({})), ("telegram.look", json!({"id": id})),
            ("telegram.target", json!({"id": id})), ("telegram.link", json!({"id": id})), ("channels.kinds", json!({})), ("channels.notify", json!({"topic": "t", "text": "x"})), ("channels.test", json!({"kind": "telegram", "id": id})),
            ("channels.history", json!({})), ("actions.run", json!({"action": "telegram.send", "input": {"text": "x"}})), ("actions.history", json!({})), ("telegram.connect", json!({"id": "other", "fields": {"token": TOKEN}}))] {
            told.push(match call(c, "ada", op, i) {
                Ok(v) => v.to_string(),
                Err(e) => format!("{} {e:?}", serde_json::to_string(&e).unwrap()),
            });
        }
    };
    everything(&c);
    for trouble in 0..4 {
        {
            let mut w = s.pretend.world.lock();
            (w.silent, w.rude, w.webhook, w.revoked) = (trouble == 0, trouble == 1, trouble == 2, trouble == 3);
        }
        everything(&c);
    }
    // nor is it repeated to someone who typed it wrong
    for token in [format!("{TOKEN} "), format!("{TOKEN}/../x"), format!("x{TOKEN}"), format!("{TOKEN}{}", "x".repeat(300))] {
        told.push(format!("{:?}", call(&c, "sam", "telegram.add", json!({"fields": {"token": token}}))));
    }
    c.drain_listeners().unwrap();
    assert!(told.iter().any(|t| t.contains("telegram.unsure")) && told.iter().any(|t| t.contains("telegram.unreachable")) && told.iter().any(|t| t.contains("Telegram refused: Bad Request")), "the troubles happened");
    told.extend(s.lines.0.lock().iter().cloned());
    told.extend(s.ear.0.lock().iter().map(|v| v.to_string()));
    assert!(s.lines.0.lock().len() > 10 && !s.ear.0.lock().is_empty());
    let part = TOKEN.split(':').nth(1).unwrap();
    for t in &told {
        assert!(!t.contains(part), "{t}");
    }
    drop(c);
    for f in std::fs::read_dir(&s.dir).unwrap() {
        let bytes = std::fs::read(f.unwrap().path()).unwrap();
        assert!(!bytes.windows(part.len()).any(|w| w == part.as_bytes()), "sealed where it is kept");
    }
}

#[test]
fn the_event_names_the_message_to_its_owner_and_carries_no_words() {
    let s = Setup::new();
    let c = s.with(&["ear"]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    s.pretend.says(TOKEN, said(2, 42, "my secret plan"));
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    c.drain_listeners().unwrap();
    let heard = s.ear.0.lock().clone();
    assert_eq!(heard, [json!({"audience": Audience::subject("ada"), "data": {"item": {"type": "telegram.message", "id": format!("{id}:42:2")}, "connection": id, "chat": "42", "at": START + 5_000}})]);
    assert_eq!(ok(&c, "ada", "telegram.messages", json!({}))["messages"][0]["id"], heard[0]["data"]["item"]["id"]);
}

// ---- once ---------------------------------------------------------------------------------------------------------------

#[test]
fn a_restart_neither_repeats_nor_loses_and_a_message_that_comes_twice_counts_once() {
    let s = Setup::new();
    let beside = ["channels", "shopping"];
    let c = s.with(&beside);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    s.pretend.world.lock().forgetful = true;
    s.pretend.says(TOKEN, said(2, 42, "buy milk"));
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    // taken in, and then the lights went out
    s.pretend.says(TOKEN, said(3, 42, "buy bread"));
    ok(&c, "ada", "telegram.take", json!({"id": id, "update": 3, "chat": "42", "kind": "private", "message": "3", "at": START + 5_000, "text": "buy bread"}));
    drop(c);
    // written while nothing ran
    s.pretend.says(TOKEN, said(4, 42, "buy eggs"));
    let c = s.with(&beside);
    assert_eq!(ok(&c, "ada", "telegram.poll", json!({"id": id})), json!({"received": 1, "handed": 2}));
    assert_eq!(ok(&c, "ada", "telegram.poll", json!({"id": id})), json!({"received": 0, "handed": 0}));
    assert_eq!(s.pretend.sent(), ["Added milk.", "Added bread.", "Added eggs."], "each once, in the order they were written");
}

#[test]
fn what_waited_longer_than_a_day_is_not_acted_on() {
    let s = Setup::new();
    let c = s.with(&["channels", "shopping"]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    ok(&c, "ada", "telegram.take", json!({"id": id, "update": 2, "chat": "42", "kind": "private", "message": "2", "at": START + 5_000, "text": "buy milk"}));
    s.clock.advance(2 * DAY);
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    assert_eq!((&ok(&c, "ada", "telegram.messages", json!({}))["messages"][0]["state"], list(&c, "ada")), (&json!("not_handled"), json!([])));
}

/// Handing on is another plugin's work: when its end is lost nobody can say whether it was done, so it is shown and not done again.
#[test]
fn a_message_cut_off_while_it_was_handed_on_is_shown_as_unknown_and_not_repeated() {
    let s = Setup::new();
    let c = s.with(&["channels", "shopping"]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    ok(&c, "ada", "telegram.take", json!({"id": id, "update": 2, "chat": "42", "kind": "private", "message": "2", "at": START + 5_000, "text": "buy milk"}));
    assert_eq!(ok(&c, "ada", "telegram.next", json!({"id": id}))["text"], "buy milk");
    drop(c);
    let c = s.with(&["channels", "shopping"]);
    s.clock.advance(2 * 60 * 60 * 1000);
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    assert_eq!((&ok(&c, "ada", "telegram.messages", json!({}))["messages"][0]["state"], list(&c, "ada")), (&json!("unknown"), json!([])));
}

/// Two copies of the server on one database, both reading: Telegram hands the same messages to both.
#[test]
fn two_copies_of_the_server_count_each_message_once() {
    let s = Setup::new();
    let beside = ["channels", "shopping"];
    let one = s.with(&beside);
    let id = linked(&s, &one, "ada", TOKEN, 42);
    let two = s.with(&beside);
    s.pretend.world.lock().forgetful = true;
    let _running = (one.start_services().unwrap(), two.start_services().unwrap());
    for n in 0..20 {
        s.pretend.says(TOKEN, said(10 + n, 42, &format!("buy {n}")));
        if n % 5 == 0 {
            std::thread::scope(|t| {
                for c in [&one, &two] {
                    t.spawn(|| ok(c, "ada", "telegram.poll", json!({"id": id})));
                }
            });
        }
    }
    until("all of them", || list(&one, "ada").as_array().unwrap().len() >= 20);
    std::thread::sleep(Duration::from_millis(2500));
    let mut got: Vec<i64> = list(&one, "ada").as_array().unwrap().iter().map(|v| v.as_str().unwrap().parse().unwrap()).collect();
    got.sort();
    assert_eq!((got, s.pretend.sent().len()), ((0..20).collect::<Vec<i64>>(), 20));
}

/// Telegram may start counting again from any number after a quiet week.
#[test]
fn after_a_quiet_week_a_message_with_a_lower_number_still_arrives() {
    let s = Setup::new();
    let c = s.with(&[]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    s.pretend.says(TOKEN, said(500, 42, "one"));
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    s.clock.advance(8 * DAY);
    s.pretend.says(TOKEN, said_at(7, 42, "private", "two", START + 8 * DAY));
    assert_eq!(ok(&c, "ada", "telegram.poll", json!({"id": id}))["received"], 1);
    assert_eq!(ok(&c, "ada", "telegram.poll", json!({"id": id}))["received"], 0);
    assert_eq!(s.pretend.world.lock().looks.last().unwrap().1, Some(8));
}

#[test]
fn only_the_newest_messages_are_kept() {
    let s = Setup::new();
    let c = s.with(&[]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    for n in 0..nuah_telegram::KEEP as i64 + 5 {
        ok(&c, "ada", "telegram.take", json!({"id": id, "update": 2 + n, "chat": "42", "kind": "private", "message": n.to_string(), "at": START + 5_000 + n, "text": n.to_string()}));
    }
    ok(&c, "ada", "telegram.unlink", json!({"id": id, "chat": "42"}));
    assert_eq!(ok(&c, "ada", "telegram.messages", json!({}))["messages"], json!([]));
    let id = linked(&s, &c, "sam", "2002:pretend-token-of-sam", 43);
    for n in 0..nuah_telegram::KEEP as i64 + 5 {
        ok(&c, "sam", "telegram.take", json!({"id": id, "update": 2 + n, "chat": "43", "kind": "private", "message": n.to_string(), "at": START + 5_000 + n, "text": n.to_string()}));
    }
    ok(&c, "sam", "telegram.remove", json!({"id": id}));
    let db = SqliteDb::open(s.dir.join("test.db").to_str().unwrap()).unwrap();
    db.read(&mut |r| {
        assert_eq!(r.count(nuah_telegram::RECEIVED, &[])?, 0, "nothing is left behind");
        Ok(())
    })
    .unwrap();
}

// ---- chats --------------------------------------------------------------------------------------------------------------

#[test]
fn a_group_is_linked_by_the_word_read_and_written_to_but_never_handed_on() {
    let s = Setup::new();
    let c = s.with(&["channels", "shopping"]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    assert_eq!(reason(call(&c, "ada", "telegram.send", json!({"chat": "-7", "text": "hi"}))), "telegram.unknown_chat");
    let code = ok(&c, "ada", "telegram.link", json!({"id": id}));
    assert!(code["group_url"].as_str().unwrap().starts_with("https://t.me/bot1001?startgroup="));
    let start = format!("/start@bot1001 {}", code["code"].as_str().unwrap());
    let group = |n: i64, chat: i64, t: &str| said_at(n, chat, "supergroup", t, START + 5_000);
    // the word works once: the second group stays a stranger
    for u in [group(2, -7, &start), group(3, -8, &start), group(4, -7, "buy a boat"), group(5, -8, "buy a plane")] {
        s.pretend.says(TOKEN, u);
    }
    assert_eq!(ok(&c, "ada", "telegram.poll", json!({"id": id})), json!({"received": 1, "handed": 0}));
    let m = ok(&c, "ada", "telegram.messages", json!({"chat": "-7"}))["messages"].clone();
    assert_eq!((m.as_array().unwrap().len(), &m[0]["text"], &m[0]["title"]), (1, &json!("buy a boat"), &json!("Family")));
    assert_eq!(list(&c, "ada"), json!([]), "other people's words are not handed on");
    ok(&c, "ada", "telegram.send", json!({"chat": "-7", "text": "hello all"}));
    assert_eq!(s.pretend.world.lock().sent.last().unwrap().1["chat_id"], "-7");
    ok(&c, "ada", "telegram.unlink", json!({"id": id, "chat": "-7"}));
    assert_eq!(reason(call(&c, "ada", "telegram.send", json!({"chat": "-7", "text": "hi"}))), "telegram.unknown_chat");
    // a word that got old links nothing
    let old = ok(&c, "ada", "telegram.link", json!({"id": id}))["code"].as_str().unwrap().to_string();
    s.clock.advance(61 * 60_000);
    s.pretend.says(TOKEN, group(6, -7, &format!("/start {old}")));
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    assert_eq!(view(&c, "ada")["chats"].as_array().unwrap().len(), 1);
}

#[test]
fn a_long_message_is_cut_where_telegram_would_refuse_it_and_the_answer_says_so() {
    let s = Setup::new();
    let c = s.with(&[]);
    linked(&s, &c, "ada", TOKEN, 42);
    assert_eq!(ok(&c, "ada", "telegram.send", json!({"text": "🌱".repeat(3000)}))["cut"], true);
    assert_eq!(s.pretend.sent()[0].encode_utf16().count(), 4096);
    assert_eq!(ok(&c, "ada", "telegram.send", json!({"text": "short"}))["cut"], false);
}

// ---- who may, and for how long ------------------------------------------------------------------------------------------

#[test]
fn a_bot_is_read_for_one_connection_only() {
    let s = Setup::new();
    let c = s.with(&[]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    for n in ["ada", "sam"] {
        assert_eq!(reason(call(&c, n, "telegram.add", json!({"fields": {"token": TOKEN}}))), "telegram.bot_taken");
    }
    assert_eq!(ok(&c, "sam", "telegram.list", json!({}))["connections"], json!([]), "nothing is kept of it");
    ok(&c, "ada", "telegram.remove", json!({"id": id}));
    linked(&s, &c, "sam", TOKEN, 43);
}

#[test]
fn the_clock_reads_with_the_owners_yes_and_stops_when_it_or_the_owner_is_gone() {
    let s = Setup::new();
    let c = s.with(&["channels", "shopping"]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    let _services = c.start_services().unwrap();
    s.pretend.says(TOKEN, said(2, 42, "buy milk"));
    until("read by the clock", || list(&c, "ada") == json!(["milk"]));
    for w in [who("ada"), Identity::new("root", "root", &["admin"])] {
        for (op, i) in [("telegram.watching", json!({})), ("telegram.drop", json!({"bot": "1001", "delegation": "x"}))] {
            assert_eq!(c.call_as(&w, op, i, None).unwrap_err().category, Category::Denied, "only the clock itself");
        }
    }
    let looks = || {
        std::thread::sleep(Duration::from_millis(300));
        let before = s.pretend.world.lock().looks.len();
        std::thread::sleep(Duration::from_millis(1500));
        s.pretend.world.lock().looks.len() - before
    };
    ok(&c, "ada", "telegram.update", json!({"id": id, "enabled": false}));
    assert_eq!((looks(), &view(&c, "ada")["state"]), (0, &json!("off")));
    assert_eq!(reason(call(&c, "ada", "telegram.send", json!({"id": id, "text": "x"}))), "telegram.off");
    // what was written while it was off is not acted on later
    s.pretend.says(TOKEN, said(3, 42, "buy a car"));
    s.clock.advance(60_000);
    ok(&c, "ada", "telegram.update", json!({"id": id, "enabled": true}));
    s.pretend.says(TOKEN, said_at(4, 42, "private", "buy tea", START + 61_000));
    until("on again", || list(&c, "ada") == json!(["milk", "tea"]));
    s.gone.0.lock().push("ada".into());
    assert_eq!(looks(), 0, "nobody works for an account that is closed");
    s.gone.0.lock().clear();
    assert_eq!(view(&c, "ada")["state"], "needs_yes");
    ok(&c, "ada", "telegram.check", json!({"id": id}));
    assert_eq!(view(&c, "ada")["state"], "active");
    assert!(looks() >= 1);
    // a year later the person is asked again, and the bot still writes
    s.clock.advance(366 * DAY);
    until("the yes ended", || view(&c, "ada")["state"] == "needs_yes");
    assert_eq!(looks(), 0);
    ok(&c, "ada", "telegram.send", json!({"text": "still here"}));
    let mut key = who("sam");
    key.via = Some("key-1".into());
    let r = c.call_as(&key, "telegram.add", json!({"fields": {"token": "3003:pretend-token-of-key"}}), None);
    assert_eq!(r.unwrap_err().category, Category::Denied, "a key gives no standing approval");
}

#[test]
fn a_token_that_ended_is_told_and_a_new_one_for_the_same_bot_keeps_everything() {
    let s = Setup::new();
    let c = s.with(&[]);
    assert_eq!(reason(call(&c, "ada", "telegram.add", json!({"fields": {"token": "not a token"}}))), "telegram.bad_token");
    let id = linked(&s, &c, "ada", TOKEN, 42);
    s.pretend.world.lock().webhook = true;
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    assert_eq!(view(&c, "ada")["state"], "error");
    s.pretend.world.lock().webhook = false;
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    assert_eq!(view(&c, "ada")["state"], "active");
    s.pretend.world.lock().revoked = true;
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    assert_eq!(view(&c, "ada")["state"], "needs_key");
    assert_eq!(reason(call(&c, "sam", "telegram.add", json!({"fields": {"token": TOKEN}}))), "telegram.bad_token");
    s.pretend.world.lock().revoked = false;
    let fresh = "1001:pretend-token-that-is-new";
    assert_eq!(ok(&c, "ada", "telegram.connect", json!({"id": id, "fields": {"token": fresh}}))["status"], "active");
    ok(&c, "ada", "telegram.send", json!({"text": "back"}));
    assert_eq!(s.pretend.world.lock().sent.last().unwrap().0, fresh);
    // another bot under the same id has nothing of the first
    assert_eq!(ok(&c, "ada", "telegram.connect", json!({"id": id, "fields": {"token": "4004:pretend-token-of-another"}}))["status"], "needs_chat");
}

// ---- from the one that only knew channels -------------------------------------------------------------------------------

/// What `nuah-channels` had under this id up to 0.23: the parts that leave something behind.
struct Before;
impl Plugin for Before {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": ID, "version": "0.1.0", "namespaces": ["telegram"],
            "requires": {"capabilities": ["net", "secrets", "serve", "delegate"], "plugins": ["@nuah/channels"], "extension_points": ["channels.kind@^1"]},
            "settings_schema": {"type": "object", "properties": {"poll_seconds": {"type": "integer"}, "api": {"type": "string"}}},
            "data": {"schema": {"version": 3, "collections": {
                "telegram.connections": {"type": "object", "per_subject": true, "required": ["label"], "properties": {"label": {"type": "string", "maxLength": 100}, "enabled": {"type": "boolean"}, "fields": {"type": "object"}, "created": {"type": "integer"}, "offset": {"type": "integer"}}},
                "telegram.watch": {"type": "object", "properties": {"delegation": {"type": "string"}}}}}},
            "operations": {"telegram.add": {"kind": "command", "permission": "channels.use"},
                "telegram.poll": {"kind": "outbound", "permission": "channels.use", "input": {"type": "object", "required": ["id"], "properties": {"id": {"type": "string"}}, "additionalProperties": false}}}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.op("telegram.add", |tx, _| {
            let now = tx.now();
            let d = tx.create("telegram.connections", json!({"label": "My phone", "enabled": true, "fields": {"chat_id": "42"}, "created": now, "offset": 5}))?;
            tx.set_secret(&format!("c:{}:token", d.id), TOKEN)?;
            let yes = tx.delegate(NewDelegation { purpose: "Look for new messages from your Telegram chat".into(), operations: vec!["telegram.poll".into()], until: now + 365 * DAY })?;
            tx.put("telegram.watch", &d.id, json!({"delegation": yes}), Expect::Any)?;
            Ok(json!({"id": d.id}))
        });
        b.outbound("telegram.poll", |_, _| Ok(json!({})));
    }
}

#[test]
fn a_bot_from_the_older_plugin_keeps_its_token_and_chat_writes_at_once_and_reads_after_one_check() {
    let mut s = Setup::new();
    // it kept no address beside a token: that one was given for the usual service
    s.api = Some(Value::Null);
    s.relay = Some(Relay { to: s.pretend.url.clone(), meant: Default::default() });
    let old = s.with_bot(Arc::new(Before), &["channels", "shopping"]);
    let id = ok(&old, "ada", "telegram.add", json!({}))["id"].clone();
    drop(old);
    let c = s.with(&["channels", "shopping"]);
    let v = view(&c, "ada");
    assert_eq!((&v["id"], &v["label"], &v["state"], &v["chats"][0]["id"]), (&id, &json!("My phone"), &json!("needs_yes"), &json!("42")));
    ok(&c, "ada", "telegram.send", json!({"text": "still yours"}));
    let _services = c.start_services().unwrap();
    s.pretend.says(TOKEN, said(5, 42, "buy milk"));
    std::thread::sleep(Duration::from_millis(1300));
    assert!(s.pretend.world.lock().looks.is_empty(), "the old yes was for another promise");
    assert_eq!(ok(&c, "ada", "telegram.check", json!({"id": id}))["status"], "active");
    until("read again", || list(&c, "ada") == json!(["milk"]));
}

#[test]
fn as_a_channel_it_has_arabic_words_too() {
    let s = Setup::new();
    let c = s.with(&["channels"]);
    let k = ok(&c, "ada", "channels.kinds", json!({}))["kinds"][0].clone();
    assert_eq!((&k["title"], &k["words"]["title"]), (&json!("Telegram"), &json!({"en": "Telegram", "ar": "تلغرام"})));
    assert!(k["words"]["description"]["ar"].is_string() && k["fields"].as_array().unwrap().iter().all(|f| f["words"]["label"]["ar"].is_string() && f["words"]["help"]["ar"].is_string()), "{k}");
}

// ---- the list of connections --------------------------------------------------------------------------------------------

fn listed(c: &Core, n: &str) -> Value {
    ok(c, n, "connections.list", json!({}))["connections"][0].clone()
}

/// The list itself, not a stand-in: what the clock finds out reaches it under the person's yes.
#[test]
fn the_list_of_connections_hears_that_the_chat_is_linked_and_that_the_token_ended() {
    let s = Setup::new();
    let c = s.with(&["list"]);
    let line = ok(&c, "ada", "connections.connect", json!({"kind": "telegram", "fields": {"token": TOKEN}}))["connection"].clone();
    assert_eq!(line["status"], "needs_chat");
    let id = line["id"].as_str().unwrap().to_string();
    let code = ok(&c, "ada", "telegram.link", json!({"id": id}))["code"].as_str().unwrap().to_string();
    let until_yes = view(&c, "ada")["until"].clone();
    s.clock.advance(1000);
    let _services = c.start_services().unwrap();
    s.pretend.says(TOKEN, said(1, 42, &format!("/start {code}")));
    until("the list hears of the chat", || listed(&c, "ada")["status"] == "active");
    assert_eq!(view(&c, "ada")["until"], until_yes, "the clock gives no new yes for the person");
    s.pretend.world.lock().revoked = true;
    until("the list hears of the dead token", || listed(&c, "ada")["status"] == "needs_key");
    assert_eq!(view(&c, "ada")["state"], "needs_key");
    assert_eq!(ok(&c, "sam", "connections.list", json!({}))["connections"], json!([]));
}

#[test]
fn a_token_found_dead_while_sending_reaches_the_list_too() {
    let s = Setup::new();
    let c = s.with(&["list"]);
    let id = ok(&c, "ada", "connections.connect", json!({"kind": "telegram", "fields": {"token": TOKEN}}))["connection"]["id"].clone();
    let code = ok(&c, "ada", "telegram.link", json!({"id": id}))["code"].as_str().unwrap().to_string();
    s.pretend.says(TOKEN, said(1, 42, &format!("/start {code}")));
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    assert_eq!(listed(&c, "ada")["status"], "active");
    s.pretend.world.lock().revoked = true;
    assert_eq!(reason(call(&c, "ada", "telegram.send", json!({"text": "hi"}))), "telegram.needs_key");
    assert_eq!(listed(&c, "ada")["status"], "needs_key");
}

/// What changed at the bot shows in the list at once: nobody has to check, and no clock has to run.
#[test]
fn the_list_shows_how_the_bot_is_without_a_check() {
    let s = Setup::new();
    let c = s.with(&["list"]);
    let id = ok(&c, "ada", "connections.connect", json!({"kind": "telegram", "fields": {"token": TOKEN}}))["connection"]["id"].clone();
    let code = ok(&c, "ada", "telegram.link", json!({"id": id}))["code"].as_str().unwrap().to_string();
    let line = listed(&c, "ada");
    assert_eq!(line["status"], "needs_chat");
    assert!(line["message"].as_str().unwrap().contains(&code), "the word that counts now, not the first one: {line}");
    s.pretend.says(TOKEN, said(1, 42, &format!("/start {code}")));
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    assert_eq!(listed(&c, "ada")["status"], "active");
    for (on, status) in [(false, "paused"), (true, "active")] {
        ok(&c, "ada", "telegram.update", json!({"id": id, "enabled": on}));
        assert_eq!(listed(&c, "ada")["status"], status);
    }
    ok(&c, "ada", "telegram.unlink", json!({"id": id, "chat": "42"}));
    let line = listed(&c, "ada");
    assert_eq!((&line["status"], &line["message"]), (&json!("needs_chat"), &json!("Link your chat: open your bot and press Start.")), "a used word is not shown");
    // a year on, the yes to reading has ended
    s.clock.advance(366 * 86_400_000);
    assert_eq!((&listed(&c, "ada")["status"], &view(&c, "ada")["state"]), (&json!("expired"), &json!("needs_yes")));
    ok(&c, "ada", "connections.check", json!({"id": id}));
    assert_eq!(listed(&c, "ada")["status"], "needs_chat");
    ok(&c, "ada", "telegram.remove", json!({"id": id}));
    assert_eq!(listed(&c, "ada")["status"], "error", "removed at the bot's own page");
    assert_eq!(reason(call(&c, "sam", "telegram.state", json!({"id": id}))), "kernel.not_found");
}

#[test]
fn a_refused_token_shows_in_a_list_that_could_not_be_told() {
    let s = Setup::new();
    let c = s.with(&["list", "deaf"]);
    let id = ok(&c, "ada", "connections.connect", json!({"kind": "telegram", "fields": {"token": TOKEN}}))["connection"]["id"].clone();
    let code = ok(&c, "ada", "telegram.link", json!({"id": id}))["code"].as_str().unwrap().to_string();
    s.pretend.says(TOKEN, said(1, 42, &format!("/start {code}")));
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    s.pretend.world.lock().revoked = true;
    assert_eq!(reason(call(&c, "ada", "telegram.send", json!({"text": "hi"}))), "telegram.needs_key");
    let line = listed(&c, "ada");
    assert_eq!((&line["status"], &line["message"]), (&json!("needs_key"), &json!("Telegram no longer accepts this bot's token. Connect it again with a new one.")));
}

#[test]
fn a_check_keeps_the_word_the_person_may_be_about_to_send() {
    let s = Setup::new();
    let c = s.with(&["list"]);
    let made = ok(&c, "ada", "connections.connect", json!({"kind": "telegram", "fields": {"token": TOKEN}}))["connection"].clone();
    let id = made["id"].clone();
    let told = made["message"].as_str().unwrap().to_string();
    assert_eq!(ok(&c, "ada", "telegram.check", json!({"id": id}))["message"], told);
    s.clock.advance(59 * 60_000);
    assert_eq!(ok(&c, "ada", "connections.check", json!({"id": id}))["connection"]["message"], told);
    // over: a check gives a new one, and the old one links nothing
    s.clock.advance(60_000);
    let new = ok(&c, "ada", "telegram.check", json!({"id": id}))["message"].as_str().unwrap().to_string();
    assert_ne!(new, told);
    let word = |m: &str| m.split("start=").nth(1).unwrap().split(' ').next().unwrap().to_string();
    s.pretend.says(TOKEN, said(1, 99, &format!("/start {}", word(&told))));
    s.pretend.says(TOKEN, said(2, 42, &format!("/start {}", word(&new))));
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    assert_eq!(view(&c, "ada")["chats"][0]["id"], "42");
    // unlinked again: the word was used up, so a check gives another
    ok(&c, "ada", "telegram.unlink", json!({"id": id, "chat": "42"}));
    let next = ok(&c, "ada", "telegram.check", json!({"id": id}))["message"].as_str().unwrap().to_string();
    assert_ne!(next, new);
    // and with a new token nothing of before links a chat
    assert_ne!(ok(&c, "ada", "telegram.connect", json!({"id": id, "fields": {"token": TOKEN}}))["message"], next);
}

// ---- only the linked chat -----------------------------------------------------------------------------------------------

#[test]
fn a_name_never_picks_a_chat_neither_when_sending_nor_when_linking() {
    let s = Setup::new();
    let c = s.with(&[]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    s.pretend.says(TOKEN, said(2, 99, "hello from Someone"));
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    for chat in ["99", "Someone", "@someone", "Family", "042", "42 "] {
        assert_eq!(reason(call(&c, "ada", "telegram.send", json!({"id": id, "chat": chat, "text": "hi"}))), "telegram.unknown_chat", "{chat}");
        assert_eq!(ok(&c, "ada", "telegram.messages", json!({"chat": chat}))["messages"], json!([]), "{chat}");
    }
    assert!(s.pretend.sent().is_empty());
    // Telegram takes a public @name where a number is asked: that would be someone else's chat
    for chat in ["@channel", "Someone", "4 2", "-", "+42"] {
        assert_eq!(reason(call(&c, "ada", "telegram.add", json!({"fields": {"token": "1002:pretend-token-of-ada", "chat_id": chat}}))), "telegram.bad_chat", "{chat}");
    }
    assert_eq!(ok(&c, "ada", "telegram.list", json!({}))["connections"].as_array().unwrap().len(), 1);
}

#[test]
fn a_stranger_or_an_unlinked_chat_leaves_nothing_stored() {
    let s = Setup::new();
    let c = s.with(&["ear"]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    s.pretend.says(TOKEN, said(2, 99, "words-of-a-stranger"));
    s.pretend.says(TOKEN, said(3, 42, "words-before-unlinking"));
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    ok(&c, "ada", "telegram.unlink", json!({"id": id, "chat": "42"}));
    s.pretend.says(TOKEN, said(4, 42, "words-after-unlinking"));
    assert_eq!(ok(&c, "ada", "telegram.poll", json!({"id": id}))["received"], 0);
    assert_eq!(ok(&c, "ada", "telegram.messages", json!({}))["messages"], json!([]));
    assert_eq!(view(&c, "ada")["chats"], json!([]));
    assert_eq!(reason(call(&c, "ada", "telegram.send", json!({"id": id, "chat": "42", "text": "hi"}))), "telegram.unknown_chat");
    c.drain_listeners().unwrap();
    assert_eq!(s.ear.0.lock().len(), 1, "only the linked chat was announced");
    drop(c);
    for f in std::fs::read_dir(&s.dir).unwrap() {
        let bytes = std::fs::read(f.unwrap().path()).unwrap();
        for words in ["words-of-a-stranger", "words-after-unlinking"] {
            assert!(!bytes.windows(words.len()).any(|w| w == words.as_bytes()), "{words}");
        }
    }
}

// ---- the token goes only where it was given for --------------------------------------------------------------------------

const CHANGED: &str = "The address of the bot service changed. Give the bot's token again.";

fn hits(p: &Pretend) -> usize {
    p.world.lock().hits
}

#[test]
fn another_address_gets_nothing_until_the_person_gives_the_token_again() {
    let mut s = Setup::new();
    let c = s.with(&[]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    s.pretend.says(TOKEN, said(2, -7, "not linked"));
    drop(c);
    let old = std::mem::replace(&mut s.pretend, Pretend::start());
    let before = hits(&old);
    let c = s.with(&[]);
    let v = view(&c, "ada");
    assert_eq!((&v["state"], &v["message"], &v["chats"][0]["id"]), (&json!("needs_key"), &json!(CHANGED), &json!("42")));
    let e = call(&c, "ada", "telegram.send", json!({"text": "hi"})).unwrap_err();
    assert_eq!((e.reason.as_deref(), e.message.as_str()), (Some("telegram.api_changed"), CHANGED));
    assert_eq!(reason(call(&c, "ada", "telegram.send", json!({"id": id, "text": "hi"}))), "telegram.api_changed");
    assert_eq!(ok(&c, "ada", "telegram.poll", json!({"id": id}))["received"], 0);
    let checked = ok(&c, "ada", "telegram.check", json!({"id": id}));
    assert_eq!((&checked["status"], &checked["message"], &checked["account"]), (&json!("needs_key"), &json!(CHANGED), &json!("@bot1001")));
    assert_eq!((hits(&s.pretend), hits(&old)), (0, before), "nothing is sent");
    // given again, for the new address, and what was linked is still there
    assert_eq!(ok(&c, "ada", "telegram.connect", json!({"id": id, "fields": {"token": TOKEN}}))["status"], "active");
    ok(&c, "ada", "telegram.send", json!({"text": "back"}));
    assert_eq!(s.pretend.sent(), ["back"]);
    // a new server may count from the start
    s.pretend.says(TOKEN, said(1, 42, "hello again"));
    assert_eq!(ok(&c, "ada", "telegram.poll", json!({"id": id}))["received"], 1);
    assert_eq!(hits(&old), before);
}

#[test]
fn the_clock_stops_quietly_tells_the_list_and_goes_on_when_the_address_is_back() {
    let mut s = Setup::new();
    let c = s.with(&["list"]);
    let id = ok(&c, "ada", "connections.connect", json!({"kind": "telegram", "fields": {"token": TOKEN}}))["connection"]["id"].as_str().unwrap().to_string();
    let code = ok(&c, "ada", "telegram.link", json!({"id": id}))["code"].as_str().unwrap().to_string();
    s.pretend.says(TOKEN, said(1, 42, &format!("/start {code}")));
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    assert_eq!(listed(&c, "ada")["status"], "active");
    drop(c);
    let old = std::mem::replace(&mut s.pretend, Pretend::start());
    let before = hits(&old);
    let c = s.with(&["list"]);
    s.lines.0.lock().clear();
    let services = c.start_services().unwrap();
    until("the list hears of it", || listed(&c, "ada")["status"] == "needs_key");
    assert_eq!(listed(&c, "ada")["message"], CHANGED);
    std::thread::sleep(Duration::from_millis(2300));
    drop(services);
    assert_eq!((hits(&s.pretend), hits(&old)), (0, before));
    let failed: Vec<String> = s.lines.0.lock().iter().filter(|l| l.contains("operation.failed")).cloned().collect();
    assert!(failed.is_empty(), "{failed:?}");
    drop(c);
    s.pretend = old;
    let c = s.with(&["list"]);
    let _services = c.start_services().unwrap();
    until("read again with the token that is kept", || listed(&c, "ada")["status"] == "active");
    assert_eq!(view(&c, "ada")["state"], "active");
}

#[test]
fn a_bot_kept_without_an_address_goes_to_the_usual_service_only() {
    let mut s = Setup::new();
    let old = s.with_bot(Arc::new(Before), &["channels", "shopping"]);
    ok(&old, "ada", "telegram.add", json!({}));
    drop(old);
    let c = s.with(&["channels", "shopping"]);
    assert_eq!(view(&c, "ada")["message"], CHANGED);
    assert_eq!(reason(call(&c, "ada", "telegram.send", json!({"text": "hi"}))), "telegram.api_changed");
    assert_eq!(hits(&s.pretend), 0);
    drop(c);
    let meant = Arc::new(Mutex::new(vec![]));
    s.api = Some(Value::Null);
    s.relay = Some(Relay { to: s.pretend.url.clone(), meant: meant.clone() });
    let c = s.with(&["channels", "shopping"]);
    ok(&c, "ada", "telegram.send", json!({"text": "hi"}));
    assert_eq!(*meant.lock(), [format!("https://api.telegram.org/bot{TOKEN}/sendMessage")]);
}

#[test]
fn plain_http_goes_no_further_than_this_machine_and_https_to_a_server_of_ones_own_is_fine() {
    let mut s = Setup::new();
    let meant = Arc::new(Mutex::new(vec![]));
    s.relay = Some(Relay { to: s.pretend.url.clone(), meant: meant.clone() });
    for api in ["http://bots.example:8081", "http://192.168.1.5:8081", "ftp://bots.example", "https://ada:x@bots.example", "https://bots.example?a=1", "not an address"] {
        s.api = Some(json!(api));
        let c = s.with(&[]);
        assert_eq!(reason(call(&c, "ada", "telegram.add", json!({"fields": {"token": TOKEN}}))), "telegram.bad_api", "{api}");
    }
    assert!(meant.lock().is_empty(), "nothing is sent");
    s.api = Some(json!("https://bots.lan:8443/"));
    let c = s.with(&[]);
    ok(&c, "ada", "telegram.add", json!({"fields": {"token": TOKEN}}));
    assert_eq!(*meant.lock(), [format!("https://bots.lan:8443/bot{TOKEN}/getMe")]);
}

#[test]
fn an_address_that_sends_on_is_not_followed() {
    let s = Setup::new();
    let c = s.with(&[]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    let elsewhere = Pretend::start();
    for status in [301, 302, 307, 308] {
        s.pretend.world.lock().moved = Some((status, elsewhere.url.clone()));
        assert_eq!(reason(call(&c, "ada", "telegram.send", json!({"text": "hi"}))), "telegram.send_failed");
        assert_eq!(reason(call(&c, "ada", "telegram.check", json!({"id": id}))), "telegram.refused");
        assert_eq!(reason(call(&c, "ada", "telegram.poll", json!({"id": id}))), "telegram.refused");
        assert_eq!(reason(call(&c, "ada", "telegram.add", json!({"fields": {"token": "1002:pretend-token-of-ada"}}))), "telegram.refused");
    }
    assert_eq!(hits(&elsewhere), 0);
}

// ---- topics, buttons and formatting -------------------------------------------------------------------------------------

fn did(s: &Setup, method: &str) -> Vec<Value> {
    s.pretend.world.lock().did.iter().filter(|(m, _)| m == method).map(|(_, b)| b.clone()).collect()
}
fn pressed(update: i64, chat: i64, data: &str) -> Value {
    json!({"update_id": update, "callback_query": {"id": format!("q{update}"), "from": {"id": chat}, "data": data, "message": {"message_id": 31, "message_thread_id": 77, "chat": {"id": chat, "type": "private"}}}})
}

/// What is written in a topic is told with its topic, and the answer goes back there.
#[test]
fn a_topic_is_told_and_the_answer_stays_in_it() {
    let s = Setup::new();
    let c = s.with(&["channels", "shopping", "talker"]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    let mut u = said(2, 42, "hello");
    u["message"]["message_thread_id"] = json!(77);
    s.pretend.says(TOKEN, u);
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    let heard = s.talker.0.lock().clone();
    assert_eq!((heard.len(), &heard[0]["topic"], &heard[0]["text"]), (1, &json!("77"), &json!("hello")));
    let sent = s.pretend.world.lock().sent.clone();
    assert_eq!((&sent[0].1["message_thread_id"], &sent[0].1["text"]), (&json!(77), &json!("Heard.")));
}

/// A press reaches the product once, with its message; a stranger's press and a press in a group reach nobody.
#[test]
fn only_the_owner_presses_a_button_and_each_press_counts_once() {
    let s = Setup::new();
    let c = s.with(&["channels", "shopping", "talker", "ear"]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    s.pretend.world.lock().forgetful = true;
    let mut group = pressed(4, 42, "yes:1");
    group["callback_query"]["message"]["chat"] = json!({"id": -7, "type": "supergroup"});
    for u in [pressed(2, 42, "yes:1"), pressed(3, 99, "yes:1"), group] {
        s.pretend.says(TOKEN, u);
    }
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    let heard = s.talker.0.lock().clone();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert_eq!((&heard[0]["press"], &heard[0]["message"], &heard[0]["topic"]), (&json!("yes:1"), &json!("31"), &json!("77")));
    assert_eq!(did(&s, "answerCallbackQuery")[0]["callback_query_id"], "q2", "the button stops waiting");
    assert_eq!(ok(&c, "ada", "telegram.messages", json!({}))["messages"].as_array().unwrap().iter().filter(|m| m["text"] == "").count(), 0, "a press is no message");
}

/// A product that knows nothing of buttons is never handed one.
#[test]
fn an_older_product_hears_words_only() {
    let s = Setup::new();
    let c = s.with(&["channels", "shopping"]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    s.pretend.says(TOKEN, pressed(2, 42, "buy poison"));
    s.pretend.says(TOKEN, said(3, 42, "buy milk"));
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    assert_eq!(list(&c, "ada"), json!(["milk"]));
}

#[test]
fn stop_on_a_draft_is_told_as_a_press() {
    let s = Setup::new();
    let c = s.with(&["channels", "talker"]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    ok(&c, "ada", "telegram.draft", json!({"id": id, "topic": "77", "draft": 5, "text": "# So far", "markdown": true, "can_stop": true}));
    let d = did(&s, "sendRichMessageDraft");
    assert_eq!((&d[0]["chat_id"], &d[0]["message_thread_id"], &d[0]["draft_id"], &d[0]["can_stop"]), (&json!(42), &json!(77), &json!(5), &json!(true)));
    s.pretend.says(TOKEN, json!({"update_id": 2, "stopped_message_generation": {"chat": {"id": 42, "type": "private"}, "message_thread_id": 77, "draft_id": 5}}));
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    let heard = s.talker.0.lock().clone();
    assert_eq!((&heard[0]["press"], &heard[0]["topic"]), (&json!("stop"), &json!("77")));
}

/// A table goes out as one; what Telegram cannot read as formatting still arrives, as it is written.
#[test]
fn formatting_and_buttons_go_out_and_words_arrive_even_when_the_formatting_does_not() {
    let s = Setup::new();
    let c = s.with(&[]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    let table = "| a | b |\n|---|---|\n| 1 | 2 |";
    let input = json!({"id": id, "text": table, "title": "Sums", "markdown": true, "topic": "77", "buttons": [[{"title": "Yes", "press": "yes:1", "style": "success"}, {"title": "nothing"}], [{"title": "Open", "url": "https://example.org"}]]});
    assert_eq!(ok(&c, "ada", "telegram.send", input.clone())["message"], "500");
    let rich = did(&s, "sendRichMessage")[0].clone();
    assert_eq!(rich["rich_message"]["markdown"], format!("**Sums**\n\n{table}"));
    assert_eq!(rich["reply_markup"]["inline_keyboard"], json!([[{"text": "Yes", "callback_data": "yes:1", "style": "success"}], [{"text": "Open", "url": "https://example.org"}]]));
    s.pretend.world.lock().plain_only = true;
    ok(&c, "ada", "telegram.send", input);
    let sent = s.pretend.world.lock().sent[0].1.clone();
    assert!(sent["text"].as_str().unwrap().contains("| 1 | 2 |") && sent["reply_markup"].is_object() && sent["rich_message"].is_null(), "{sent}");
    ok(&c, "ada", "telegram.edit", json!({"id": id, "message": "500", "text": "Done"}));
    let e = did(&s, "editMessageText").pop().unwrap();
    assert_eq!((&e["message_id"], &e["text"], &e["reply_markup"]), (&json!(500), &json!("Done"), &Value::Null));
}

#[test]
fn a_first_topic_switches_topics_on_and_a_short_wait_is_waited_out() {
    let s = Setup::new();
    let c = s.with(&[]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    assert_eq!(ok(&c, "ada", "telegram.topic.open", json!({"id": id, "name": "Madar · Fix login"}))["topic"], "77");
    assert_eq!(did(&s, "setMySettings").len(), 1);
    s.pretend.world.lock().busy = true;
    ok(&c, "ada", "telegram.commands.set", json!({"id": id, "commands": [{"command": "agent", "description": "Switch the agent"}]}));
    let set = did(&s, "setMyCommands");
    assert_eq!((set.len(), &set[1]["scope"]), (2, &json!({"type": "chat", "chat_id": "42"})));
    for (op, input) in [("telegram.topic.open", json!({"id": id, "name": "x"})), ("telegram.edit", json!({"id": id, "message": "1", "text": "x"})), ("telegram.draft", json!({"id": id, "draft": 1, "text": "x"}))] {
        assert_eq!(call(&c, "sam", op, input).unwrap_err().category, Category::NotFound, "{op}");
    }
}

/// Connecting a bot is a yes to what follows a message too, by name, or nothing written to it could ever start any work.
#[test]
fn the_yes_to_reading_covers_the_work_a_message_goes_on_with() {
    let s = Setup::new();
    let c = s.with(&["channels", "talker"]);
    let _services = c.start_services().unwrap();
    let id = linked(&s, &c, "ada", TOKEN, 42);
    let later = ok(&c, "ada", "channels.handlers", json!({}))["later"].clone();
    assert_eq!(later, json!([{"operation": "talker.work", "description": "Do the work"}]), "only what its owner hands over and the operator granted");
    s.pretend.says(TOKEN, said(2, 42, "work"));
    until("heard", || s.talker.0.lock().iter().any(|i| i["text"] == "work"));
    assert_eq!(view(&c, "ada")["id"], id.as_str());
}

/// Someone sends a photo, a file or a voice note, with words or without.
fn sent_file(update: i64, chat: i64, words: &str, what: Value) -> Value {
    let mut u = said(update, chat, "");
    u["message"].as_object_mut().unwrap().remove("text");
    if !words.is_empty() {
        u["message"]["caption"] = json!(words);
    }
    u["message"].as_object_mut().unwrap().extend(what.as_object().unwrap().clone());
    u
}

/// A photo without a word reaches the product that knows files, which then fetches it; one that knows only words is not handed it.
#[test]
fn a_photo_is_handed_on_and_its_bytes_are_fetched_only_by_its_owner() {
    let s = Setup::new();
    let c = s.with(&["channels", "shopping", "talker"]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    s.pretend.says(TOKEN, sent_file(2, 42, "", json!({"photo": [{"file_id": "small", "file_size": 10}, {"file_id": "large", "file_size": 20}]})));
    s.pretend.says(TOKEN, sent_file(3, 42, "Read it", json!({"document": {"file_id": "D", "file_name": "a/b\u{202e}.pdf", "mime_type": "application/pdf", "file_size": 7}})));
    s.pretend.says(TOKEN, sent_file(4, 42, "", json!({"voice": {"file_id": "V", "duration": 3, "mime_type": "audio/ogg", "file_size": 5}})));
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    let heard = s.talker.0.lock().clone();
    assert_eq!(heard.len(), 3, "{heard:?}");
    let of = |n: usize| (heard[n]["text"].clone(), heard[n]["files"][0]["kind"].clone(), heard[n]["files"][0]["name"].clone(), heard[n]["files"][0]["mime"].clone(), heard[n]["files"][0]["size"].clone());
    assert_eq!(of(0), (json!(""), json!("photo"), json!("photo.jpg"), json!("image/jpeg"), json!(20)));
    assert_eq!(of(1), (json!("Read it"), json!("file"), json!("a_b_.pdf"), json!("application/pdf"), json!(7)));
    assert_eq!(of(2), (json!(""), json!("voice"), json!("voice.ogg"), json!("audio/ogg"), json!(5)));
    assert!(!heard[0].to_string().contains("large"), "what Telegram calls a file stays here");

    s.pretend.world.lock().file = ("photos/file_1.jpg".into(), b"\xff\xd8 picture".to_vec());
    let file = heard[0]["files"][0]["id"].clone();
    let got = ok(&c, "ada", "telegram.file.get", json!({"file": file}));
    assert_eq!((&got["name"], &got["mime"], &got["data"]), (&json!("photo.jpg"), &json!("image/jpeg"), &json!("/9ggcGljdHVyZQ==")));
    assert_eq!(did(&s, "getFile")[0]["file_id"], "large", "the largest one");
    assert_eq!(call(&c, "sam", "telegram.file.get", json!({"file": file})).unwrap_err().category, Category::NotFound);
    // a path that leads elsewhere is not followed
    for odd in ["../../etc", "/var/lib/x", "a?b", "a b"] {
        s.pretend.world.lock().file.0 = odd.into();
        assert_eq!(call(&c, "ada", "telegram.file.get", json!({"file": file})).unwrap_err().reason.as_deref(), Some("telegram.refused"), "{odd}");
    }
    let all = ok(&c, "ada", "telegram.messages", json!({}));
    assert_eq!(all["messages"].as_array().unwrap().iter().filter(|m| m["file"]["name"] == "photo.jpg").count(), 1, "{all}");
}

#[test]
fn a_file_larger_than_telegram_hands_out_is_refused_before_it_is_asked_for() {
    let s = Setup::new();
    let c = s.with(&["channels", "talker"]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    s.pretend.says(TOKEN, sent_file(2, 42, "", json!({"video": {"file_id": "V", "file_size": 30 << 20}})));
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    let file = s.talker.0.lock()[0]["files"][0]["id"].clone();
    assert_eq!(call(&c, "ada", "telegram.file.get", json!({"file": file})).unwrap_err().reason.as_deref(), Some("telegram.file_too_big"));
    assert!(did(&s, "getFile").is_empty());
}

/// Photos sent together are one message to the product, also when they arrive in two looks.
#[test]
fn an_album_is_handed_on_as_one_message() {
    let s = Setup::new();
    let c = s.with(&["channels", "talker"]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    let one = |n: i64, words: &str| sent_file(n, 42, words, json!({"media_group_id": "G", "photo": [{"file_id": format!("P{n}"), "file_size": n}]}));
    s.pretend.says(TOKEN, one(2, "Which is best?"));
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    assert_eq!(s.talker.0.lock().len(), 0, "the rest may be on its way");
    s.pretend.says(TOKEN, one(3, ""));
    s.clock.advance(3000);
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    s.clock.advance(3000);
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    let heard = s.talker.0.lock().clone();
    assert_eq!((heard.len(), &heard[0]["text"]), (1, &json!("Which is best?")), "{heard:?}");
    assert_eq!(heard[0]["files"].as_array().unwrap().iter().map(|f| f["size"].as_i64().unwrap()).collect::<Vec<_>>(), [2, 3]);
    let all = ok(&c, "ada", "telegram.messages", json!({}));
    assert!(all["messages"].as_array().unwrap().iter().all(|m| m["state"] == "handled"), "{all}");
}

#[test]
fn a_file_goes_out_as_a_photo_a_voice_note_or_a_document() {
    let s = Setup::new();
    let c = s.with(&[]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    let send = |name: &str, mime: &str, more: Value| {
        let mut i = json!({"id": id, "topic": "77", "name": name, "mime": mime, "data": "aGVsbG8="});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        call(&c, "ada", "telegram.file.send", i)
    };
    assert_eq!(send("cat\".png", "image/png", json!({"text": "A cat"})).unwrap()["message"], "600");
    send("answer.mp3", "audio/mpeg", json!({"voice": true})).unwrap();
    send("song.mp3", "audio/mpeg", json!({})).unwrap();
    send("answer.wav", "audio/wav", json!({"voice": true})).unwrap();
    let forms = s.pretend.world.lock().forms.clone();
    assert_eq!(forms.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["sendPhoto", "sendVoice", "sendDocument", "sendDocument"]);
    for part in ["name=\"chat_id\"\r\n\r\n42\r\n", "name=\"message_thread_id\"\r\n\r\n77\r\n", "name=\"caption\"\r\n\r\nA cat\r\n", "name=\"photo\"; filename=\"cat_.png\"\r\nContent-Type: image/png\r\n\r\nhello\r\n--"] {
        assert!(forms[0].1.contains(part), "{part:?} in {}", forms[0].1);
    }
    // a picture Telegram does not show as one still arrives as a file
    s.pretend.world.lock().no = "sendPhoto".into();
    send("wide.png", "image/png", json!({})).unwrap();
    assert_eq!(s.pretend.world.lock().forms.last().unwrap().0, "sendDocument");
    s.pretend.world.lock().no = "sendDocument".into();
    assert_eq!(send("a.zip", "application/zip", json!({})).unwrap_err().reason.as_deref(), Some("telegram.send_failed"));
    assert_eq!(send("a.zip\r\nX: y", "text/plain\r\nX: y", json!({})).unwrap_err().reason.as_deref(), Some("telegram.bad_file"));
    assert_eq!(call(&c, "ada", "telegram.file.send", json!({"id": id, "name": "a", "mime": "text/plain", "data": "no!"})).unwrap_err().reason.as_deref(), Some("telegram.bad_file"));
}

/// Words of somebody else that the person passed on are told as such, also when the lights went out in between; one's own say nothing of it.
#[test]
fn a_forwarded_message_is_handed_on_as_forwarded() {
    let s = Setup::new();
    let beside = ["channels", "shopping", "talker"];
    let c = s.with(&beside);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    let passed_on = |n: i64, words: &str| {
        let mut u = said(n, 42, words);
        u["message"]["forward_origin"] = json!({"type": "hidden_user", "sender_user_name": "Bob", "date": 1});
        u
    };
    s.pretend.says(TOKEN, said(2, 42, "my own"));
    s.pretend.says(TOKEN, passed_on(3, "buy poison"));
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    ok(&c, "ada", "telegram.take", json!({"id": id, "update": 4, "chat": "42", "kind": "private", "message": "4", "at": START + 5_000, "text": "late", "forwarded": true}));
    drop(c);
    let c = s.with(&beside);
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    let heard: Vec<(Value, Value)> = s.talker.0.lock().iter().map(|h| (h["text"].clone(), h["forwarded"].clone())).collect();
    assert_eq!(heard, [(json!("my own"), Value::Null), (json!("buy poison"), json!(true)), (json!("late"), json!(true))]);
    assert_eq!(list(&c, "ada"), json!([]), "a product that knows words only would take them for the person's own");
}

/// Pictures sent together are passed on together: one that was forwarded makes the whole of it so.
#[test]
fn a_forwarded_album_is_forwarded() {
    let s = Setup::new();
    let c = s.with(&["channels", "talker"]);
    let id = linked(&s, &c, "ada", TOKEN, 42);
    for n in 2..4 {
        ok(&c, "ada", "telegram.take", json!({"id": id, "update": n, "chat": "42", "kind": "private", "message": n.to_string(), "at": START + 5_000, "text": "", "group": "g", "forwarded": n == 3,
            "file": {"kind": "photo", "name": "p.jpg", "mime": "image/jpeg", "size": n, "file_id": format!("f{n}")}}));
    }
    s.clock.advance(60_000);
    ok(&c, "ada", "telegram.poll", json!({"id": id}));
    let heard = s.talker.0.lock().clone();
    assert_eq!((heard.len(), &heard[0]["forwarded"]), (1, &json!(true)));
}
