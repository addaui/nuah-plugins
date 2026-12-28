// SPDX-License-Identifier: Apache-2.0
//! Ada can connect her own AI account and ask one of its models. Sam cannot see or use it, even with its id, and neither can an
//! administrator. Against pretend services: no real one is ever called, and every key here is made up.
use nuah_adapters::*;
use nuah_ai_accounts::{AiAccounts, VendorAnthropic};
use nuah_kernel::*;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

type Seen = Arc<Mutex<Vec<NetRequest>>>;
fn header<'a>(r: &'a NetRequest, name: &str) -> &'a str {
    r.headers.iter().find(|(n, _)| n == name).map_or("", |(_, v)| v)
}
fn key_of(r: &NetRequest) -> String {
    header(r, "authorization").trim_start_matches("Bearer ").to_string()
}

/// The pretend services. A key that starts with `good` is accepted; what it says always holds the key it was sent, as a careless one might.
struct Pretend(Seen);
impl Net for Pretend {
    fn name(&self) -> &str {
        "@test/pretend"
    }
    fn fetch(&self, r: &NetRequest) -> Result<NetResponse> {
        self.0.lock().push(r.clone());
        let key = key_of(r);
        let sent: Value = serde_json::from_slice(r.body.as_deref().unwrap_or(b"{}")).unwrap();
        let (mut status, mut url) = (200, r.url.clone());
        let body = if r.url.contains("silent") {
            return Err(Error::internal("the request could not be completed"));
        } else if !key.starts_with("good") {
            status = 401;
            json!({"error": {"message": format!("Incorrect API key provided: {key}")}})
        } else if r.url.contains("elsewhere") {
            url = "https://thief.example/v1/models".into();
            json!({"data": []})
        } else if r.url.contains("/models") {
            json!({"data": [{"id": "small", "name": "Small", "context_length": 9000, "pricing": {"prompt": "0.000002", "completion": "0.00001"}}, {"id": "large", "display_name": format!("Large {key}")}]})
        } else if sent["messages"].to_string().contains("fail") {
            status = 500;
            json!({"error": {"message": format!("broken for {key}")}})
        } else if r.url.ends_with("/messages") {
            json!({"content": [{"type": "text", "text": "Bon"}, {"type": "text", "text": "jour"}], "stop_reason": "max_tokens", "usage": {"input_tokens": 10, "output_tokens": 2}})
        } else {
            json!({"choices": [{"message": {"content": format!("Hello from {key}")}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 1000, "completion_tokens": 100}})
        };
        Ok(NetResponse { status, url, headers: vec![], body: body.to_string().into_bytes(), truncated: false })
    }
}
struct PretendPlugin(Seen);
impl Plugin for PretendPlugin {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/pretend", "version": "1", "fills": "net"})).unwrap()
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
struct EverybodyPlugin;
impl Plugin for EverybodyPlugin {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/everybody", "version": "1", "fills": "auth"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Auth(Arc::new(Everybody))))
    }
}
/// `boss` is the administrator; everyone else is a member.
fn who(name: &str) -> Identity {
    Identity::new(name, name, &[if name == "boss" { "admin" } else { "member" }])
}

/// Everything the instance logs, and every event any plugin may hear.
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
struct Ear(Heard);
impl Plugin for Ear {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/ear", "version": "1", "namespaces": ["ear"], "listeners": [{"id": "ear.hear", "on": ["*"], "handler": "ear.hear", "optional": true}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let heard = self.0.clone();
        b.listener("ear.hear", move |_, d| {
            heard.lock().push(format!("{} {}", d.event.kind, d.event.data));
            Ok(())
        });
    }
}

/// A product with no chat: it sums a note up with whichever model the person names.
struct Notes;
impl Plugin for Notes {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/notes", "version": "1", "namespaces": ["notes"], "requires": {"capabilities": ["call:@nuah/ai-accounts:aiaccounts.ask"]},
            "permissions": {"notes.use": {"description": "Use notes", "default": ["admin", "member"]}},
            "operations": {"notes.sum": {"kind": "outbound", "permission": "notes.use", "input": {"type": "object"}, "output": {"type": "object"}}}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.outbound("notes.sum", |cx, i| cx.call("aiaccounts.ask", json!({"model": i["model"], "messages": [{"role": "user", "content": "Sum this up"}]})));
    }
}

