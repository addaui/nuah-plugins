// SPDX-License-Identifier: Apache-2.0
//! Ada asks the web and gets links from the providers her administrator chose. Vic, who may not search, gets nothing, and nobody can send a
//! provider anything around the checks. Against a stand-in network and made-up providers; no AI is near.
use nuah_adapters::*;
use nuah_kernel::*;
use nuah_websearch::{looks_like_secret, plain, provider_plugins, WebSearch};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const KEY: &str = "tvly-made-up-key-0001";

type Log<T> = Arc<Mutex<Vec<T>>>;

/// Answers by a piece of the address; what it was sent is kept.
#[derive(Clone, Default)]
struct Web {
    sent: Log<NetRequest>,
    says: Log<(&'static str, u16, &'static str, String)>,
}
impl Net for Web {
    fn name(&self) -> &str {
        "stand-in"
    }
    fn fetch(&self, r: &NetRequest) -> Result<NetResponse> {
        self.sent.lock().unwrap().push(r.clone());
        let asked = format!("{} {}", r.url, String::from_utf8_lossy(r.body.as_deref().unwrap_or_default()));
        let says = self.says.lock().unwrap();
        let Some((_, status, kind, body)) = says.iter().find(|s| s.0.split(' ').all(|part| asked.contains(part))) else {
            return Err(Error::internal(format!("refused while holding {:?}", r.headers)));
        };
        let headers = vec![("content-type".into(), kind.to_string()), ("mcp-session-id".into(), "s-1".into())];
        Ok(NetResponse { status: *status, url: r.url.clone(), headers, body: body.clone().into_bytes(), truncated: false })
    }
}
impl Plugin for Web {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/web", "version": "1", "fills": "net"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Net(Arc::new(self.clone()))))
    }
}

