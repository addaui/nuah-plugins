// SPDX-License-Identifier: Apache-2.0
//! A product with nothing but what a test names, and a pretend vendor on this machine.
#![allow(dead_code)]
use nuah_adapters::*;
pub use nuah_kernel::*;
pub use serde_json::{json, Value};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

pub const KEY: &str = "pretend-key-9f3a";

/// What the vendor was sent: the first line, the headers, the body.
pub type Asked = Arc<Mutex<Vec<(String, String, Vec<u8>)>>>;

pub struct Vendor {
    pub url: String,
    pub asked: Asked,
}

impl Vendor {
    /// Answers everything the same way.
    pub fn new(status: u16, kind: &str, body: &[u8]) -> Vendor {
        Vendor::with_header(status, kind, body, "")
    }
    /// Says it has moved to `to`.
    pub fn moved(status: u16, to: &str) -> Vendor {
        Vendor::with_header(status, "text/plain", b"", &format!("Location: {to}\r\n"))
    }
    fn with_header(status: u16, kind: &str, body: &[u8], more: &str) -> Vendor {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", l.local_addr().unwrap());
        let asked = Asked::default();
        let (seen, body) = (asked.clone(), body.to_vec());
        let head = format!("HTTP/1.1 {status} X\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n{more}\r\n", body.len());
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let (mut got, mut buf) = (vec![], [0u8; 65536]);
                let end = loop {
                    let n = s.read(&mut buf).unwrap_or(0);
                    got.extend_from_slice(&buf[..n]);
                    if let Some(p) = got.windows(4).position(|w| w == b"\r\n\r\n") {
                        break p;
                    }
                    if n == 0 {
                        break got.len();
                    }
                };
                let head_in = String::from_utf8_lossy(&got[..end]).to_string();
                let size = head_in.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|n| n.trim().parse::<usize>().unwrap())).unwrap_or(0);
                while got.len() < end + 4 + size {
                    let n = s.read(&mut buf).unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    got.extend_from_slice(&buf[..n]);
                }
                let (first, rest) = head_in.split_once("\r\n").unwrap_or((&head_in, ""));
                seen.lock().unwrap().push((first.into(), rest.into(), got.get(end + 4..).unwrap_or_default().to_vec()));
                let _ = s.write_all(head.as_bytes());
                let _ = s.write_all(&body);
            }
        });
        Vendor { url, asked }
    }
    pub fn times(&self) -> usize {
        self.asked.lock().unwrap().len()
    }
    pub fn last(&self) -> (String, String, Vec<u8>) {
        self.asked.lock().unwrap().last().cloned().expect("the vendor was asked")
    }
}

/// The key as an administrator writes it: the host it was given for, then the key.
pub fn key_of(url: &str) -> String {
    let host = url.split("//").nth(1).unwrap_or(url).split('/').next().unwrap_or("");
    format!("{host} {KEY}")
}

/// Settings for an address on this machine.
pub fn set_up(url: &str, more: Value) -> Value {
    let mut s = json!({"base_url": url, "model": "m-1", "api_key": key_of(url)});
    s.as_object_mut().unwrap().extend(more.as_object().cloned().unwrap_or_default());
    s
}

/// A stand-in for `@nuah/usage`: writes down what it is told, in a list the test holds.
#[derive(Clone, Default)]
pub struct Usage(pub Arc<Mutex<Vec<(String, Value)>>>);
impl Plugin for Usage {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@nuah/usage", "version": "0.1.0", "namespaces": ["usage"],
            "operations": {"usage.record": {"kind": "command", "signed_in": true, "input": {"type": "object", "required": ["source", "what", "units"], "additionalProperties": false, "properties": {"source": {"type": "string"}, "what": {"type": "string"}, "units": {"type": "object"},
                "cost": {"type": "object"}, "estimated": {"type": "boolean"}, "item": {"type": "object", "required": ["type", "id"]}, "ok": {"type": "boolean"}, "shared": {"type": "boolean"}}}, "output": {"type": "object"}}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let kept = self.0.clone();
        b.op("usage.record", move |tx, i| {
            kept.lock().unwrap().push((tx.who().acting_for.clone().unwrap_or_else(|| tx.who().subject.clone()), i));
            Ok(json!({"id": "u1"}))
        });
    }
}