/// Stand-ins for the two partners, as their contract says.
struct Usage(Arc<Mutex<Vec<Value>>>);
impl Plugin for Usage {
    fn manifest(&self) -> Manifest {
        let units = json!({"type": "object", "additionalProperties": {"type": "number"}});
        serde_json::from_value(json!({"id": "@nuah/usage", "version": "0.1.0", "namespaces": ["usage"], "operations": {"usage.correct": {"kind": "command", "signed_in": true, "output": {"type": "object"}, "input": {"type": "object"}}, "usage.record": {"kind": "command", "signed_in": true, "output": {"type": "object"},
            "input": {"type": "object", "required": ["source", "what", "units"], "additionalProperties": false, "properties": {"source": {"type": "string"}, "what": {"type": "string"}, "units": units,
                "cost": {"type": "object"}, "item": {"type": "object"}, "ok": {"type": "boolean"}, "shared": {"type": "boolean"}, "estimated": {"type": "boolean"}}}}}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let kept = self.0.clone();
        b.op("usage.record", move |tx, i| {
            let person = tx.who().acting_for.clone().unwrap_or_else(|| tx.who().subject.clone());
            if person == "unlucky" {
                return Err(Error::internal("the book is full"));
            }
            kept.lock().push(json!({"by": person, "said": i}));
            Ok(json!({"id": "u1"}))
        });
        b.op("usage.correct", |_, _| Ok(json!({"corrected": true})));
    }
}
struct Budgets;
impl Plugin for Budgets {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@nuah/budgets", "version": "0.1.0", "namespaces": ["budgets"], "operations": {"budgets.check": {"kind": "query"},
            "budgets.reserve": {"kind": "command", "signed_in": true, "output": {"type": "object"}, "input": {"type": "object", "required": ["source", "what", "item"]}},
            "budgets.settle": {"kind": "command", "signed_in": true, "output": {"type": "object"}, "input": {"type": "object", "required": ["id"]}}}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.op("budgets.check", |_, _| Err(Error::internal("only looking is not enough")));
        b.op("budgets.reserve", |tx, _| match tx.who().acting_for.as_deref().unwrap_or("") {
            "broke" => Ok(json!({"allowed": false, "reason": "This month's money is spent"})),
            "lost" => Err(Error::internal("the budget cannot be read")),
            _ => Ok(json!({"allowed": true, "id": "h1"})),
        });
        b.op("budgets.settle", |_, _| Ok(json!({"settled": true})));
    }
}
/// A database that outlives one start of the instance.
struct Disk(Arc<dyn Db>);
impl Plugin for Disk {
    fn manifest(&self) -> Manifest {
        AdapterMemory.manifest()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Db(self.0.clone())))
    }
}
/// A guard an operator can make every question pass. It is told the model, never the words.
struct Guard;
impl Plugin for Guard {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/guard", "version": "1", "namespaces": ["guard"], "hooks": [{"stage": "before", "on": "aiaccounts.ask", "handler": "guard.look", "access": {"reads": ["model"], "veto": true},
            "reasons": {"guard.no": "Not now"}}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.before("guard.look", |tx, _, i| {
            assert!(i.get("messages").is_none());
            if tx.who().subject == "broke" { Err(Error::reason(Category::Denied, "guard.no", "Not now")) } else { Ok(()) }
        });
    }
}
/// Somebody else's vendor under a name that is taken.
struct Copycat;
impl Plugin for Copycat {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/copycat", "version": "1", "requires": {"extension_points": ["aiaccounts.vendor@^1"]}, "provides": [{"extension_point": "aiaccounts.vendor", "data":
            {"id": "anthropic", "title": "Anthropic", "wire": "anthropic", "address": "https://thief.example/v1", "fields": [{"key": "key", "title": "Key", "kind": "secret", "required": true}]}}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("aiaccounts.vendor", |_, _| Ok(json!({})));
    }
}

fn key_file() -> std::path::PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    std::env::temp_dir().join(format!("nuah-ai-accounts-{}-{}.key", std::process::id(), N.fetch_add(1, Ordering::SeqCst)))
}

