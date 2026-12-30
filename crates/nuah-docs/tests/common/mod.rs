// SPDX-License-Identifier: Apache-2.0
//! The product, the people and the store that the tests of the documents share.
#![allow(dead_code)]
use nuah_adapters::*;
use nuah_docs::Docs;
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

/// A product with two projects: `shop` (sam and kim) and `film` (kim alone). A decision binds, a note does not.
#[derive(Default)]
pub struct Now {
    pub off: AtomicBool,
    pub anyone: AtomicBool,
    pub gone: AtomicBool,
}
pub struct Product(Arc<Now>);
pub fn members(p: &str) -> &'static [&'static str] {
    match p {
        "shop" => &["sam", "kim"],
        "film" => &["kim"],
        _ => &[],
    }
}
impl Plugin for Product {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/product", "version": "0.1.0", "name": "Product", "namespaces": ["product"], "provides": [{"extension_point": "docs.project"}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let now = self.0.clone();
        b.provide("docs.project", move |tx, i| {
            let (me, p) = (tx.who().subject.clone(), i["project"].as_str().unwrap_or(""));
            if now.gone.load(SeqCst) || !members(p).contains(&me.as_str()) {
                return Err(Error::not_found("project"));
            }
            let mut out = json!({"type": "product.project", "id": p, "name": p, "audience": {"type": "subject", "subject": me}, "off": now.off.load(SeqCst),
                "kinds": [{"id": "decision", "title": "Decision", "binding": true}, {"id": "note", "title": "Note", "binding": false}, {"id": "prd", "title": "PRD", "binding": true, "start": "## Problem\n\n## Users"}]});
            if now.anyone.load(SeqCst) {
                out["approval"] = json!("anyone");
            }
            Ok(out)
        });
    }
}

/// Hears everything that is told.
#[derive(Clone, Default)]
pub struct Ear(Arc<Mutex<Vec<(String, Value)>>>);
impl Plugin for Ear {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/ear", "version": "1", "namespaces": ["ear"], "listeners": [{"id": "ear.hear", "on": ["*"], "handler": "ear.hear", "optional": true}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let heard = self.0.clone();
        b.listener("ear.hear", move |_, d| {
            heard.lock().unwrap().push((d.event.kind.clone(), d.event.data.clone()));
            Ok(())
        });
    }
}

