// SPDX-License-Identifier: Apache-2.0
//! Who may start a room, and which wall is asked. The wall is a stand-in.
use nuah_adapters::*;
use nuah_kernel::*;
use nuah_walls::Walls;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

const OPS: &[&str] = &["walls.start", "walls.rooms"];
/// A plugin that asks for whatever it is told, under its own name.
struct Asker(&'static str, &'static str, &'static [&'static str]);
impl Plugin for Asker {
    fn manifest(&self) -> Manifest {
        let op = format!("{}.ask", self.1);
        serde_json::from_value(json!({"id": self.0, "version": "1", "namespaces": [self.1], "requires": {"capabilities": self.2.iter().map(|o| format!("call:@nuah/walls:{o}")).collect::<Vec<_>>()},
            "operations": {op: {"kind": "outbound"}}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.outbound(&format!("{}.ask", self.1), |cx, i| cx.call_as_self(i["op"].as_str().unwrap(), i["input"].clone()));
    }
}
#[derive(Clone)]
struct Wall(&'static str, i32, Arc<Mutex<Vec<Value>>>);
impl Plugin for Wall {
    fn manifest(&self) -> Manifest {
        let op = format!("{}.order", self.0);
        serde_json::from_value(json!({"id": format!("@test/{}", self.0), "version": "1", "namespaces": [self.0], "requires": {"extension_points": ["walls.wall@^1"]},
            "provides": [{"extension_point": "walls.wall", "priority": self.1, "operations": [op], "data": {"strength": "shared kernel", "gaps": ["a hole in Linux"], "op": op}}],
            "operations": {op: {"kind": "outbound", "permission": "walls.provide"}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("walls.wall", |_, _| Ok(json!({})));
        let me = self.clone();
        b.outbound(&format!("{}.order", self.0), move |_, i| {
            me.2.lock().unwrap().push(i.clone());
            match i["order"].as_str().unwrap() {
                "prove" => Ok(json!({"holds": false, "tried": [{"what": "read a neighbour", "held": false}], "kernel": "6.8"})),
                "start" => Err(Error::reason(Category::Unsupported, "one.not_proven", "The wall does not hold here: read a neighbour.")),
                _ => Ok(json!({"rooms": []})),
            }
        });
    }
}
fn core(walls: &[&Wall]) -> Core {
    let mut plugins: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(PolicyRoles), Arc::new(AuthLocal), Arc::new(StdClock), Arc::new(StdIds), Arc::new(Walls), Arc::new(Asker("@nuah/package-store", "store", OPS)), Arc::new(Asker("@test/other", "other", OPS))];
    plugins.extend(walls.iter().map(|w| Arc::new((*w).clone()) as Arc<dyn Plugin>));
    let manifests: Vec<Manifest> = plugins.iter().map(|p| p.manifest()).collect();
    let mut p = Profile { name: "test".into(), enabled: manifests.iter().map(|m| m.id.clone()).collect(), ..Default::default() };
    for m in &manifests {
        p.grants.insert(m.id.clone(), nuah_kernel::asks(m, manifests.iter()).into_iter().map(|a| a.grant).collect());
    }
    Core::start(&Distribution { name: "test".into(), catalog: Catalog(plugins), profile: p }).unwrap_or_else(|e| panic!("{e:#?}"))
}
/// `store` and `other` are plugins, everybody else a person.
fn call(c: &Core, who: &str, op: &str, i: Value) -> Result<Value> {
    let ada = Identity::new("ada", "ada", &["member"]);
    match who {
        "store" | "other" => c.call_as(&ada, &format!("{who}.ask"), json!({"op": op, "input": i}), None),
        "root" => c.call_as(&Identity::new("root", "root", &["admin"]), op, i, None),
        _ => c.call_as(&ada, op, i, None),
    }
    .map(|r| r.output)
}

#[test]
fn only_the_plugins_that_check_first_may_start_a_room() {
    let w = Wall("one", 0, Default::default());
    let c = core(&[&w]);
    let start = json!({"room": "a", "command": ["true"], "limits": {"cores": 1, "memory_mb": 1, "ms": 1, "disk_mb": 1, "processes": 1}});
    for who in ["root", "ada", "other"] {
        assert_eq!(call(&c, who, "walls.start", start.clone()).unwrap_err().category, Category::Denied);
        assert_eq!(call(&c, who, "one.order", json!({"order": "rooms"})).unwrap_err().category, Category::Denied, "nor around the check");
    }
    assert!(w.2.lock().unwrap().is_empty());
    // a wall that does not hold: the reason arrives, and an administrator sees why
    let e = call(&c, "store", "walls.start", start).unwrap_err();
    assert_eq!(e.reason.as_deref(), Some("walls.not_proven"));
    assert!(e.message.contains("read a neighbour"));
    let about = call(&c, "root", "walls.about", json!({})).unwrap();
    assert_eq!(about, json!({"plugin": "@test/one", "strength": "shared kernel", "gaps": ["a hole in Linux"], "holds": false, "tried": [{"what": "read a neighbour", "held": false}], "kernel": "6.8"}));
}

#[test]
fn the_first_wall_is_asked_and_without_one_nothing_starts() {
    let (a, b) = (Wall("one", 5, Default::default()), Wall("two", 0, Default::default()));
    let rooms = call(&core(&[&a, &b]), "store", "walls.rooms", json!({})).unwrap();
    assert_eq!(rooms, json!({"rooms": []}));
    let first = core(&[&a, &b]);
    let about = call(&first, "root", "walls.about", json!({})).unwrap();
    let asked = if about["plugin"] == "@test/one" { (&a, &b) } else { (&b, &a) };
    assert!(!asked.0 .2.lock().unwrap().is_empty() && asked.1 .2.lock().unwrap().is_empty(), "one wall, always the same");
    assert_eq!(call(&core(&[]), "store", "walls.rooms", json!({})).unwrap_err().reason.as_deref(), Some("walls.none"));
}