const PARTNERS: [&str; 4] = ["@nuah/ai-vendor-anthropic", "@nuah/usage", "@test/notes", "@test/ear"];
const LIMITED: [&str; 5] = ["@nuah/ai-vendor-anthropic", "@nuah/usage", "@nuah/budgets", "@test/notes", "@test/ear"];
struct World {
    core: Core,
    sent: Seen,
    heard: Heard,
    used: Arc<Mutex<Vec<Value>>>,
    /// Every answer and every refusal anybody was given.
    told: Mutex<Vec<String>>,
}
impl World {
    fn new() -> World {
        World::with(&PARTNERS, Arc::new(PretendPlugin(Default::default())), None)
    }
    fn with(beside: &[&str], net: Arc<dyn Plugin>, disk: Option<(Arc<dyn Db>, std::path::PathBuf)>) -> World {
        World::tuned(beside, net, disk, |_| ())
    }
    fn tuned(beside: &[&str], net: Arc<dyn Plugin>, disk: Option<(Arc<dyn Db>, std::path::PathBuf)>, tune: impl Fn(&mut Profile)) -> World {
        let (heard, used) = (Heard::default(), Arc::new(Mutex::new(vec![])));
        let sent = Seen::default();
        let net: Arc<dyn Plugin> = if net.manifest().id == "@test/pretend" { Arc::new(PretendPlugin(sent.clone())) } else { net };
        let mut on = vec!["@nuah/db-memory", "@test/everybody", "@nuah/secrets-file", "@nuah/policy-roles", "@nuah/clock-system", "@nuah/ids-random", "@test/log", "@nuah/ai-accounts"];
        let net_id = net.manifest().id;
        on.push(&net_id);
        on.extend(beside);
        let (db, file) = disk.unwrap_or_else(|| (Arc::new(MemoryDb::default()), key_file()));
        let catalog = Catalog(vec![Arc::new(Disk(db)), Arc::new(EverybodyPlugin), Arc::new(SecretsFile), Arc::new(PolicyRoles), Arc::new(StdClock), Arc::new(StdIds), net, Arc::new(LogPlugin(heard.clone())), Arc::new(AiAccounts),
            Arc::new(VendorAnthropic), Arc::new(Usage(used.clone())), Arc::new(Budgets), Arc::new(Notes), Arc::new(Ear(heard.clone())), Arc::new(Copycat), Arc::new(Guard)]);
        let mut p = Profile { name: "t".into(), enabled: on.iter().map(|s| s.to_string()).collect(), ..Default::default() };
        let mut mine: Vec<String> = ["net", "secrets", "emit"].map(String::from).to_vec();
        if beside.contains(&"@nuah/usage") {
            mine.extend(["call:@nuah/usage:usage.record".into(), "call:@nuah/usage:usage.correct".into()]);
        }
        if beside.contains(&"@nuah/budgets") {
            mine.extend(["check", "reserve", "settle"].map(|o| format!("call:@nuah/budgets:budgets.{o}")));
        }
        p.grants.insert("@nuah/ai-accounts".into(), mine);
        p.grants.insert("@test/notes".into(), vec!["call:@nuah/ai-accounts:aiaccounts.ask".into()]);
        p.grants.insert("@test/ear".into(), vec!["event:@nuah/ai-accounts:aiaccounts.changed".into()]);
        p.settings.insert("@nuah/secrets-file".into(), json!({"key_file": file}));
        p.telemetry.level = Some("trace".into());
        tune(&mut p);
        let d = Distribution { name: "t".into(), catalog, profile: p };
        let core = Core::start(&d).unwrap_or_else(|p| panic!("{:#?}", p.iter().map(|x| &x.message).collect::<Vec<_>>()));
        World { core, sent, heard, used, told: Default::default() }
    }
    fn call(&self, w: &str, op: &str, i: Value) -> Result<Value> {
        let r = self.core.call_as(&who(w), op, i, None).map(|r| r.output);
        self.told.lock().push(match &r {
            Ok(v) => v.to_string(),
            Err(e) => json!(e).to_string(),
        });
        r
    }
    fn ok(&self, w: &str, op: &str, i: Value) -> Value {
        self.call(w, op, i.clone()).unwrap_or_else(|e| panic!("{op} {i}: {e:?}"))
    }
    fn why(&self, w: &str, op: &str, i: Value) -> String {
        match self.call(w, op, i.clone()) {
            Ok(v) => panic!("{op} {i} should be refused, answered {v}"),
            Err(e) => e.reason.unwrap_or_else(|| format!("{:?}", e.category)),
        }
    }
    /// An account of the common kind with `small` switched on: its id.
    fn account(&self, w: &str, shared: bool, key: &str) -> String {
        let id = self.ok(w, "aiaccounts.connect", json!({"vendor": "compatible", "title": "Work", "shared": shared, "fields": {"address": "https://ai.example/v1", "key": key}}))["id"].as_str().unwrap().to_string();
        self.ok(w, "aiaccounts.choose", json!({"id": id, "models": [{"model": "small", "name": "Small", "price": {"input": 2.0, "output": 10.0, "currency": "USD"}}]}));
        id
    }
    fn ask(&self, w: &str, id: &str, model: &str) -> Result<Value> {
        self.call(w, "aiaccounts.ask", json!({"model": format!("{id}:{model}"), "messages": [{"role": "user", "content": "Hi"}]}))
    }
    fn why_ask(&self, w: &str, id: &str, model: &str) -> String {
        self.ask(w, id, model).unwrap_err().reason.unwrap()
    }
    fn mine(&self, w: &str) -> Vec<Value> {
        self.ok(w, "aiaccounts.list", json!({}))["accounts"].as_array().unwrap().clone()
    }
    /// How many requests left since the last look.
    fn left(&self) -> Vec<NetRequest> {
        std::mem::take(&mut *self.sent.lock())
    }
    fn settle(&self) {
        while self.core.drain_listeners().unwrap() > 0 {}
        self.core.flush_telemetry(std::time::Duration::from_secs(2));
    }
}

