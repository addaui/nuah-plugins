// SPDX-License-Identifier: Apache-2.0
//! A product whose projects have people and workers, a clock that moves when told to, and an ear for what is told.
#![allow(dead_code)]
use nuah_adapters::*;
pub use nuah_kernel::*;
use nuah_tasks::Tasks;
pub use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct Now {
    pub off: AtomicBool,
    pub gone: AtomicBool,
    /// The product names no workers any more.
    pub no_workers: AtomicBool,
    /// The product cannot say who is in a project.
    pub broken: AtomicBool,
}
struct Product(Arc<Now>);
/// `shop` (sam and kim) has two workers; `film` (kim) and `quiet` (sam) have none.
fn members(p: &str) -> &'static [&'static str] {
    match p {
        "shop" => &["sam", "kim"],
        "film" => &["kim"],
        "quiet" => &["sam"],
        _ => &[],
    }
}
impl Plugin for Product {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/product", "version": "0.1.0", "name": "Product", "namespaces": ["product"], "provides": [{"extension_point": "tasks.project"}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let now = self.0.clone();
        b.provide("tasks.project", move |tx, i| {
            let (me, p) = (tx.who().subject.clone(), i["project"].as_str().unwrap_or(""));
            let statuses = json!([{"id": "todo", "name": "To do"}, {"id": "doing", "name": "Doing"}, {"id": "done", "name": "Done"}]);
            match i["action"].as_str() {
                Some("list") => {
                    let mine: Vec<Value> = ["shop", "film", "quiet"].iter().filter(|p| members(p).contains(&me.as_str())).map(|p| json!({"id": p, "name": p, "statuses": statuses})).collect();
                    Ok(json!({"projects": mine}))
                }
                Some("members") => {
                    if now.broken.load(SeqCst) {
                        return Err(Error::internal("no answer"));
                    }
                    let mut out = json!({"members": members(p).iter().map(|s| json!({"subject": s})).collect::<Vec<_>>()});
                    if p == "shop" && !now.no_workers.load(SeqCst) {
                        out["workers"] = json!([{"id": "w1", "name": "Forge"}, {"id": "w2", "name": "Vera"}]);
                    }
                    Ok(out)
                }
                _ => {
                    if now.gone.load(SeqCst) || !members(p).contains(&me.as_str()) {
                        return Err(Error::not_found("project"));
                    }
                    Ok(json!({"id": p, "name": p, "statuses": statuses, "attributes": [], "off": now.off.load(SeqCst), "audience": {"type": "subject", "subject": me}}))
                }
            }
        });
    }
}

#[derive(Clone, Default)]
struct Ear(Arc<Mutex<Vec<(String, Value)>>>);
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

/// The memory database, shared with the test: it can count what is really kept.
struct Shared(Arc<MemoryDb>);
impl Plugin for Shared {
    fn manifest(&self) -> Manifest {
        AdapterMemory.manifest()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Db(self.0.clone())))
    }
}

pub struct World {
    db: Arc<MemoryDb>,
    pub core: Core,
    pub now: Arc<Now>,
    pub clock: Arc<FixedClock>,
    ear: Ear,
}
impl World {
    pub fn new() -> World {
        let db = Arc::new(MemoryDb::new());
        let (now, clock, ear) = (Arc::new(Now::default()), FixedClock::at(1_800_000_000_000), Ear::default());
        let catalog = Catalog(vec![Arc::new(Shared(db.clone())), Arc::new(AuthLocal), Arc::new(PolicyRoles), Arc::new(TestClock(clock.clone())), Arc::new(StdIds), Arc::new(Tasks), Arc::new(Product(now.clone())), Arc::new(ear.clone())]);
        let mut p = Profile { name: "t".into(), enabled: catalog.0.iter().map(|p| p.manifest().id).collect(), ..Default::default() };
        p.grants.insert("@nuah/tasks".into(), vec!["emit".into()]);
        p.grants.insert("@test/ear".into(), Tasks.manifest().events.keys().map(|e| format!("event:@nuah/tasks:{e}")).collect());
        let core = Core::start(&Distribution { name: "t".into(), catalog, profile: p }).unwrap_or_else(|p| panic!("start failed: {p:#?}"));
        World { db, core, now, clock, ear }
    }
    pub fn ask(&self, w: &Identity, op: &str, i: Value) -> Result<Value> {
        self.core.call_as(w, op, i, None).map(|r| r.output)
    }
    #[track_caller]
    pub fn call(&self, w: &Identity, op: &str, i: Value) -> Value {
        self.ask(w, op, i).unwrap_or_else(|e| panic!("{op}: {e:?}"))
    }
    /// Why it was refused: its reason, or its category.
    #[track_caller]
    pub fn why(&self, w: &Identity, op: &str, i: Value) -> String {
        let e = self.ask(w, op, i).expect_err(op);
        e.reason.unwrap_or(format!("{:?}", e.category))
    }
    /// A task of `shop`, made by sam; answers its number.
    pub fn add(&self, title: &str, more: Value) -> i64 {
        let mut i = json!({"project": "shop", "title": title});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.call(&who("sam"), "tasks.create", i)["number"].as_i64().unwrap()
    }
    pub fn get(&self, n: i64) -> Value {
        self.call(&who("sam"), "tasks.get", shop(n, json!({})))
    }
    /// How many records a collection holds.
    pub fn kept(&self, collection: &str) -> usize {
        let mut n = 0;
        self.db.read(&mut |r| {
            n = r.query(collection, &Query::new().limit(1000))?.items.len();
            Ok(())
        }).unwrap();
        n
    }
    pub fn told(&self) -> Vec<(String, Value)> {
        while self.core.drain_listeners().unwrap() > 0 {}
        self.ear.0.lock().unwrap().clone()
    }
    pub fn told_of(&self, kind: &str) -> Vec<Value> {
        self.told().into_iter().filter(|(k, _)| k == kind).map(|(_, v)| v).collect()
    }
}

pub fn who(n: &str) -> Identity {
    Identity::new(n, n, &["member"])
}
/// Work in sam's name: an agent's turn (`delegation:x`) or a key (`key:x`).
pub fn not_by_hand(via: &str) -> Identity {
    Identity { via: Some(via.into()), ..who("sam") }
}
/// Task `n` of `shop`, with more.
pub fn shop(n: i64, more: Value) -> Value {
    let mut i = json!({"project": "shop", "number": n});
    i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    i
}
