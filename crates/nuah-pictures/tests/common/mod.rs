// SPDX-License-Identifier: Apache-2.0
//! A small product to try pictures in: a pretend maker, a pretend web, and stand-ins for usage and budgets.
#![allow(dead_code)]
use base64::{engine::general_purpose::STANDARD, Engine};
use nuah_adapters::*;
use nuah_files::{Files, FilesDb};
use nuah_kernel::*;
use nuah_pictures::{PictureStudio, Pictures, PicturesVendor};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];

pub fn b64(b: &[u8]) -> String {
    STANDARD.encode(b)
}
/// A picture that can be told from another by its last byte.
pub fn png(n: u8) -> Vec<u8> {
    [PNG, &[n]].concat()
}
pub fn picture(n: u8) -> Value {
    json!({"mime": "image/png", "data": b64(&png(n))})
}
pub fn who(n: &str) -> Identity {
    Identity::new(n, n, &["member"])
}
pub fn why(r: Result<Value>) -> String {
    let e = r.expect_err("refused");
    e.reason.unwrap_or(e.key)
}

/// What the pretend maker was asked, and what it says next: an answer, or an error. Nothing prepared: one picture.
#[derive(Clone, Default)]
pub struct Maker {
    pub asked: Arc<Mutex<Vec<Value>>>,
    pub says: Arc<Mutex<Option<Result<Value>>>>,
    /// How often it was asked for its models.
    pub listed: Arc<Mutex<usize>>,
    /// Its models, when they are not the usual one.
    pub models: Arc<Mutex<Option<Value>>>,
    /// What a picture costs, when it is not four cents.
    pub cost: Arc<Mutex<Option<f64>>>,
    /// What it let through and nobody used yet: the pass, for whom, and on which terms.
    pub passes: Arc<Mutex<Vec<(String, String, Value)>>>,
}
/// What a pass is for, read off an order.
pub fn terms(i: &Value) -> Value {
    let mut t = json!({"model": i["model"], "count": i["count"], "from": i["from"].as_array().map_or(0, |f| f.len()), "mask": i["mask"].is_object(), "marks": i["marks"].is_object()});
    for k in ["size", "options"] {
        if !i[k].is_null() {
            t[k] = i[k].clone();
        }
    }
    t
}
impl Maker {
    pub fn calls(&self) -> usize {
        self.asked.lock().unwrap().len()
    }
    pub fn next(&self, r: Result<Value>) {
        *self.says.lock().unwrap() = Some(r);
    }
}
impl Plugin for Maker {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/maker", "version": "1.0.0", "namespaces": ["fake"],
            "requires": {"extension_points": ["pictures.maker@^1"]},
            "permissions": {"fake.use": {"default": ["member"]}, "fake.pass": {"default": ["plugin:@nuah/pictures"]}},
            "provides": [{"extension_point": "pictures.maker", "operations": ["fake.models", "fake.make", "fake.pass"],
                "data": {"id": "fake", "title": {"en": "Pretend"}, "models_op": "fake.models", "make_op": "fake.make", "pass_op": "fake.pass"}}],
            "operations": {"fake.pass": {"kind": "command", "permission": "fake.pass", "input": {"type": "object"}, "output": {"type": "object"}},
                "fake.models": {"kind": "outbound", "permission": "fake.use", "input": {"type": "object"}, "output": {"type": "object"}},
                "fake.make": {"kind": "outbound", "permission": "fake.use", "input": {"type": "object"}, "output": {"type": "object"}}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("pictures.maker", |_, _| Ok(json!({})));
        let listed = self.listed.clone();
        let models = self.models.clone();
        let passes = self.passes.clone();
        b.op("fake.pass", move |tx, i| {
            let pass = tx.new_id();
            passes.lock().unwrap().push((pass.clone(), tx.who().acting_for.clone().unwrap(), i));
            Ok(json!({"pass": pass}))
        });
        b.outbound("fake.models", move |_, _| {
            *listed.lock().unwrap() += 1;
            if let Some(m) = models.lock().unwrap().clone() {
                return Ok(json!({"models": m}));
            }
            Ok(json!({"models": [{"id": "lab/one", "name": "One", "sizes": ["1024x1024"], "max_count": 4, "max_from": 2}]}))
        });
        let me = self.clone();
        b.outbound("fake.make", move |cx, mut i| {
            let pass = i.as_object_mut().unwrap().remove("pass").unwrap_or_default();
            let mut open = me.passes.lock().unwrap();
            let n = open.iter().position(|p| p.0 == pass && p.1 == cx.who().subject && p.2 == terms(&i)).ok_or_else(|| Error::denied("no pass").with_params(json!({"charged": false})))?;
            open.remove(n);
            drop(open);
            me.asked.lock().unwrap().push(i);
            me.says.lock().unwrap().take().unwrap_or_else(|| Ok(json!({"pictures": [picture(1)], "cost": {"amount": me.cost.lock().unwrap().unwrap_or(0.04), "currency": "USD"}})))
        });
    }
}