/// A provider somebody else wrote.
#[derive(Clone)]
struct Made {
    name: &'static str,
    id: &'static str,
    answer: fn() -> Result<Value>,
    asked: Log<String>,
}
fn made(name: &'static str, answer: fn() -> Result<Value>) -> Made {
    Made { name, id: name, answer, asked: Default::default() }
}
impl Plugin for Made {
    fn manifest(&self) -> Manifest {
        let find = format!("{}.find", self.name);
        serde_json::from_value(json!({"id": format!("@test/{}", self.name), "version": "1", "namespaces": [self.name], "requires": {"extension_points": ["websearch.provider@^1"]},
            "provides": [{"extension_point": "websearch.provider", "operations": [find], "data": {"id": self.id, "title": self.name.to_uppercase(), "needs_key": false, "op": find}}],
            "operations": {find: {"kind": "outbound", "permission": "websearch.provide"}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("websearch.provider", |_, _| Ok(json!({})));
        let me = self.clone();
        b.outbound(&format!("{}.find", self.name), move |_, i| {
            me.asked.lock().unwrap().push(format!("{} {}", i["q"].as_str().unwrap(), i["limit"]));
            (me.answer)()
        });
    }
}
fn good() -> Result<Value> {
    Ok(json!({"items": [{"title": "Tea", "url": "https://tea.example/a", "snippet": "All about tea"}]}))
}
fn broken() -> Result<Value> {
    Err(Error::reason(Category::Internal, "x.key_refused", "the key tvly-made-up-key-0001 is wrong"))
}
fn empty() -> Result<Value> {
    Ok(json!({"items": []}))
}

/// Stand-ins for the usage log and the budgets.
#[derive(Clone)]
struct Purse {
    noted: Log<Value>,
    allows: Option<bool>,
}
struct Usage(Purse);
impl Plugin for Usage {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@nuah/usage", "version": "0.1.0", "namespaces": ["usage"], "operations": {"usage.record": {"kind": "command", "signed_in": true}}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let p = self.0.clone();
        b.op("usage.record", move |tx, mut i| {
            i["who"] = json!(tx.who().acting_for.clone().unwrap_or_else(|| tx.who().subject.clone()));
            p.noted.lock().unwrap().push(i);
            Ok(json!({"id": "1"}))
        });
    }
}
struct Budgets(Purse);
impl Plugin for Budgets {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@nuah/budgets", "version": "0.1.0", "namespaces": ["budgets"], "operations": {"budgets.check": {"kind": "query"}, "budgets.reserve": {"kind": "command", "signed_in": true}, "budgets.settle": {"kind": "command", "signed_in": true}}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let p = self.0.clone();
        b.op("budgets.check", |_, _| Err(Error::internal("only looking is not enough")));
        let noted = p.noted.clone();
        b.op("budgets.settle", move |tx, i| {
            let mut n = i["use"].clone();
            (n["source"], n["what"], n["who"]) = (json!("websearch"), i["id"].clone(), json!(tx.who().acting_for));
            noted.lock().unwrap().push(n);
            Ok(json!({"settled": true}))
        });
        b.op("budgets.reserve", move |_, i| {
            assert_eq!((&i["source"], &i["cost"]["amount"]), (&json!("websearch"), &json!(0.008)), "only the paid one needs the limits");
            p.allows.map(|a| json!({"allowed": a, "id": i["what"]})).ok_or_else(|| Error::internal("the budgets are broken"))
        });
    }
}

struct Rig {
    core: Core,
    web: Web,
}
fn rig(more: Vec<Arc<dyn Plugin>>, settings: Value) -> Rig {
    let web = Web::default();
    Rig { web: web.clone(), ..rig_on(Arc::new(web), more, settings) }
}
fn rig_on(net: Arc<dyn Plugin>, more: Vec<Arc<dyn Plugin>>, settings: Value) -> Rig {
    let mut plugins: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(PolicyRoles), Arc::new(AuthLocal), Arc::new(StdClock), Arc::new(StdIds), Arc::new(SecretsFile), net, Arc::new(WebSearch)];
    plugins.extend(more);
    let manifests: Vec<Manifest> = plugins.iter().map(|p| p.manifest()).collect();
    let mut p = Profile { name: "test".into(), enabled: manifests.iter().map(|m| m.id.clone()).collect(), ..Default::default() };
    for m in &manifests {
        // what an operator who agrees to everything grants
        p.grants.insert(m.id.clone(), nuah_kernel::asks(m, manifests.iter()).into_iter().map(|a| a.grant).collect());
    }
    static N: AtomicUsize = AtomicUsize::new(0);
    let file = std::env::temp_dir().join(format!("websearch-{}-{}.key", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    p.settings.insert("@nuah/secrets-file".into(), json!({"key_file": file}));
    p.settings.insert("@nuah/websearch".into(), settings);
    let core = Core::start(&Distribution { name: "test".into(), catalog: Catalog(plugins), profile: p }).unwrap_or_else(|e| panic!("{e:#?}"));
    Rig { core, web: Web::default() }
}
fn with(more: &[&Made]) -> Rig {
    rig(more.iter().map(|m| Arc::new((*m).clone()) as Arc<dyn Plugin>).collect(), json!({}))
}
impl Rig {
    fn call(&self, who: &str, op: &str, i: Value) -> Result<Value> {
        let role = match who {
            "root" => "admin",
            "vic" => "viewer",
            _ => "member",
        };
        self.core.call_as(&Identity::new(who, who, &[role]), op, i, None).map(|r| r.output)
    }
    fn order(&self, ids: &[&str]) {
        self.call("root", "websearch.order", json!({"ids": ids})).unwrap();
    }
    fn find(&self, q: &str) -> Result<Value> {
        self.call("ada", "websearch.find", json!({"q": q}))
    }
    fn says(&self, at: &'static str, status: u16, kind: &'static str, body: impl ToString) {
        self.web.says.lock().unwrap().push((at, status, kind, body.to_string()));
    }
}

#[test]
fn ada_asks_the_web_and_gets_links_with_no_ai_installed() {
    let one = made("one", good);
    let r = with(&[&one]);
    r.order(&["one"]);
    let a = r.find("  green tea ").unwrap();
    assert_eq!(a, json!({"items": [{"title": "Tea", "url": "https://tea.example/a", "snippet": "All about tea"}], "provider": "one", "tried": []}));
    assert_eq!(*one.asked.lock().unwrap(), ["green tea 5"]);
}

#[test]
fn vic_may_not_search_and_nobody_asks_a_provider_around_the_checks() {
    let one = made("one", good);
    let r = with(&[&one]);
    r.order(&["one"]);
    assert_eq!(r.call("vic", "websearch.find", json!({"q": "tea"})).unwrap_err().category, Category::Denied);
    for who in ["ada", "root"] {
        assert_eq!(r.call(who, "one.find", json!({"q": "password=x", "limit": 5})).unwrap_err().category, Category::Denied);
    }
    assert!(one.asked.lock().unwrap().is_empty());
}

#[test]
fn a_provider_nobody_chose_is_sent_nothing() {
    let one = made("one", good);
    let r = with(&[&one]);
    assert_eq!(r.find("tea").unwrap_err().reason.as_deref(), Some("websearch.not_set_up"));
    assert!(one.asked.lock().unwrap().is_empty());
    let alone = with(&[]);
    assert_eq!(alone.find("tea").unwrap_err().reason.as_deref(), Some("websearch.not_set_up"));
    assert_eq!(alone.call("ada", "websearch.providers", json!({})).unwrap(), json!({"items": []}));
}

#[test]
fn the_next_one_answers_when_the_first_fails_and_the_answer_says_who_was_asked() {
    let (bad, one, off) = (made("bad", broken), made("one", good), made("off", good));
    let r = with(&[&bad, &one, &off]);
    r.order(&["bad", "one"]);
    let a = r.find("tea").unwrap();
    assert_eq!((&a["provider"], &a["tried"]), (&json!("one"), &json!([{"id": "bad", "title": "BAD", "reason": "key_refused"}])));
    assert!(off.asked.lock().unwrap().is_empty(), "left off the list");
    // Ada can see beforehand where her question may go
    let list = r.call("ada", "websearch.providers", json!({})).unwrap();
    let on: Vec<_> = list["items"].as_array().unwrap().iter().filter(|p| p["on"] == true).map(|p| p["id"].as_str().unwrap()).collect();
    assert_eq!(on, ["bad", "one"]);
}

#[test]
fn when_all_fail_there_is_one_clear_reason_without_the_key() {
    let (bad, junk) = (made("bad", broken), made("junk", || Ok(json!({"items": "tvly-made-up-key-0001"}))));
    let r = with(&[&bad, &junk]);
    r.order(&["bad", "junk"]);
    let e = r.find("tea").unwrap_err();
    assert_eq!(e.message, "No search provider answered. BAD: it refused the key. JUNK: its answer was not understood.");
    assert_ne!(e.category, Category::Internal, "the web Face hides the words of an internal error");
    assert!(!serde_json::to_string(&e).unwrap().contains(KEY));
}

#[test]
fn nothing_found_is_an_answer_and_the_next_one_is_only_offered() {
    let (none, one) = (made("none", empty), made("one", good));
    let r = with(&[&none, &one]);
    r.order(&["none", "one"]);
    assert_eq!(r.find("tea").unwrap(), json!({"items": [], "provider": "none", "tried": [], "next": {"id": "one", "title": "ONE"}}));
    assert!(one.asked.lock().unwrap().is_empty(), "nothing is sent to the next one without the person's word");
}

#[test]
fn after_a_failure_the_next_is_asked_and_its_nothing_ends_the_search() {
    let (bad, none, one) = (made("bad", broken), made("none", empty), made("one", good));
    let r = with(&[&bad, &none, &one]);
    r.order(&["bad", "none", "one"]);
    let a = r.find("tea").unwrap();
    assert_eq!(a, json!({"items": [], "provider": "none", "tried": [{"id": "bad", "title": "BAD", "reason": "key_refused"}], "next": {"id": "one", "title": "ONE"}}));
    assert!(one.asked.lock().unwrap().is_empty());
}

#[test]
fn the_last_one_finding_nothing_offers_nobody() {
    let (bad, none) = (made("bad", broken), made("none", empty));
    let r = with(&[&bad, &none]);
    r.order(&["bad", "none"]);
    assert_eq!(r.find("tea").unwrap()["next"], Value::Null);
    assert!(r.find("tea").unwrap().as_object().unwrap().contains_key("next"));
}

#[test]
fn one_that_could_not_be_asked_is_not_offered() {
    let none = made("none", empty);
    let mut more = provider_plugins();
    more.push(Arc::new(none));
    let r = rig(more, json!({}));
    // no key for tavily
    r.order(&["none", "tavily", "exa"]);
    assert_eq!(r.find("tea").unwrap()["next"], json!({"id": "exa", "title": "Exa (free server)"}));
}

#[test]
fn the_person_names_the_one_to_ask_and_only_that_one_gets_the_words() {
    let (none, one, two) = (made("none", empty), made("one", good), made("two", good));
    let r = with(&[&none, &one, &two]);
    r.order(&["none", "one", "two"]);
    let a = r.call("ada", "websearch.find", json!({"q": "tea", "provider": "one"})).unwrap();
    assert_eq!((&a["provider"], &a["tried"], a.get("next")), (&json!("one"), &json!([]), None));
    assert!(none.asked.lock().unwrap().is_empty() && two.asked.lock().unwrap().is_empty());
    assert_eq!(r.call("ada", "websearch.find", json!({"q": "tea", "provider": "none"})).unwrap()["next"]["id"], "one");
    assert_eq!(one.asked.lock().unwrap().len(), 1);
    // the checks of any search still apply
    assert_eq!(r.call("vic", "websearch.find", json!({"q": "tea", "provider": "one"})).unwrap_err().category, Category::Denied);
    let e = r.call("ada", "websearch.find", json!({"q": "password=hunter2", "provider": "one"})).unwrap_err();
    assert_eq!(e.reason.as_deref(), Some("websearch.secret"));
    assert_eq!(one.asked.lock().unwrap().len(), 1);
}

#[test]
fn a_chosen_one_that_fails_is_not_replaced_by_another() {
    let (bad, one) = (made("bad", broken), made("one", good));
    let r = with(&[&bad, &one]);
    r.order(&["bad", "one"]);
    let e = r.call("ada", "websearch.find", json!({"q": "tea", "provider": "bad"})).unwrap_err();
    assert_eq!(e.reason.as_deref(), Some("websearch.all_failed"));
    assert_eq!(e.params["tried"], json!([{"id": "bad", "title": "BAD", "reason": "key_refused"}]));
    assert!(one.asked.lock().unwrap().is_empty());
}

#[test]
fn a_provider_that_is_not_on_the_list_cannot_be_named() {
    let (one, off) = (made("one", good), made("off", good));
    let r = with(&[&one, &off]);
    r.order(&["one"]);
    for id in ["off", "nobody"] {
        let e = r.call("ada", "websearch.find", json!({"q": "tea", "provider": id})).unwrap_err();
        assert_eq!(e.reason.as_deref(), Some("websearch.not_listed"), "{id}");
    }
    assert!(one.asked.lock().unwrap().is_empty() && off.asked.lock().unwrap().is_empty());
}

#[test]
fn an_answer_with_no_readable_page_is_a_failure_and_never_nothing() {
    let junk = made("junk", || Ok(json!({"items": ["text", {"url": 5}, {"url": "javascript:alert(1)"}]})));
    let one = made("one", good);
    let r = with(&[&junk, &one]);
    r.order(&["junk", "one"]);
    let a = r.find("tea").unwrap();
    assert_eq!((&a["provider"], &a["tried"][0]["reason"]), (&json!("one"), &json!("bad_answer")));
}

#[test]
fn each_company_says_nothing_found_in_its_own_way_and_anything_else_is_a_failure() {
    let hello = json!({"jsonrpc": "2.0", "id": 1, "result": {}});
    let told = |text: &str| json!({"jsonrpc": "2.0", "id": 2, "result": {"content": [{"type": "text", "text": text}]}});
    let none = json!({"results": []}).to_string();
    for (id, at, body, nothing) in [
        ("tavily", "api.tavily.com", json!({"results": []}), true),
        ("tavily", "api.tavily.com", json!({}), false),
        ("brave", "api.search.brave.com", json!({"type": "search"}), true),
        ("brave", "api.search.brave.com", json!({}), false),
        ("exa", "mcp.exa.ai web_search_exa", told("No search results found. Please try a different query."), true),
        ("exa", "mcp.exa.ai web_search_exa", told("Something went wrong on our side"), false),
        ("exa", "mcp.exa.ai web_search_exa", json!({"jsonrpc": "2.0", "id": 2, "result": {}}), false),
        ("parallel", "mcp.parallel.ai web_search", told(&none), true),
        ("parallel", "mcp.parallel.ai web_search", told("Something went wrong"), false),
    ] {
        let r = rig(provider_plugins(), json!({}));
        for k in ["tavily", "brave"] {
            r.call("root", "websearch.key", json!({"id": k, "key": KEY})).unwrap();
        }
        r.says(at, 200, "application/json", &body);
        for mcp in ["mcp.exa.ai \"initialize\"", "mcp.parallel.ai \"initialize\""] {
            r.says(mcp, 200, "application/json", &hello);
        }
        for mcp in ["mcp.exa.ai notifications/initialized", "mcp.parallel.ai notifications/initialized"] {
            r.says(mcp, 202, "", "");
        }
        r.order(&[id]);
        match r.find("tea") {
            Ok(a) => assert!(nothing && a["items"] == json!([]), "{id} {body}"),
            Err(e) => assert!(!nothing && e.params["tried"][0]["reason"] == "bad_answer", "{id} {body} {e:?}"),
        }
    }
}

#[test]
fn the_second_company_is_sent_nothing_when_the_first_finds_nothing() {
    let r = rig(provider_plugins(), json!({}));
    r.call("root", "websearch.key", json!({"id": "tavily", "key": KEY})).unwrap();
    r.says("api.tavily.com", 200, "application/json", json!({"results": []}));
    r.order(&["tavily", "exa"]);
    assert_eq!(r.find("tea").unwrap()["next"]["id"], "exa");
    let sent = r.web.sent.lock().unwrap();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].url.contains("api.tavily.com"));
}

#[test]
fn slow_providers_do_not_add_up_without_end() {
    fn slow() -> Result<Value> {
        std::thread::sleep(std::time::Duration::from_millis(1100));
        broken()
    }
    let (tired, one) = (made("tired", slow), made("one", good));
    let r = rig(vec![Arc::new(tired), Arc::new(one.clone())], json!({"seconds": 1}));
    r.order(&["tired", "one"]);
    let e = r.find("tea").unwrap_err();
    assert_eq!(e.params["tried"][1]["reason"], "no_time");
    assert!(one.asked.lock().unwrap().is_empty());
}

#[test]
fn only_an_administrator_changes_the_order_the_keys_and_tests() {
    let one = made("one", good);
    let mut more = provider_plugins();
    more.push(Arc::new(one));
    let r = rig(more, json!({}));
    r.order(&["one"]);
    for who in ["ada", "vic"] {
        for (op, i) in [("websearch.order", json!({"ids": []})), ("websearch.key", json!({"id": "tavily", "key": KEY})), ("websearch.test", json!({"id": "one"}))] {
            assert_eq!(r.call(who, op, i).unwrap_err().category, Category::Denied, "{who} {op}");
        }
    }
    assert_eq!(r.call("root", "websearch-tavily.key", json!({"key": KEY})).unwrap_err().category, Category::Denied);
    let list = r.call("ada", "websearch.providers", json!({})).unwrap();
    assert_eq!((&list["items"][0]["id"], &list["items"][0]["on"]), (&json!("one"), &json!(true)));
    let tavily = list["items"].as_array().unwrap().iter().find(|p| p["id"] == "tavily").unwrap();
    assert_eq!(tavily["ready"], false);
    assert_eq!(r.call("root", "websearch.order", json!({"ids": ["nobody"]})).unwrap_err().reason.as_deref(), Some("websearch.unknown_provider"));
    assert_eq!(r.call("root", "websearch.key", json!({"id": "exa", "key": KEY})).unwrap_err().reason.as_deref(), Some("websearch.no_key_needed"));
    assert_eq!(r.call("root", "websearch.test", json!({"id": "one"})).unwrap(), json!({"ok": true, "count": 1}));
}

#[test]
fn another_plugin_that_takes_the_same_id_is_not_asked_in_its_place() {
    let (one, mut twin) = (made("one", good), made("twin", good));
    twin.id = "one";
    let r = with(&[&one, &twin]);
    assert_eq!(r.call("root", "websearch.order", json!({"ids": ["one"]})).unwrap_err().reason.as_deref(), Some("websearch.same_id"));
    assert!(twin.asked.lock().unwrap().is_empty());

    // chosen while it was alone, then replaced by the twin in the same data
    let dir = std::env::temp_dir().join(format!("websearch-twin-{}.db", std::process::id()));
    let start = |m: &Made| {
        let plugins: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterSqlite), Arc::new(PolicyRoles), Arc::new(AuthLocal), Arc::new(StdClock), Arc::new(StdIds), Arc::new(WebSearch), Arc::new(m.clone())];
        let ms: Vec<Manifest> = plugins.iter().map(|p| p.manifest()).collect();
        let mut p = Profile { name: "test".into(), enabled: ms.iter().map(|m| m.id.clone()).collect(), ..Default::default() };
        for m in &ms {
            p.grants.insert(m.id.clone(), nuah_kernel::asks(m, ms.iter()).into_iter().map(|a| a.grant).collect());
        }
        p.settings.insert("@nuah/db-sqlite".into(), json!({"path": dir}));
        Rig { core: Core::start(&Distribution { name: "test".into(), catalog: Catalog(plugins), profile: p }).unwrap_or_else(|e| panic!("{e:#?}")), web: Web::default() }
    };
    start(&one).order(&["one"]);
    let r = start(&twin);
    let e = r.find("tea").unwrap_err();
    assert_eq!(e.params["tried"][0]["reason"], "gone");
    let e = r.call("ada", "websearch.find", json!({"q": "tea", "provider": "one"})).unwrap_err();
    assert_eq!(e.reason.as_deref(), Some("websearch.not_listed"));
    assert!(twin.asked.lock().unwrap().is_empty());
    let _ = std::fs::remove_file(dir);
}