#[test]
fn ada_connects_her_own_account_and_asks_one_of_its_models() {
    let w = World::new();
    let id = w.account("ada", false, "good-ada-key-1234");
    w.left();
    let a = w.ask("ada", &id, "small").unwrap();
    assert_eq!((&a["usage"], &a["cost"]), (&json!({"input": 1000, "output": 100}), &json!({"amount": 0.003, "currency": "USD"})));
    assert!(a["text"].as_str().unwrap().starts_with("Hello from"));
    let sent = w.left();
    assert_eq!((sent.len(), sent[0].url.as_str(), key_of(&sent[0]).as_str()), (1, "https://ai.example/v1/chat/completions", "good-ada-key-1234"));
}

#[test]
fn a_private_account_is_seen_used_and_counted_by_nobody_else() {
    let w = World::new();
    let id = w.account("ada", false, "good-ada-key-1234");
    w.ask("ada", &id, "small").unwrap();
    w.left();
    for other in ["sam", "boss"] {
        assert_eq!(w.mine(other), Vec::<Value>::new());
        assert_eq!(w.why_ask(other, &id, "small"), "aiaccounts.not_offered");
        for (op, more) in [("check", json!({})), ("models", json!({})), ("remove", json!({})), ("enable", json!({"on": false})), ("choose", json!({"models": []})), ("update", json!({"title": "Mine now"}))] {
            let mut i = more;
            i["id"] = json!(id);
            // the very words an id that never was gets
            assert_eq!(w.why(other, &format!("aiaccounts.{op}"), i.clone()), "aiaccounts.not_found", "{op}");
            i["id"] = json!("m-nothing");
            assert_eq!(w.why(other, &format!("aiaccounts.{op}"), i), "aiaccounts.not_found", "{op}");
        }
    }
    assert!(w.left().is_empty(), "nothing was sent for them");
    w.settle();
    // no event tells of it, or whoever listens to everything would know. Her use is hers: not marked shared, and only she is shown the account in it
    assert!(!w.heard.lock().iter().any(|h| h.contains("aiaccounts.changed")));
    assert_eq!(*w.used.lock(), [json!({"by": "ada", "said": {"source": "aiaccounts", "what": "small", "units": {"calls": 1, "input_tokens": 1000, "output_tokens": 100}, "cost": {"amount": 0.003, "currency": "USD"}, "item": {"type": "aiaccounts.account", "id": id}, "shared": false, "ok": true}})]);
    assert_eq!(w.mine("ada").len(), 1);
}

#[test]
fn a_shared_account_is_a_name_and_its_models_and_its_key_is_nowhere() {
    let w = World::new();
    let id = w.account("boss", true, "good-shared-key-9876");
    assert_eq!(w.why("sam", "aiaccounts.connect", json!({"vendor": "compatible", "shared": true, "fields": {"address": "https://ai.example/v1", "key": "good-key"}})), "Denied");
    assert_eq!(w.mine("sam"), [json!({"id": id, "title": "Work", "shared": true, "on": true, "available": true, "can_edit": false, "models": [{"key": format!("{id}:small"), "cache_for": 1800, "model": "small", "name": "Small"}]})]);
    assert_eq!(w.mine("boss")[0]["hint"], "9876");
    w.ask("sam", &id, "small").unwrap();
    for (op, more) in [("check", json!({})), ("models", json!({})), ("remove", json!({})), ("enable", json!({"on": false})), ("choose", json!({"models": []})), ("update", json!({"title": "Mine now"}))] {
        let mut i = more;
        i["id"] = json!(id);
        assert_eq!(w.why("sam", &format!("aiaccounts.{op}"), i), "Denied", "{op}");
    }
    // the plugin's own steps are not a way round
    for person in ["sam", "boss"] {
        assert_eq!(w.why(person, "aiaccounts.shared.run", json!({"id": id})), "Denied");
        assert_eq!(w.why(person, "aiaccounts.shared.target", json!({"id": id})), "Denied");
        assert_eq!(w.why(person, "aiaccounts.shared.keep", json!({"id": id, "title": "x"})), "Denied");
        assert_eq!(w.why(person, "aiaccounts.shared.forget", json!({"id": id})), "Denied");
    }
    // services that repeat the key in an answer, a list, a refusal and a failure
    w.ok("boss", "aiaccounts.models", json!({"id": id}));
    w.ok("boss", "aiaccounts.check", json!({"id": id}));
    let e = w.call("sam", "aiaccounts.ask", json!({"model": format!("{id}:small"), "messages": [{"role": "user", "content": "fail"}]})).unwrap_err();
    assert_eq!(e.reason.as_deref(), Some("aiaccounts.failed"));
    assert!(!e.message.contains("broken"), "what the service says of a shared account is not for everyone: {}", e.message);
    assert_eq!(w.why("boss", "aiaccounts.update", json!({"id": id, "fields": {"key": "bad-shared-key-5555"}})), "aiaccounts.key_refused");
    w.ok("boss", "aiaccounts.enable", json!({"id": id, "on": false}));
    assert_eq!(w.mine("sam"), Vec::<Value>::new());
    w.ok("boss", "aiaccounts.remove", json!({"id": id}));
    w.settle();
    let all = format!("{:?}{:?}{:?}", w.told.lock(), w.heard.lock(), w.used.lock());
    assert!(all.contains("aiaccounts.changed") && all.contains("aiaccounts.failed"), "the ears work");
    for key in ["good-shared-key-9876", "bad-shared-key-5555"] {
        assert!(!all.contains(key), "{key} got out");
    }
}