/// The two plugins that count and limit, as far as the contract says.
#[derive(Clone, Default)]
pub struct Usage(pub Arc<Mutex<Vec<Value>>>);
impl Plugin for Usage {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@nuah/usage", "version": "0.1.0", "namespaces": ["usage"], 
            "operations": {"usage.record": {"kind": "command", "signed_in": true, "input": {"type": "object", "required": ["source", "what", "units"]}, "output": {"type": "object"}}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let l = self.0.clone();
        b.op("usage.record", move |tx, mut i| {
            // whose it is, also when a plugin writes it down for them
            i["by"] = json!(tx.who().acting_for.clone().unwrap_or_else(|| tx.who().subject.clone()));
            l.lock().unwrap().push(i);
            Ok(json!({"id": "u"}))
        });
    }
}
/// `Some(false)` says no, `None` cannot tell.
#[derive(Clone)]
pub struct Budgets(pub Arc<Mutex<Option<bool>>>);
impl Plugin for Budgets {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@nuah/budgets", "version": "0.1.0", "namespaces": ["budgets"], 
            "operations": {"budgets.check": {"kind": "query", "signed_in": true, "output": {"type": "object"}}, "budgets.settle": {"kind": "command", "signed_in": true, "output": {"type": "object"}},
                "budgets.reserve": {"kind": "command", "signed_in": true, "input": {"type": "object", "required": ["source", "what"]}, "output": {"type": "object"}}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let s = self.0.clone();
        // a look never says no here, so it is keeping money aside that has to
        let l = self.0.clone();
        b.op("budgets.check", move |_, _| l.lock().unwrap().map(|_| json!({"allowed": true})).ok_or_else(|| Error::internal("broken")));
        b.op("budgets.settle", |_, _| Ok(json!({"settled": true})));
        b.op("budgets.reserve", move |_, _| match *s.lock().unwrap() {
            Some(true) => Ok(json!({"allowed": true, "id": "h"})),
            Some(false) => Ok(json!({"allowed": false, "reason": "this month is spent"})),
            None => Err(Error::internal("broken")),
        });
    }
}

/// A page that shows a file and keeps it.
pub struct Pages;
impl Plugin for Pages {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/pages", "version": "1.0.0", "namespaces": ["pages"], "permissions": {"pages.use": {"default": ["member"]}},
            "data": {"schema": {"version": 1, "collections": {"pages.items": {"type": "object", "per_subject": true, "x-refs": "complete",
                "properties": {"picture": {"type": "string", "x-ref": {"to": "files.files", "as": "retains"}}}}}}},
            "operations": {"pages.show": {"kind": "command", "permission": "pages.use", "input": {"type": "object"}, "output": {"type": "object"}},
                "pages.drop": {"kind": "command", "permission": "pages.use", "input": {"type": "object"}, "output": {"type": "object"}}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.op("pages.show", |tx, i| Ok(json!({"id": tx.create("pages.items", json!({"picture": i["file"]}))?.id})));
        b.op("pages.drop", |tx, i| Ok(json!({"gone": tx.delete("pages.items", i["id"].as_str().unwrap())?})));
    }
}

/// An administrator's view of the storage.
pub struct Keeper;
impl Plugin for Keeper {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/keeper", "version": "1.0.0", "namespaces": ["keeper"], "requires": {"capabilities": ["storage"]},
            "permissions": {"keeper.use": {"default": ["admin"]}},
            "operations": {"keeper.plan": {"kind": "command", "permission": "keeper.use", "input": {"type": "object"}, "output": {"type": "object"}}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.op("keeper.plan", |tx, i| Ok(json!(tx.storage()?.plan(serde_json::from_value(i).unwrap())?)));
    }
}

/// A web of made-up answers. An address nobody made up goes through the real guard only when that guard refuses it by itself.
#[derive(Clone, Default)]
pub struct Web {
    pub pages: Arc<Mutex<HashMap<String, NetResponse>>>,
    pub seen: Arc<Mutex<Vec<NetRequest>>>,
}
impl Web {
    pub fn put(&self, url: &str, status: u16, body: Vec<u8>) {
        self.moved(url, url, status, body);
    }
    /// Asked at one address, answered from another.
    pub fn moved(&self, url: &str, end: &str, status: u16, body: Vec<u8>) {
        let r = NetResponse { status, url: end.into(), headers: vec![], body, truncated: false };
        self.pages.lock().unwrap().insert(url.into(), r);
    }
    pub fn urls(&self) -> Vec<String> {
        self.seen.lock().unwrap().iter().map(|r| r.url.clone()).collect()
    }
}
impl Net for Web {
    fn name(&self) -> &str {
        "@test/web"
    }
    fn fetch(&self, r: &NetRequest) -> Result<NetResponse> {
        self.seen.lock().unwrap().push(r.clone());
        if let Some(p) = self.pages.lock().unwrap().get(&r.url) {
            let mut p = p.clone();
            p.truncated = p.body.len() > r.max_bytes;
            p.body.truncate(r.max_bytes);
            return Ok(p);
        }
        if r.url.starts_with("https://10.") {
            let Some(PortImpl::Net(real)) = NetPublic::default().fill(&Value::Null)? else { unreachable!() };
            return real.fetch(r);
        }
        Err(Error::new(Category::Unsupported, "net.unavailable", "The request could not be completed"))
    }
}
impl Plugin for Web {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/web", "version": "1.0.0", "fills": "net"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Net(Arc::new(self.clone()))))
    }
}