/// A stand-in for `@nuah/budgets`. The word is what it says; `broken` fails.
pub struct Budgets(pub &'static str, pub &'static str);
impl Plugin for Budgets {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@nuah/budgets", "version": self.1, "namespaces": ["budgets"],
            "operations": {"budgets.check": {"kind": "query", "output": {"type": "object"}}, "budgets.settle": {"kind": "command", "signed_in": true, "output": {"type": "object"}},
                "budgets.reserve": {"kind": "command", "signed_in": true, "input": {"type": "object", "required": ["source", "what"]}, "output": {"type": "object", "required": ["allowed"]}}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let word = self.0;
        b.op("budgets.check", |_, _| Err(Error::internal("only looking is not enough")));
        b.op("budgets.settle", |_, _| Ok(json!({"settled": true})));
        b.op("budgets.reserve", move |_, _| match word {
            "broken" => Err(Error::internal("no disk")),
            "allowed" => Ok(json!({"allowed": true, "id": "h1"})),
            why => Ok(json!({"allowed": false, "reason": why})),
        });
    }
}

/// The product: these plugins and the few a Core cannot do without. Every grant a plugin asks for is given.
pub fn start(plugins: Vec<Arc<dyn Plugin>>, settings: &[(&str, Value)]) -> Core {
    start_without(plugins, settings, &[])
}
pub fn start_without(plugins: Vec<Arc<dyn Plugin>>, settings: &[(&str, Value)], ungranted: &[&str]) -> Core {
    let mut all: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyRoles), Arc::new(StdClock), Arc::new(StdIds), Arc::new(NetPublic { allow_private: true })];
    all.extend(plugins);
    let manifests: Vec<Manifest> = all.iter().map(|p| p.manifest()).collect();
    let mut p = Profile { name: "t".into(), enabled: manifests.iter().map(|m| m.id.clone()).collect(), ..Default::default() };
    for m in &manifests {
        let grants: Vec<String> = asks(m, manifests.iter()).into_iter().map(|a| a.grant).filter(|g| !ungranted.contains(&g.as_str())).collect();
        if !grants.is_empty() {
            p.grants.insert(m.id.clone(), grants);
        }
    }
    for (id, s) in settings {
        p.settings.insert(id.to_string(), s.clone());
    }
    Core::start(&Distribution { name: "t".into(), catalog: Catalog(all), profile: p }).unwrap_or_else(|p| panic!("{:#?}", p.iter().map(|x| &x.message).collect::<Vec<_>>()))
}
pub fn call(c: &Core, who: &str, op: &str, i: Value) -> Result<Value> {
    c.call_as(&Identity::new(who, who, &["member"]), op, i, None).map(|r| r.output)
}
pub fn reason(r: Result<Value>) -> String {
    let e = r.expect_err("it should be refused");
    let said = serde_json::to_string(&e).unwrap();
    assert!(!said.contains(KEY) && !said.contains("127.0.0.1"), "the key and the address stay in: {said}");
    e.reason.unwrap_or(e.key)
}

/// Hears everything the instance writes in its log.
#[derive(Clone, Default)]
pub struct Diary(pub Arc<Mutex<Vec<String>>>);
impl LogAdapter for Diary {
    fn name(&self) -> &str {
        "@test/diary"
    }
    fn min_level(&self) -> Level {
        Level::Debug
    }
    fn record(&self, r: &Record) {
        self.0.lock().unwrap().push(format!("{r:?}"));
    }
}
impl Plugin for Diary {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/diary", "version": "1", "fills": "log"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Log(Arc::new(self.clone()))))
    }
}