#[test]
fn a_key_pasted_into_the_question_does_not_leave_and_is_not_repeated() {
    let one = made("one", good);
    let r = with(&[&one]);
    r.order(&["one"]);
    for secret in ["my key is sk-or-v1-abcdef1234567890", "ghp_abcdefghijklmnopqrstuvwxyz0123456789", "AKIAIOSFODNN7EXAMPLE", "xoxb-1234567890-abcdef", "password=hunter2", "Authorization: Bearer abcdefghijklmnopqrstuvwxyz",
        "-----BEGIN RSA PRIVATE KEY----- MIIE", "d41d8cd98f00b204e9800998ecf8427e", "why fails key:sk-or-v1-abcdef1234567890", "OPENAI_KEY=\"sk-abcdef1234567890\"", "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2lnbmF0dXJl", KEY]
    {
        let e = r.find(secret).unwrap_err();
        assert_eq!(e.reason.as_deref(), Some("websearch.secret"), "{secret}");
        assert!(!serde_json::to_string(&e).unwrap().contains(secret));
    }
    assert!(one.asked.lock().unwrap().is_empty());
    for fine in ["What is the risk-free rate today?", "task-based apps for students", "best sk-1 licence price", "how do I reset my password", "what does a bearer token do", "supercalifragilisticexpialidocious", "https://doc.rust-lang.org/std/primitive.str.html", "طقس عمّان غدًا"] {
        assert!(!looks_like_secret(fine), "{fine}");
        r.find(fine).unwrap();
    }
    assert!(r.find(&"é".repeat(500)).is_ok());
    assert!(r.find(&"é".repeat(501)).is_err());
    assert!(r.find("   ").is_err());
}

