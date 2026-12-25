// SPDX-License-Identifier: Apache-2.0
//! Plugins that were built apart, on the promises of each other's contracts, beside the real ones. The internet is made up.
use nuah_adapters::*;
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, Mutex,
};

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
    Identity::new(name, name, &[if name == "root" { "admin" } else { "member" }])
}

/// The services of these tests, and the addresses that were asked.
#[derive(Clone, Default)]
struct World(Arc<Mutex<Vec<String>>>);
impl Net for World {
    fn name(&self) -> &str {
        "@test/world"
    }
    fn fetch(&self, r: &NetRequest) -> Result<NetResponse> {
        self.0.lock().unwrap().push(r.url.clone());
        let body = if r.url.ends_with("/user") {
            json!({"login": "ada-on-github"})
        } else if r.url.contains("/issues") {
            json!([{"number": 1, "title": "It breaks", "state": "open", "user": {"login": "ben"}, "html_url": "https://github.com/acme/kit/issues/1", "created_at": "2026-12-01T10:00:00Z", "updated_at": "2026-12-01T10:00:00Z"}])
        } else if r.url.ends_with("/models") {
            json!({"data": [{"id": "small"}]})
        } else if r.url.contains("ai.example") {
            json!({"choices": [{"message": {"role": "assistant", "content": "Hello"}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 1_000_000, "completion_tokens": 0}})
        } else {
            panic!("nobody lives at {}", r.url)
        };
        Ok(NetResponse { status: 200, url: r.url.clone(), headers: vec![("content-type".into(), "application/json".into())], body: body.to_string().into_bytes(), truncated: false })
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
    /// The named plugins of this repository, each with every capability it may be given here.
    fn new(ids: &[&str], grants: &[(&str, &[&str])]) -> Rig {
        static N: AtomicUsize = AtomicUsize::new(0);
        let world = World::default();
        let mut all: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(Everybody), Arc::new(PolicyRoles), Arc::new(StdClock), Arc::new(StdIds), Arc::new(SecretsFile), Arc::new(world.clone())];
        for id in ids {
            all.push(registry::plugins().into_iter().find(|(_, p)| p.manifest().id == *id).unwrap_or_else(|| panic!("{id} is not in the index")).1);
        }
        let mut p = Profile { name: "t".into(), ..Default::default() };
        let key = std::env::temp_dir().join(format!("nuah-together-{}-{}.key", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        p.settings.insert("@nuah/secrets-file".into(), json!({"key_file": key}));
        for (id, g) in grants {
            p.grants.insert((*id).into(), g.iter().map(|g| g.to_string()).collect());
        }
        p.enabled = all.iter().map(|p| p.manifest().id).collect();
        Rig(Core::start(&Distribution { name: "t".into(), catalog: Catalog(all), profile: p }).unwrap_or_else(|p| panic!("{:#?}", p.iter().map(|x| &x.message).collect::<Vec<_>>())), world)
    }
    fn call(&self, w: &str, op: &str, i: Value) -> Result<Value> {
        self.0.call_as(&who(w), op, i, None).map(|r| r.output)
    }
    fn ok(&self, w: &str, op: &str, i: Value) -> Value {
        self.call(w, op, i).unwrap_or_else(|e| panic!("{op}: {e:?}"))
    }
}

#[test]
fn github_telegram_and_a_web_address_are_kinds_of_one_list() {
    let r = Rig::new(&["@nuah/connections", "@nuah/github", "@nuah/channel-telegram", "@nuah/connection-web-address"], &[
        ("@nuah/connections", &["emit", "call:@nuah/github:github.connect", "call:@nuah/github:github.check", "call:@nuah/github:github.disconnect",
            "call:@nuah/channel-telegram:telegram.connect", "call:@nuah/channel-telegram:telegram.check", "call:@nuah/channel-telegram:telegram.remove",
            "call:@nuah/connection-web-address:webaddress.connect", "call:@nuah/connection-web-address:webaddress.check", "call:@nuah/connection-web-address:webaddress.disconnect"]),
        ("@nuah/github", &["net", "secrets", "call:@nuah/connections:connections.for", "call:@nuah/connections:connections.check", "call:@nuah/connections:connections.touch"]),
        ("@nuah/channel-telegram", &["net", "secrets", "serve", "delegate", "emit"]),
        ("@nuah/connection-web-address", &["net", "secrets"]),
    ]);
    let kinds = r.ok("ada", "connections.kinds", json!({}))["kinds"].as_array().unwrap().clone();
    assert_eq!(kinds.len(), 3, "{kinds:#?}");
    assert!(kinds.iter().all(|k| k["problem"].is_null()), "{kinds:#?}");

    r.ok("ada", "connections.connect", json!({"kind": "github", "fields": {"token": "pretend-token-of-ada"}}));
    let list = r.ok("ada", "connections.list", json!({}));
    assert!(list.to_string().contains("ada-on-github") && !list.to_string().contains("pretend-token"), "{list}");
    assert!(r.ok("ada", "github.issues", json!({"repo": "acme/kit"})).to_string().contains("It breaks"));
    // it is Ada's, and leaves with her connection
    assert!(r.call("sam", "github.issues", json!({"repo": "acme/kit"})).is_err());
    let id = list["connections"][0]["id"].clone();
    r.ok("ada", "connections.disconnect", json!({"id": id}));
    assert!(r.call("ada", "github.issues", json!({"repo": "acme/kit"})).is_err());
}

#[test]
fn a_question_to_a_shared_model_is_counted_and_a_used_up_limit_stops_the_next() {
    let r = Rig::new(&["@nuah/ai-accounts", "@nuah/usage", "@nuah/budgets"], &[
        ("@nuah/ai-accounts", &["net", "secrets", "emit", "call:@nuah/usage:usage.record", "call:@nuah/usage:usage.correct", "call:@nuah/budgets:budgets.check", "call:@nuah/budgets:budgets.reserve", "call:@nuah/budgets:budgets.settle"]),
        ("@nuah/usage", &["emit"]),
        ("@nuah/budgets", &["emit", "event:@nuah/usage:usage.recorded", "call:@nuah/usage:usage.record"]),
    ]);
    let id = r.ok("root", "aiaccounts.connect", json!({"vendor": "compatible", "title": "Work", "shared": true, "fields": {"address": "https://ai.example/v1", "key": "pretend-key-123456"}}))["id"].as_str().unwrap().to_string();
    r.ok("root", "aiaccounts.choose", json!({"id": id, "models": [{"model": "small", "price": {"input": 2.0, "output": 10.0, "currency": "USD"}}]}));
    r.ok("root", "budgets.set", json!({"period": "month", "amount": 2, "currency": "USD", "stop": true}));
    let ask = || r.call("ada", "aiaccounts.ask", json!({"model": format!("{id}:small"), "messages": [{"role": "user", "content": "Hi"}], "max": 100}));
    assert_eq!(ask().unwrap()["text"], "Hello");
    let seen = |w: &str| r.ok(w, "usage.list", json!({"from": 0, "to": 9_000_000_000_000i64}))["records"].clone();
    assert_eq!((seen("ada")[0]["cost"].clone(), seen("root")[0]["person"].clone()), (json!({"amount": 2.0, "currency": "USD"}), json!("ada")), "{}", seen("root"));
    assert_eq!(seen("sam"), json!([]));

    let before = r.1 .0.lock().unwrap().len();
    assert!(ask().is_err(), "two dollars of two are spent");
    assert_eq!(r.1 .0.lock().unwrap().len(), before, "nothing left for the vendor");
}