pub struct World {
    pub core: Core,
    pub clock: Arc<FixedClock>,
}
impl World {
    /// A product of these plugins beside the platform's own, each granted what it asks for.
    pub fn of(plugins: Vec<Arc<dyn Plugin>>, settings: &[(&str, Value)]) -> World {
        World::with(plugins, settings, &[])
    }
    /// The same, where the operator gave a permission to one role.
    pub fn with(plugins: Vec<Arc<dyn Plugin>>, settings: &[(&str, Value)], permissions: &[(&str, &str)]) -> World {
        let clock = FixedClock::at(1_800_000_000_000);
        let mut all: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyRoles), Arc::new(TestClock(clock.clone())), Arc::new(StdIds)];
        all.extend(plugins);
        let manifests: Vec<Manifest> = all.iter().map(|p| p.manifest()).collect();
        let mut p = Profile { name: "t".into(), enabled: manifests.iter().map(|m| m.id.clone()).collect(), ..Default::default() };
        for m in &manifests {
            let grants: Vec<String> = asks(m, manifests.iter()).into_iter().map(|a| a.grant).collect();
            if !grants.is_empty() {
                p.grants.insert(m.id.clone(), grants);
            }
        }
        for (id, s) in settings {
            p.settings.insert(id.to_string(), s.clone());
        }
        for (permission, role) in permissions {
            p.permissions.insert(permission.to_string(), vec![role.to_string()]);
        }
        let core = Core::start(&Distribution { name: "t".into(), catalog: Catalog(all), profile: p }).unwrap_or_else(|p| panic!("{:#?}", p.iter().map(|x| &x.message).collect::<Vec<_>>()));
        World { core, clock }
    }
    /// Pictures from the pretend maker, kept in the studio.
    pub fn studio(maker: &Maker, more: Vec<Arc<dyn Plugin>>) -> World {
        World::studio_with(maker, more, &[])
    }
    pub fn studio_with(maker: &Maker, more: Vec<Arc<dyn Plugin>>, settings: &[(&str, Value)]) -> World {
        let mut all: Vec<Arc<dyn Plugin>> = vec![Arc::new(Files), Arc::new(FilesDb), Arc::new(Pictures), Arc::new(maker.clone()), Arc::new(PictureStudio)];
        all.extend(more);
        World::of(all, settings)
    }
    /// Pictures from a service at https://vendor.test/v1.
    pub fn vendor(web: &Web, more: Vec<Arc<dyn Plugin>>) -> World {
        let mut all: Vec<Arc<dyn Plugin>> = vec![Arc::new(web.clone()), Arc::new(Pictures), Arc::new(PicturesVendor::default())];
        all.extend(more);
        World::of(all, &[("@nuah/pictures-vendor", vendor_settings("https://vendor.test/v1"))])
    }
    pub fn call(&self, n: &str, op: &str, i: Value) -> Result<Value> {
        self.core.call_as(&who(n), op, i, None).map(|r| r.output)
    }
    pub fn ok(&self, n: &str, op: &str, i: Value) -> Value {
        self.call(n, op, i).unwrap_or_else(|e| panic!("{op}: {e:?}"))
    }
    pub fn upload(&self, n: &str, bytes: &[u8]) -> String {
        self.ok(n, "files.put", json!({"name": "mine.png", "data": b64(bytes)}))["id"].as_str().unwrap().into()
    }
    pub fn files(&self, n: &str) -> usize {
        self.ok(n, "files.list", json!({}))["files"].as_array().unwrap().len()
    }
}
pub fn vendor_settings(address: &str) -> Value {
    let host = address.split('/').nth(2).unwrap();
    json!({"address": address, "key": format!("{host} a-pretend-key"), "models": [{"id": "draw-1", "name": "Draw", "sizes": ["1024x1024"], "max_count": 4, "max_from": 4}]})
}

/// A small server on this machine: what it was asked, as head and body, and one answer for every question.
pub struct Served {
    pub address: String,
    pub got: Arc<Mutex<Vec<(String, Vec<u8>)>>>,
}
pub fn serve(status: &'static str, answer: Value) -> Served {
    use std::io::{BufRead, BufReader, Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/v1", l.local_addr().unwrap());
    let got: Arc<Mutex<Vec<(String, Vec<u8>)>>> = Default::default();
    let seen = got.clone();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let (mut head, mut len) = (String::new(), 0);
            loop {
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                    len = n.trim().parse().unwrap();
                }
                if line.trim().is_empty() {
                    break;
                }
                head.push_str(&line);
            }
            let mut body = vec![0; len];
            r.read_exact(&mut body).unwrap();
            seen.lock().unwrap().push((head, body));
            let a = answer.to_string();
            write!(s, "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{a}", a.len()).unwrap();
        }
    });
    Served { address, got }
}
