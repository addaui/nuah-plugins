// SPDX-License-Identifier: Apache-2.0
//! A web address as a connection: it is asked once before it is kept, its key goes only to it and only over https, and it works with the
//! list of connections or without it.
use nuah_adapters::*;
use nuah_connection_web_address::WebAddress;
use nuah_connections::Connections;
use nuah_kernel::*;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

const KEY: &str = "s3cret-key-of-ada";

/// A stand-in network: `status` is what every address answers, 0 when none does.
#[derive(Clone, Default)]
struct Web(Arc<Mutex<(u16, Vec<NetRequest>)>>);
impl Net for Web {
    fn name(&self) -> &str {
        "web"
    }
    fn fetch(&self, r: &NetRequest) -> Result<NetResponse> {
        let mut w = self.0.lock().unwrap();
        w.1.push(r.clone());
        match w.0 {
            0 => Err(Error::internal(format!("no route to {}", r.url))),
            status => Ok(NetResponse { status, url: r.url.clone(), headers: vec![], body: vec![], truncated: false }),
        }
    }
}
struct WebPlugin(Web);
impl Plugin for WebPlugin {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/web", "version": "1", "fills": "net"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Net(Arc::new(self.0.clone()))))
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
    Identity::new(name, name, &["member"])
}

struct World(Core, Web);
impl World {
    fn new(list: bool, real_net: bool) -> World {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let web = Web::default();
        web.0.lock().unwrap().0 = 200;
        let net = if real_net { "@nuah/net-public" } else { "@test/web" };
        let mut on = vec!["@nuah/db-memory", "@test/everybody", "@nuah/policy-roles", "@nuah/clock-system", "@nuah/ids-random", "@nuah/secrets-file", net, "@nuah/connection-web-address"];
        if list {
            on.push("@nuah/connections");
        }
        let catalog = Catalog(vec![Arc::new(AdapterMemory), Arc::new(EverybodyPlugin), Arc::new(PolicyRoles), Arc::new(StdClock), Arc::new(StdIds), Arc::new(SecretsFile), Arc::new(WebPlugin(web.clone())),
            Arc::new(NetPublic { allow_private: true }), Arc::new(Connections), Arc::new(WebAddress)]);
        let mut p = Profile { name: "t".into(), enabled: on.iter().map(|s| s.to_string()).collect(), ..Default::default() };
        let key = std::env::temp_dir().join(format!("nuah-web-address-{}-{}.key", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        p.settings.insert("@nuah/secrets-file".into(), json!({"key_file": key}));
        p.grants.insert("@nuah/connection-web-address".into(), vec!["net".into(), "secrets".into()]);
        if list {
            let mut g = vec!["emit".to_string()];
            g.extend(["connect", "check", "disconnect"].map(|o| format!("call:@nuah/connection-web-address:webaddress.{o}")));
            p.grants.insert("@nuah/connections".into(), g);
        }
        World(Core::start(&Distribution { name: "t".into(), catalog, profile: p }).unwrap_or_else(|p| panic!("{:#?}", p.iter().map(|x| &x.message).collect::<Vec<_>>())), web)
    }
    fn call(&self, w: &str, op: &str, i: Value) -> Result<Value> {
        self.0.call_as(&who(w), op, i, None).map(|r| r.output)
    }
    fn ok(&self, w: &str, op: &str, i: Value) -> Value {
        self.call(w, op, i.clone()).unwrap_or_else(|e| panic!("{op} {i}: {e:?}"))
    }
    fn connect(&self, address: &str, key: &str) -> Result<Value> {
        self.call("ada", "connections.connect", json!({"kind": "web-address", "fields": {"address": address, "key": key}})).map(|v| v["connection"].clone())
    }
    fn answers(&self, status: u16) {
        self.1 .0.lock().unwrap().0 = status;
    }
    fn asked(&self) -> Vec<NetRequest> {
        std::mem::take(&mut self.1 .0.lock().unwrap().1)
    }
    fn secrets(&self) -> u64 {
        self.0.stored_secrets().unwrap().all
    }
}

#[test]
fn ada_connects_an_address_that_answers_and_its_key_goes_only_there() {
    let w = World::new(true, false);
    let c = w.connect("https://api.example.com/v1?team=7", KEY).unwrap();
    assert_eq!((&c["status"], &c["account"], &c["title"]["en"]), (&json!("active"), &json!("api.example.com/v1"), &json!("Web address")));
    let asked = w.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!((asked[0].method.as_str(), asked[0].url.as_str()), ("GET", "https://api.example.com/v1?team=7"));
    assert!(asked[0].headers.contains(&("authorization".into(), format!("Bearer {KEY}"))));
    assert_eq!(w.secrets(), 1);
    assert!(!w.ok("ada", "connections.list", json!({})).to_string().contains(KEY));
    w.ok("ada", "connections.disconnect", json!({"id": c["id"]}));
    assert_eq!(w.secrets(), 0);
    assert_eq!(w.call("ada", "webaddress.check", json!({"id": c["id"]})).unwrap_err().category, Category::NotFound);
}

#[test]
fn an_address_that_refuses_or_is_not_safe_is_not_kept() {
    let w = World::new(true, false);
    for (address, key) in [("ftp://example.com", ""), ("example.com", ""), ("https://", ""), ("https://ada:pw@example.com", ""), ("https://exa mple.com", ""), ("http://example.com", KEY)] {
        let e = w.connect(address, key).unwrap_err();
        assert_eq!(e.reason.as_deref(), Some("webaddress.bad_address"), "{address}");
    }
    assert!(w.asked().is_empty(), "nobody was asked, and no key was sent in the clear");
    for status in [401, 404, 500, 0] {
        w.answers(status);
        let e = w.connect("https://api.example.com/hidden-path", KEY).unwrap_err();
        assert_eq!(e.reason.as_deref(), Some(if status == 0 { "webaddress.away" } else { "webaddress.refused" }));
        assert!(!format!("{e:?}").contains(KEY) && !format!("{e:?}").contains("hidden-path"), "{e:?}");
    }
    assert_eq!((w.ok("ada", "connections.list", json!({})), w.secrets()), (json!({"connections": []}), 0));
}

#[test]
fn a_check_follows_the_address() {
    let w = World::new(true, false);
    let id = w.connect("https://api.example.com", KEY).unwrap()["id"].clone();
    let state = |status| {
        w.answers(status);
        w.ok("ada", "connections.check", json!({"id": id}))["connection"]["status"].clone()
    };
    assert_eq!([state(401), state(500), state(0), state(200)], [json!("needs_key"), json!("error"), json!("error"), json!("active")]);
    assert_eq!(w.secrets(), 1);
}

#[test]
fn sam_cannot_use_or_forget_adas_address() {
    let w = World::new(true, false);
    let id = w.connect("https://api.example.com", KEY).unwrap()["id"].clone();
    w.asked();
    for op in ["webaddress.check", "webaddress.disconnect", "webaddress.get"] {
        assert_eq!(w.call("sam", op, json!({"id": id})).unwrap_err().category, Category::NotFound, "{op}");
    }
    assert!(w.asked().is_empty());
    assert_eq!(w.secrets(), 1);
}

#[test]
fn it_works_without_the_list_of_connections() {
    let w = World::new(false, false);
    assert_eq!(w.ok("ada", "webaddress.connect", json!({"id": "home", "fields": {"address": "https://api.example.com", "key": KEY}}))["account"], "api.example.com");
    assert_eq!(w.ok("ada", "webaddress.check", json!({"id": "home"}))["status"], "active");
    // an id that is taken is not written over
    assert!(w.call("ada", "webaddress.connect", json!({"id": "home", "fields": {"address": "https://other.example.com"}})).is_err());
    w.ok("ada", "webaddress.disconnect", json!({"id": "home"}));
    assert_eq!(w.secrets(), 0);
}

#[test]
fn a_real_request_reaches_a_server_on_this_machine() {
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let at = server.local_addr().unwrap();
    let said = std::thread::spawn(move || {
        let (mut s, _) = server.accept().unwrap();
        let mut buf = [0u8; 2048];
        let n = s.read(&mut buf).unwrap();
        s.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\nok").unwrap();
        String::from_utf8_lossy(&buf[..n]).to_string()
    });
    let w = World::new(true, true);
    assert_eq!(w.connect(&format!("http://{at}/here"), "").unwrap()["status"], "active");
    assert!(said.join().unwrap().starts_with("GET /here "));
}