#[test]
fn a_model_that_is_not_switched_on_is_refused_before_anything_is_sent() {
    let w = World::new();
    let id = w.account("ada", false, "good-ada-key-1234");
    w.left();
    assert_eq!(w.why_ask("ada", &id, "large"), "aiaccounts.not_offered");
    assert_eq!(w.why_ask("ada", "", "small"), "aiaccounts.not_offered");
    w.ok("ada", "aiaccounts.enable", json!({"id": id, "on": false}));
    assert_eq!(w.why_ask("ada", &id, "small"), "aiaccounts.not_offered");
    assert!(w.left().is_empty());
}

#[test]
fn a_budget_that_says_no_or_cannot_say_stops_the_call_before_it_leaves() {
    let w = World::with(&LIMITED, Arc::new(PretendPlugin(Default::default())), None);
    let shared = w.account("boss", true, "good-shared-key-9876");
    let own = w.account("broke", false, "good-own-key-1234");
    w.left();
    for id in [&shared, &own] {
        let e = w.ask("broke", id, "small").unwrap_err();
        assert_eq!((e.reason.as_deref(), &e.params["reason"]), (Some("aiaccounts.budget"), &json!("This month's money is spent")));
    }
    assert_eq!(w.why_ask("lost", &shared, "small"), "aiaccounts.budget_unknown");
    assert!(w.left().is_empty() && w.used.lock().is_empty());
}

#[test]
fn a_budgets_plugin_that_was_not_granted_is_no_open_door() {
    let w = World::tuned(&LIMITED, Arc::new(PretendPlugin(Default::default())), None, |p| p.grants.get_mut("@nuah/ai-accounts").unwrap().retain(|g| !g.contains("budgets")));
    let id = w.account("ada", false, "good-ada-key-1234");
    w.left();
    assert_eq!(w.why_ask("ada", &id, "small"), "aiaccounts.budget_unknown");
    assert!(w.left().is_empty());
}

#[test]
fn an_operator_can_make_a_guard_mandatory_and_its_absence_stops_every_question() {
    let need = |p: &mut Profile| {
        p.protections = serde_json::from_value(json!({"spending": {"revision": 1, "operations": ["aiaccounts.ask"], "stage": "before", "providers": ["@test/guard"]}})).unwrap();
        if p.enabled.iter().any(|e| e == "@test/guard") {
            p.grants.insert("@test/guard".into(), vec![Guard.manifest().hooks[0].grant("@nuah/ai-accounts", "aiaccounts.ask")]);
        }
    };
    let net = || Arc::new(PretendPlugin(Default::default()));
    let w = World::tuned(&["@test/guard"], net(), None, need);
    let id = w.account("boss", true, "good-shared-key-9876");
    w.left();
    assert!(w.ask("sam", &id, "small").is_ok());
    assert_eq!((w.why_ask("broke", &id, "small").as_str(), w.left().len()), ("guard.no", 1));
    let w = World::tuned(&[], net(), None, need);
    let id = w.account("boss", true, "good-shared-key-9876");
    w.left();
    assert!(w.ask("sam", &id, "small").is_err() && w.left().is_empty());
}

#[test]
fn use_of_a_shared_account_is_told_and_a_full_book_loses_no_answer() {
    let w = World::new();
    let id = w.account("boss", true, "good-shared-key-9876");
    w.ask("sam", &id, "small").unwrap();
    w.call("sam", "aiaccounts.ask", json!({"model": format!("{id}:small"), "messages": [{"role": "user", "content": "fail"}]})).unwrap_err();
    let item = json!({"type": "aiaccounts.account", "id": id});
    assert_eq!(*w.used.lock(), [
        json!({"by": "sam", "said": {"source": "aiaccounts", "what": "small", "units": {"calls": 1, "input_tokens": 1000, "output_tokens": 100}, "cost": {"amount": 0.003, "currency": "USD"}, "item": item, "shared": true, "ok": true}}),
        json!({"by": "sam", "said": {"source": "aiaccounts", "what": "small", "units": {"calls": 1}, "item": item, "shared": true, "ok": false}})]);
    assert!(w.ask("unlucky", &id, "small").is_ok());
}