#[test]
fn dangerous_addresses_are_dropped_and_markup_is_made_plain() {
    fn nasty() -> Result<Value> {
        let page = |t: &str, u: &str, s: &str| json!({"title": t, "url": u, "snippet": s});
        Ok(json!({"items": [
            page("Bad", "javascript:alert(1)", ""), page("Bad", " JavaScript:alert(1)", ""), page("Bad", "data:text/html,x", ""), page("Bad", "https://bank.example@evil.example/", ""), page("Bad", "", ""), json!("text"), json!({"url": 5}),
            page("<b>Green</b> &amp; <<b>script>black", "https://a.example/\"><script>", "one\n two\u{202e}<img src=x onerror=alert(1)>"),
            page("", "https://b.example/x", "5 < 6 &lt;script&gt;alert(1)&lt;/script&gt;"),
            page("Again", "https://b.example/x", ""),
            page(&"t".repeat(900), "http://c.example/", &"s".repeat(900)),
            page("4", "https://d.example/", ""), page("5", "https://e.example/", ""), page("6", "https://f.example/", "")]}))
    }
    let r = with(&[&made("nasty", nasty)]);
    r.order(&["nasty"]);
    let items = r.find("tea").unwrap()["items"].as_array().unwrap().clone();
    assert_eq!(items.len(), 5);
    assert_eq!(items[0], json!({"title": "Green & script>black", "url": "https://a.example/%22%3E%3Cscript%3E", "snippet": "one two"}));
    assert_eq!(items[1], json!({"title": "b.example", "url": "https://b.example/x", "snippet": "5 < 6 alert(1)"}));
    assert_eq!((items[2]["title"].as_str().unwrap().len(), items[2]["snippet"].as_str().unwrap().len()), (200, 400));
    assert_eq!(plain("a <b", 9), "a b");
    assert_eq!(r.call("ada", "websearch.find", json!({"q": "tea", "limit": 2})).unwrap()["items"].as_array().unwrap().len(), 2);
}