pub struct World(pub Core, pub Arc<Now>, pub Arc<FixedClock>, pub Ear, pub Arc<MemoryDb>);
/// A store that outlives a start.
struct Kept(Arc<MemoryDb>);
impl Plugin for Kept {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/db", "version": "1", "name": "Db", "description": "Keeps", "fills": "db"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Db(self.0.clone())))
    }
}
impl World {
    pub fn new() -> World {
        World::on(Arc::new(MemoryDb::new()), Arc::new(Docs)).unwrap_or_else(|p| panic!("start failed: {p:#?}"))
    }
    pub fn on(db: Arc<MemoryDb>, docs: Arc<dyn Plugin>) -> std::result::Result<World, Vec<Problem>> {
        World::with(db, docs, vec![])
    }
    pub fn with(db: Arc<MemoryDb>, docs: Arc<dyn Plugin>, more: Vec<Arc<dyn Plugin>>) -> std::result::Result<World, Vec<Problem>> {
        let (now, clock, ear) = (Arc::new(Now::default()), FixedClock::at(1_800_000_000_000), Ear::default());
        let mut catalog = Catalog(vec![Arc::new(Kept(db.clone())), Arc::new(AuthLocal), Arc::new(PolicyRoles), Arc::new(TestClock(clock.clone())), Arc::new(StdIds), Arc::new(nuah_access::Access), docs, Arc::new(Product(now.clone())), Arc::new(ear.clone())]);
        catalog.0.extend(more);
        let mut p = Profile { name: "t".into(), enabled: catalog.0.iter().map(|p| p.manifest().id).collect(), ..Default::default() };
        p.grants.insert("@nuah/docs".into(), vec!["emit".into()]);
        p.grants.insert("@test/ear".into(), ["drafted", "saved", "approved", "archived", "restored", "removed"].map(|e| format!("event:@nuah/docs:docs.{e}")).to_vec());
        Ok(World(Core::start(&Distribution { name: "t".into(), catalog, profile: p })?, now, clock, ear, db))
    }
    /// What is stored, as it is stored.
    pub fn stored(&self, collection: &str) -> Vec<(String, Value)> {
        let mut out = vec![];
        self.4.read(&mut |r| {
            out = r.scan(collection, "", 100_000)?.into_iter().filter(|d| d.collection == collection && !d.deleted).map(|d| (d.id, d.body)).collect();
            Ok(())
        }).unwrap();
        out
    }
    /// A document with its blocks.
    pub fn blocks(&self, w: &Identity, n: &Value) -> Value {
        self.call(w, "docs.get", doc(n, json!({"blocks": true})))
    }
    /// Each call is a second later than the one before.
    pub fn ask(&self, w: &Identity, op: &str, i: Value) -> Result<Value> {
        self.2.advance(1000);
        self.0.call_as(w, op, i, None).map(|r| r.output)
    }
    pub fn call(&self, w: &Identity, op: &str, i: Value) -> Value {
        self.ask(w, op, i).unwrap_or_else(|e| panic!("{op}: {e:?}"))
    }
    pub fn why(&self, w: &Identity, op: &str, i: Value) -> String {
        let e = self.ask(w, op, i).expect_err(op);
        e.reason.unwrap_or(format!("{:?}", e.category))
    }
    pub fn decision(&self, w: &Identity, title: &str, text: &str) -> Value {
        self.call(w, "docs.write", json!({"project": "shop", "kind": "decision", "title": title, "text": text, "why": "because"}))
    }
    /// The yes to a draft as it stands, said as if it had been read at `rev`.
    pub fn yes(&self, n: &Value, rev: impl Into<Value>) -> Value {
        let got = self.ask(&who("sam"), "docs.get", doc(n, json!({"draft": true, "blocks": true})));
        doc(n, json!({"rev": rev.into(), "digest": got.map_or(json!(""), |g| g["digest"].clone())}))
    }
    pub fn note(&self, w: &Identity, title: &str, text: &str) -> Value {
        self.call(w, "docs.write", json!({"project": "shop", "kind": "note", "title": title, "text": text}))
    }
    pub fn list(&self, w: &Identity) -> Value {
        self.call(w, "docs.list", json!({"project": "shop"}))
    }
}
pub fn who(n: &str) -> Identity {
    Identity::new(n, n, &["member"])
}
/// Sam, but not sam's own hand: work under an approval, a key, a plugin.
pub fn others() -> [Identity; 3] {
    let (mut turn, mut key, mut acting) = (who("sam"), who("sam"), who("sam"));
    turn.via = Some("delegation:x".into());
    key.via = Some("key:x".into());
    acting.acting_for = Some("sam".into());
    [turn, key, acting]
}
pub fn doc(n: &Value, more: Value) -> Value {
    let mut i = json!({"project": "shop", "number": n["number"]});
    i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    i
}

impl World {
    /// What was told since the start, as kind and data.
    pub fn told(&self) -> Vec<(String, Value)> {
        while self.0.drain_listeners().unwrap() > 0 {}
        self.3 .0.lock().unwrap().clone()
    }
    pub fn found(&self, words: &str, more: Value) -> Vec<String> {
        let mut i = json!({"project": "shop", "words": words});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.call(&who("sam"), "docs.search", i)["found"].as_array().unwrap().iter().map(|d| d["title"].as_str().unwrap().to_string()).collect()
    }
}
pub fn para(id: &str, text: &str) -> Value {
    json!({"type": "paragraph", "attrs": {"blockId": id}, "content": [{"type": "text", "text": text}]})
}
pub fn body(blocks: Value) -> Value {
    json!({"format": 1, "blocks": blocks})
}
/// The ids of the blocks, in order.
pub fn ids(got: &Value) -> Vec<String> {
    got["body"]["blocks"].as_array().unwrap().iter().map(|b| b["attrs"]["blockId"].as_str().unwrap().to_string()).collect()
}