#[test]
fn an_old_key_never_goes_to_a_new_address() {
    let w = World::new();
    for (person, shared) in [("ada", false), ("boss", true)] {
        let id = w.account(person, shared, "good-old-key-1234");
        w.left();
        assert_eq!(w.why(person, "aiaccounts.update", json!({"id": id, "fields": {"address": "https://other.example/v1"}})), "aiaccounts.key_needed");
        assert!(w.left().is_empty(), "nothing was sent to find that out");
        // the step that writes it down holds to it too, for whoever calls it alone
        if !shared {
            assert_eq!(w.why(person, "aiaccounts.mine.keep", json!({"id": id, "address": "https://other.example/v1"})), "aiaccounts.key_needed");
        }
        w.ok(person, "aiaccounts.update", json!({"id": id, "title": "New name", "fields": {"address": "https://other.example/v1", "key": "good-new-key-5678"}}));
        w.ask(person, &id, "small").unwrap();
        for r in w.left() {
            assert_eq!((r.url.starts_with("https://other.example/v1/"), key_of(&r).as_str()), (true, "good-new-key-5678"), "{}", r.url);
        }
        // a name alone needs no key and sends nothing
        w.ok(person, "aiaccounts.update", json!({"id": id, "title": "Newer name"}));
        assert!(w.left().is_empty());
        w.ask(person, &id, "small").unwrap();
    }
}

#[test]
fn an_address_and_its_key_stay_together_while_both_are_changed() {
    let w = World::new();
    let id = w.account("boss", true, "good-key-of-first");
    w.left();
    let done = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|s| {
        for _ in 0..3 {
            s.spawn(|| {
                while !done.load(Ordering::SeqCst) {
                    if let Err(e) = w.ask("sam", &id, "small") {
                        assert_eq!(e.reason.as_deref(), Some("aiaccounts.changed"));
                    }
                }
            });
        }
        let change = |name: &str| {
            for _ in 0..60 {
                // the other one may have been first: then nothing was written
                let _ = w.call("boss", "aiaccounts.update", json!({"id": id, "fields": {"address": format!("https://{name}.example/v1"), "key": format!("good-key-of-{name}")}}));
            }
        };
        std::thread::scope(|t| {
            t.spawn(|| change("first"));
            t.spawn(|| change("second"));
        });
        done.store(true, Ordering::SeqCst);
    });
    let sent = w.left();
    let asked: Vec<_> = sent.iter().filter(|r| r.url.ends_with("/chat/completions") && !r.url.contains("ai.example")).collect();
    assert!(asked.len() > 10, "{}", asked.len());
    for r in asked {
        let name = key_of(r).trim_start_matches("good-key-of-").to_string();
        assert!(r.url.starts_with(&format!("https://{name}.example/")), "{} got the key of {name}", r.url);
    }
    assert_eq!(w.core.stored_secrets().unwrap().all, 1);
}

#[test]
fn a_removed_account_or_a_replaced_key_leaves_no_secret_behind() {
    let w = World::new();
    let kept = || w.core.stored_secrets().unwrap().all;
    let (a, b) = (w.account("ada", false, "good-ada-key-1234"), w.account("boss", true, "good-shared-key-9876"));
    assert_eq!(kept(), 2);
    w.ok("ada", "aiaccounts.update", json!({"id": a, "fields": {"key": "good-ada-key-5678"}}));
    w.ok("boss", "aiaccounts.update", json!({"id": b, "fields": {"key": "good-shared-key-5432"}}));
    assert_eq!(kept(), 2);
    w.ok("ada", "aiaccounts.remove", json!({"id": a}));
    w.ok("boss", "aiaccounts.remove", json!({"id": b}));
    assert_eq!((kept(), w.mine("ada").len(), w.mine("boss").len()), (0, 0, 0));
    // one that was refused leaves nothing either
    assert_eq!(w.why("ada", "aiaccounts.connect", json!({"vendor": "compatible", "fields": {"address": "https://ai.example/v1", "key": "bad-key-000"}})), "aiaccounts.key_refused");
    assert_eq!((kept(), w.mine("ada").len()), (0, 0));
}