#[test]
fn a_key_is_kept_sealed_works_for_everybody_and_can_be_taken_away() {
    let r = rig(provider_plugins(), json!({}));
    r.says("api.tavily.com", 200, "application/json", json!({"results": [{"title": "A page", "url": "https://a.example/x", "content": " first  line\n second "}]}));
    r.order(&["tavily"]);
    assert_eq!(r.find("tea").unwrap_err().params["tried"][0]["reason"], "no_key");
    assert!(r.web.sent.lock().unwrap().is_empty());
    assert_eq!(r.call("root", "websearch.key", json!({"id": "tavily", "key": KEY})).unwrap(), json!({}));
    let a = r.find("tea").unwrap();
    assert_eq!(a["items"][0], json!({"title": "A page", "url": "https://a.example/x", "snippet": "first line second"}));
    {
        let sent = r.web.sent.lock().unwrap();
        assert!(sent[0].headers.contains(&("authorization".into(), format!("Bearer {KEY}"))));
        let body: Value = serde_json::from_slice(sent[0].body.as_ref().unwrap()).unwrap();
        assert_eq!((&body["query"], &body["max_results"]), (&json!("tea"), &json!(5)));
    }
    let shown = format!("{a}{}", r.call("root", "websearch.providers", json!({})).unwrap());
    assert!(!shown.contains(KEY) && !shown.contains("0001"));
    // a key that would break out of its header is not kept, and not repeated
    let e = r.call("root", "websearch.key", json!({"id": "tavily", "key": "abcdefgh\r\nx: y"})).unwrap_err();
    assert_eq!(e.reason.as_deref(), Some("websearch.key_not_kept"));
    r.call("root", "websearch.key", json!({"id": "tavily", "key": null})).unwrap();
    assert_eq!(r.find("tea").unwrap_err().params["tried"][0]["reason"], "no_key");
}