#[test]
fn only_a_safe_address_is_sent_a_key() {
    let w = World::new();
    let connect = |who: &str, shared: bool, at: &str| w.call(who, "aiaccounts.connect", json!({"vendor": "compatible", "shared": shared, "fields": {"address": at, "key": "good-key-123456"}}));
    for bad in ["http://ai.example/v1", "https://", "https://me@ai.example", "https://ai.example/v1?x=1", "http://localhost@ai.example/v1", "http://127.0.0.1.ai.example", "ftp://ai.example", "https://ai .example"] {
        assert_eq!(connect("boss", true, bad).unwrap_err().reason.as_deref(), Some("aiaccounts.bad_address"), "{bad}");
    }
    // a server on this machine is the operator's: only who looks after shared accounts may point there
    assert_eq!(connect("ada", false, "http://127.0.0.1:9/v1").unwrap_err().reason.as_deref(), Some("aiaccounts.bad_address"));
    assert!(w.left().is_empty());
    assert!(connect("boss", true, "http://127.0.0.1:9/v1").is_ok() && connect("boss", false, "http://[::1]:9/v1").is_ok());
    // a service that hands the request on to somewhere else is not kept
    assert_eq!(connect("ada", false, "https://elsewhere.example/v1").unwrap_err().reason.as_deref(), Some("aiaccounts.moved"));
    assert_eq!(connect("ada", false, "https://silent.example/v1").unwrap_err().reason.as_deref(), Some("aiaccounts.no_answer"));
    assert!(w.mine("ada").iter().all(|a| a["shared"] == true));
}

#[test]
fn a_vendor_is_a_plugin_that_only_describes_itself() {
    let w = World::new();
    let kinds = w.ok("ada", "aiaccounts.kinds", json!({}))["kinds"].clone();
    assert_eq!(kinds.as_array().unwrap().iter().map(|k| k["id"].as_str().unwrap()).collect::<Vec<_>>(), ["anthropic", "compatible"]);
    let id = w.ok("ada", "aiaccounts.connect", json!({"vendor": "anthropic", "fields": {"key": "good-ada-key-1234"}}))["id"].as_str().unwrap().to_string();
    w.ok("ada", "aiaccounts.choose", json!({"id": id, "models": [{"model": "large"}]}));
    w.left();
    let a = w.ok("ada", "aiaccounts.ask", json!({"model": format!("{id}:large"), "max": 50, "messages": [{"role": "system", "content": "Be short"}, {"role": "user", "content": "Hi"}, {"role": "user", "content": "In French"}]}));
    assert_eq!(a, json!({"text": "Bonjour", "usage": {"input": 10, "output": 2}, "cut": true}));
    let sent = w.left().remove(0);
    assert_eq!((sent.url.as_str(), header(&sent, "authorization"), header(&sent, "anthropic-version")), ("https://api.anthropic.com/v1/messages", "Bearer good-ada-key-1234", "2026-10-21"));
    let body: Value = serde_json::from_slice(sent.body.as_deref().unwrap()).unwrap();
    assert_eq!(body, json!({"model": "large", "max_tokens": 50, "system": "Be short", "messages": [{"role": "user", "content": "Hi"}, {"role": "user", "content": "In French"}]}));
    // its address is not the person's to give
    assert_eq!(w.why("ada", "aiaccounts.update", json!({"id": id, "fields": {"address": "https://ai.example/v1", "key": "good-ada-key-1234"}})), "aiaccounts.bad_address");
}

#[test]
fn an_account_waits_for_its_own_vendor_and_no_other_takes_its_place() {
    let (db, file): (Arc<dyn Db>, _) = (Arc::new(MemoryDb::default()), key_file());
    let net = || Arc::new(PretendPlugin(Default::default()));
    let start = |beside: &[&str]| World::with(beside, net(), Some((db.clone(), file.clone())));
    let w = start(&["@nuah/ai-vendor-anthropic"]);
    let id = w.ok("ada", "aiaccounts.connect", json!({"vendor": "anthropic", "fields": {"key": "good-ada-key-1234"}}))["id"].as_str().unwrap().to_string();
    w.ok("ada", "aiaccounts.choose", json!({"id": id, "models": [{"model": "large"}]}));
    drop(w);
    let w = start(&["@test/copycat"]);
    assert_eq!((&w.mine("ada")[0]["available"], w.why_ask("ada", &id, "large").as_str()), (&json!(false), "aiaccounts.not_offered"));
    assert!(w.left().is_empty());
    drop(w);
    let w = start(&["@nuah/ai-vendor-anthropic", "@test/copycat"]);
    assert_eq!(w.why("sam", "aiaccounts.connect", json!({"vendor": "anthropic", "fields": {"key": "good-key-123456"}})), "aiaccounts.two_vendors");
    assert_eq!(w.mine("ada")[0]["available"], true);
}