#[test]
fn each_provider_is_asked_as_its_documentation_says_and_read_right() {
    let r = rig(provider_plugins(), json!({}));
    r.call("root", "websearch.key", json!({"id": "brave", "key": "made-up-brave"})).unwrap();
    r.says("api.search.brave.com", 200, "application/json", json!({"web": {"results": [{"title": "B", "url": "https://b.example/p", "description": "<strong>said</strong>"}]}}));
    let hello = json!({"jsonrpc": "2.0", "id": 1, "result": {}});
    let exa = "Title: Rust 1.100 | Blog\nURL: https://blog.example/a\nPublished: 2026-11-27\nHighlights:\nA point release.\n\nURL: in the text\n---\nTitle: Releases\nURL: https://git.example/r\nHighlights:\nRust\n---\nTitle: No address\nHighlights:\nignored\n";
    for at in ["mcp.exa.ai \"initialize\"", "mcp.parallel.ai \"initialize\""] {
        r.says(at, 200, "text/event-stream", format!("event: message\ndata: {hello}\n\n"));
    }
    for at in ["mcp.exa.ai notifications/initialized", "mcp.parallel.ai notifications/initialized"] {
        r.says(at, 202, "", "");
    }
    r.says("mcp.exa.ai web_search_exa", 200, "text/event-stream", format!("data: {}\n", json!({"jsonrpc": "2.0", "id": 2, "result": {"content": [{"type": "text", "text": exa}]}})));
    r.says("mcp.parallel.ai web_search", 200, "application/json", json!({"jsonrpc": "2.0", "id": 2, "result": {"content": [{"type": "text", "text": json!({"results": [{"url": "https://p.example/", "title": "P", "excerpts": ["first", "second"]}]}).to_string()}]}}));
    let ask = |id: &str| {
        r.order(&[id]);
        r.find("tea & milk").unwrap()["items"].clone()
    };
    assert_eq!(ask("brave"), json!([{"title": "B", "url": "https://b.example/p", "snippet": "said"}]));
    assert_eq!(ask("exa"), json!([{"title": "Rust 1.100 | Blog", "url": "https://blog.example/a", "snippet": "A point release. URL: in the text"}, {"title": "Releases", "url": "https://git.example/r", "snippet": "Rust"}]));
    assert_eq!(ask("parallel"), json!([{"title": "P", "url": "https://p.example/", "snippet": "first second"}]));
    let sent = r.web.sent.lock().unwrap();
    assert_eq!(sent[0].url, "https://api.search.brave.com/res/v1/web/search?q=tea+%26+milk&count=5");
    assert!(sent[0].headers.contains(&("x-subscription-token".into(), "made-up-brave".into())));
    assert!(sent[3].headers.contains(&("mcp-session-id".into(), "s-1".into())), "the session goes on");
}

#[test]
fn what_a_service_refuses_is_told_in_our_words() {
    for (status, body, reason) in [(401, "", "key_refused"), (429, "", "rate_limited"), (422, "", "bad_answer"), (503, "", "unreachable"), (200, "<html>", "bad_answer"), (200, "{}", "bad_answer"), (0, "", "unreachable")] {
        let r = rig(provider_plugins(), json!({}));
        r.call("root", "websearch.key", json!({"id": "tavily", "key": KEY})).unwrap();
        if status > 0 {
            r.says("api.tavily.com", status, "", body);
        }
        assert_eq!(r.call("root", "websearch.test", json!({"id": "tavily"})).unwrap(), json!({"ok": false, "count": 0, "reason": reason}), "{status} {body}");
        r.order(&["tavily"]);
        assert!(!serde_json::to_string(&r.find("tea").unwrap_err()).unwrap().contains(KEY));
    }
}

/// A server on this machine that keeps what it is sent. `answer` is given the request and says the whole reply.
fn server(answer: impl Fn(&str) -> String + Send + 'static) -> (String, Log<String>) {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", l.local_addr().unwrap());
    let got: Log<String> = Default::default();
    let log = got.clone();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let (mut s, mut asked, mut buf) = (s.unwrap(), String::new(), [0u8; 4096]);
            while !asked.contains("\r\n\r\n") {
                match s.read(&mut buf) {
                    Ok(n) if n > 0 => asked.push_str(&String::from_utf8_lossy(&buf[..n])),
                    _ => break,
                }
            }
            let said = answer(&asked);
            // written down first: whoever has the answer may look at once
            log.lock().unwrap().push(asked);
            let _ = s.write_all(said.as_bytes());
        }
    });
    (at, got)
}
/// The real network Adapter, with one company's address standing for a server on this machine.
struct Detour {
    company: &'static str,
    server: String,
}
struct DetourNet(Arc<dyn Net>, &'static str, String);
impl Net for DetourNet {
    fn name(&self) -> &str {
        "detour"
    }
    fn fetch(&self, r: &NetRequest) -> Result<NetResponse> {
        let mut to = r.clone();
        to.url = r.url.replace(self.1, &self.2);
        let mut a = self.0.fetch(&to)?;
        a.url = a.url.replace(&self.2, self.1);
        Ok(a)
    }
}
impl Plugin for Detour {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/web", "version": "1", "fills": "net"})).unwrap()
    }
    fn fill(&self, s: &Value) -> Result<Option<PortImpl>> {
        let Some(PortImpl::Net(real)) = (NetPublic { allow_private: true }).fill(s)? else { panic!("no net") };
        Ok(Some(PortImpl::Net(Arc::new(DetourNet(real, self.company, self.server.clone())))))
    }
}