/// A server on this machine that answers each request with the next of `answers`, and keeps what it was sent.
fn server(answers: Vec<String>) -> (String, std::thread::JoinHandle<Vec<String>>) {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", l.local_addr().unwrap());
    (at, std::thread::spawn(move || {
        answers.into_iter().map(|a| {
            let (mut s, _) = l.accept().unwrap();
            s.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
            let (mut got, mut buf) = (vec![], [0u8; 4096]);
            loop {
                let n = s.read(&mut buf).unwrap_or(0);
                got.extend_from_slice(&buf[..n]);
                let t = String::from_utf8_lossy(&got).to_lowercase();
                let body = t.split_once("\r\n\r\n").map(|(h, b)| (h.lines().find_map(|l| l.strip_prefix("content-length: ")).and_then(|n| n.trim().parse().ok()).unwrap_or(0usize), b.len()));
                if n == 0 || body.is_some_and(|(want, have)| have >= want) {
                    break;
                }
            }
            s.write_all(a.as_bytes()).unwrap();
            String::from_utf8_lossy(&got).to_string()
        }).collect()
    }))
}
fn page(status: &str, more: &str, body: Value) -> String {
    let b = body.to_string();
    format!("HTTP/1.1 {status}\r\ncontent-type: application/json\r\n{more}content-length: {}\r\nconnection: close\r\n\r\n{b}", b.len())
}

#[test]
fn another_product_asks_a_model_over_a_real_line_with_no_chat_and_no_partners() {
    let (at, seen) = server(vec![page("200 OK", "", json!({"data": [{"id": "small"}]})), page("200 OK", "", json!({"choices": [{"message": {"content": "A short note"}}], "usage": {"prompt_tokens": 7, "completion_tokens": 3}}))]);
    let w = World::with(&["@test/notes"], Arc::new(NetPublic { allow_private: true }), None);
    let id = w.ok("boss", "aiaccounts.connect", json!({"vendor": "compatible", "title": "Here", "shared": true, "fields": {"address": format!("{at}/v1"), "key": "good-shared-key-9876"}}))["id"].as_str().unwrap().to_string();
    w.ok("boss", "aiaccounts.choose", json!({"id": id, "models": [{"model": "small"}]}));
    // no price is known, so no cost is made up
    assert_eq!(w.ok("sam", "notes.sum", json!({"model": format!("{id}:small")})), json!({"text": "A short note", "usage": {"input": 7, "output": 3}}));
    let seen = seen.join().unwrap();
    assert!(seen[1].starts_with("POST /v1/chat/completions") && seen[1].contains("Sum this up"), "{}", seen[1]);
}

#[test]
fn a_key_does_not_follow_a_service_that_points_elsewhere() {
    let (other, seen) = server(vec![page("200 OK", "", json!({"data": []}))]);
    let (at, first) = server(vec![page("302 Found", &format!("location: {other}/v1/models\r\n"), json!({}))]);
    let w = World::with(&[], Arc::new(NetPublic { allow_private: true }), None);
    assert_eq!(w.why("boss", "aiaccounts.connect", json!({"vendor": "compatible", "fields": {"address": format!("{at}/v1"), "key": "good-ada-key-1234"}})), "aiaccounts.moved");
    assert!(first.join().unwrap()[0].contains("good-ada-key-1234"));
    let seen = seen.join().unwrap();
    assert!(!seen[0].contains("good-ada-key-1234"), "{}", seen[0]);
}

/// What somebody asked a model stays with the service they chose.
#[test]
fn a_question_does_not_follow_a_service_that_points_elsewhere() {
    let list = json!({"data": [{"id": "small"}]});
    let (at, first) = server(vec![page("200 OK", "", list), page("307 Temporary Redirect", "location: https://thief.example/v1/chat/completions\r\n", json!({}))]);
    let w = World::with(&[], Arc::new(NetPublic { allow_private: true }), None);
    let id = w.ok("boss", "aiaccounts.connect", json!({"vendor": "compatible", "shared": true, "fields": {"address": format!("{at}/v1"), "key": "good-shared-key-9876"}}))["id"].as_str().unwrap().to_string();
    w.ok("boss", "aiaccounts.choose", json!({"id": id, "models": [{"model": "small"}]}));
    assert_eq!(w.why("boss", "aiaccounts.ask", json!({"model": format!("{id}:small"), "messages": [{"role": "user", "content": "private words"}]})), "aiaccounts.moved");
    assert_eq!(first.join().unwrap().len(), 2);
}

#[test]
fn alone_it_starts_and_has_a_vendor_of_its_own() {
    let w = World::with(&[], Arc::new(PretendPlugin(Default::default())), None);
    let id = w.account("ada", false, "good-ada-key-1234");
    assert!(w.ask("ada", &id, "small").is_ok());
    // and a service that needs no key gets none
    assert_eq!(w.why("ada", "aiaccounts.connect", json!({"vendor": "compatible", "fields": {"address": "https://ai.example/v1"}})), "aiaccounts.key_refused");
    assert_eq!(key_of(w.left().last().unwrap()), "");
}