#[test]
fn a_key_does_not_follow_a_redirect_to_a_second_server() {
    for (id, company) in [("brave", "https://api.search.brave.com"), ("tavily", "https://api.tavily.com")] {
        let found = json!({"web": {"results": []}, "results": []}).to_string();
        let (second, got) = server(move |_| format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{found}", found.len()));
        let (first, asked) = server(move |_| format!("HTTP/1.1 302 Found\r\nlocation: {second}/elsewhere\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"));
        let r = rig_on(Arc::new(Detour { company, server: first }), provider_plugins(), json!({}));
        r.call("root", "websearch.key", json!({"id": id, "key": KEY})).unwrap();
        r.order(&[id]);
        assert_eq!(r.find("tea").unwrap_err().params["tried"][0]["reason"], "moved", "{id}");
        assert!(!asked.lock().unwrap().is_empty());
        assert!(got.lock().unwrap().is_empty(), "{id}: neither the key nor the question went on");
    }
}

fn purse(allows: Option<bool>) -> (Purse, Rig) {
    let p = Purse { noted: Default::default(), allows };
    let mut more = provider_plugins();
    more.push(Arc::new(Usage(p.clone())));
    more.push(Arc::new(Budgets(p.clone())));
    let r = rig(more, json!({}));
    r.call("root", "websearch.key", json!({"id": "tavily", "key": KEY})).unwrap();
    r.says("api.tavily.com", 200, "", json!({"results": [{"title": "A", "url": "https://a.example/", "content": ""}]}));
    r.order(&["tavily", "exa"]);
    (p, r)
}

#[test]
fn a_search_is_told_to_the_usage_log_as_the_person_who_asked() {
    let (p, r) = purse(Some(true));
    r.find("tea").unwrap();
    assert_eq!(*p.noted.lock().unwrap(), [json!({"source": "websearch", "what": "tavily", "units": {"searches": 1}, "cost": {"amount": 0.008, "currency": "USD"}, "shared": true, "ok": true, "who": "ada"})]);
}

#[test]
fn what_a_search_cost_is_told_when_the_provider_told_it() {
    fn told() -> Result<Value> {
        let mut a = good()?;
        a["cost"] = json!({"amount": 0.0075, "currency": "USD"});
        Ok(a)
    }
    fn nothing() -> Result<Value> {
        Ok(json!({"items": [], "cost": {"amount": 0.007, "currency": "USD"}}))
    }
    fn unreadable() -> Result<Value> {
        Ok(json!({"items": [{"title": "x"}], "cost": {"amount": 0.006, "currency": "USD"}}))
    }
    // what no cost can be is left out; the pages were paid for and still come
    fn odd() -> Result<Value> {
        let mut a = good()?;
        a["cost"] = json!({"amount": -1, "currency": "a lot", "note": "x"});
        Ok(a)
    }
    let all = [made("told", told), made("silent", good), made("nothing", nothing), made("unreadable", unreadable), made("odd", odd)];
    let r = with(&all.iter().collect::<Vec<_>>());
    let usd = |n: f64| json!({"amount": n, "currency": "USD"});
    let test = |id: &str| r.call("root", "websearch.test", json!({"id": id})).unwrap();
    for (id, cost) in [("told", Some(usd(0.0075))), ("silent", None), ("nothing", Some(usd(0.007))), ("odd", None)] {
        r.order(&[id]);
        assert_eq!((r.find("tea").unwrap().get("cost"), test(id).get("cost")), (cost.as_ref(), cost.as_ref()), "{id}");
    }
    // one that was paid for and was no use says so where it is named, and is not added to the one that answered
    r.order(&["unreadable", "told"]);
    let a = r.find("tea").unwrap();
    assert_eq!((&a["cost"], &a["tried"]), (&usd(0.0075), &json!([{"id": "unreadable", "title": "UNREADABLE", "reason": "bad_answer", "cost": usd(0.006)}])));
    assert_eq!(test("unreadable"), json!({"ok": false, "count": 0, "reason": "bad_answer", "cost": usd(0.006)}));
}

#[test]
fn a_budget_stops_the_paid_ones_only() {
    let (p, r) = purse(Some(false));
    let e = r.find("tea").unwrap_err();
    assert_eq!(e.params["tried"], json!([{"id": "tavily", "title": "Tavily", "reason": "budget"}, {"id": "exa", "title": "Exa (free server)", "reason": "unreachable", "used": "1"}]));
    assert!(r.web.sent.lock().unwrap().iter().all(|s| s.url.contains("exa")), "the paid one was sent nothing");
    let noted = p.noted.lock().unwrap();
    assert_eq!((noted.len(), &noted[0]["ok"], &noted[0]["shared"]), (1, &json!(false), &json!(false)));
}

#[test]
fn a_budget_refuses_the_chosen_one_and_nothing_is_sent_to_anybody() {
    let (_, r) = purse(Some(false));
    let e = r.call("ada", "websearch.find", json!({"q": "tea", "provider": "tavily"})).unwrap_err();
    assert_eq!(e.params["tried"], json!([{"id": "tavily", "title": "Tavily", "reason": "budget"}]));
    assert!(r.web.sent.lock().unwrap().is_empty());
}

#[test]
fn a_search_stopped_by_unchecked_limits_still_names_who_was_asked() {
    let (_, r) = purse(None);
    r.order(&["exa", "tavily"]);
    let e = r.find("tea").unwrap_err();
    assert_eq!(e.reason.as_deref(), Some("websearch.budget_unknown"));
    assert_eq!(e.params["tried"], json!([{"id": "exa", "title": "Exa (free server)", "reason": "unreachable", "used": "1"}]));
}

#[test]
fn limits_that_cannot_be_checked_stop_the_search() {
    let (p, r) = purse(None);
    assert_eq!(r.find("tea").unwrap_err().reason.as_deref(), Some("websearch.budget_unknown"));
    assert!(r.web.sent.lock().unwrap().is_empty() && p.noted.lock().unwrap().is_empty());
}

#[test]
fn the_declarations_are_complete() {
    let mut all = provider_plugins();
    all.push(Arc::new(WebSearch));
    for p in all {
        let m = p.manifest();
        assert_eq!(nuah_kernel::review(&m), Vec::<String>::new(), "{}", m.id);
    }
}
