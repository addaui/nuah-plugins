// SPDX-License-Identifier: Apache-2.0
//! The line: who goes, who waits, and that every place comes back.
use nuah_adapters::*;
use nuah_kernel::*;
use nuah_run_limits::RunLimits;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

#[derive(Clone)]
struct At(Arc<AtomicI64>);
impl Clock for At {
    fn now(&self) -> Millis {
        self.0.load(Ordering::SeqCst)
    }
}
impl Plugin for At {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/clock", "version": "1", "fills": "clock"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Clock(Arc::new(self.clone()))))
    }
}
/// Stands where the plugin that runs code will stand.
struct Runs;
impl Plugin for Runs {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@nuah/code-runs", "version": "1", "namespaces": ["runs"], "requires": {"capabilities": ["call:@nuah/run-limits:limits.take", "call:@nuah/run-limits:limits.give_back"]}, "operations": {"runs.ask": {"kind": "outbound"}}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.outbound("runs.ask", |cx, i| cx.call_as_self(i["op"].as_str().unwrap(), i["input"].clone()));
    }
}
struct Rig(Core, At);
fn rig(settings: Value) -> Rig {
    let clock = At(Arc::new(AtomicI64::new(1_000_000)));
    let all: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(PolicyRoles), Arc::new(AuthLocal), Arc::new(clock.clone()), Arc::new(StdIds), Arc::new(RunLimits::default()), Arc::new(Runs)];
    let mut p = Profile { name: "test".into(), enabled: all.iter().map(|p| p.manifest().id).collect(), ..Default::default() };
    p.grants.insert("@nuah/code-runs".into(), ["call:@nuah/run-limits:limits.take", "call:@nuah/run-limits:limits.give_back"].map(String::from).into());
    p.settings.insert("@nuah/run-limits".into(), settings);
    Rig(Core::start(&Distribution { name: "test".into(), catalog: Catalog(all), profile: p }).unwrap_or_else(|e| panic!("{e:#?}")), clock)
}
impl Rig {
    fn ask(&self, op: &str, input: Value) -> Result<Value> {
        self.0.call_as(&Identity::new("ada", "ada", &["member"]), "runs.ask", json!({"op": op, "input": input}), None).map(|r| r.output)
    }
    fn take(&self, work: &str, who: &str) -> Value {
        self.ask("limits.take", json!({"for": work, "who": who, "ms": 60000})).unwrap()
    }
    fn back(&self, work: &str) {
        self.ask("limits.give_back", json!({"for": work})).unwrap();
    }
    fn now(&self) -> Value {
        self.0.call_as(&Identity::new("ada", "ada", &["member"]), "limits.now", json!({}), None).unwrap().output
    }
    fn later(&self, ms: i64) {
        self.1 .0.fetch_add(ms, Ordering::SeqCst);
    }
}
fn go() -> Value {
    json!({"go": true})
}
fn place(n: u64) -> Value {
    json!({"go": false, "place": n})
}

#[test]
fn the_fifth_waits_with_its_place() {
    let r = rig(json!({}));
    for (n, who) in ["a", "a", "b", "b"].iter().enumerate() {
        assert_eq!(r.take(&n.to_string(), who), go());
    }
    assert_eq!((r.take("5", "c"), r.take("6", "d")), (place(1), place(2)));
    assert_eq!(r.now(), json!({"working": 4, "waiting": 2, "most": 4}));
    r.back("0");
    assert_eq!((r.take("6", "d"), r.take("5", "c"), r.take("6", "d")), (place(2), go(), place(1)));
    // asked again, one that works still works and takes no second place
    assert_eq!((r.take("5", "c"), r.now()["working"].clone()), (go(), json!(4)));
}

#[test]
fn one_person_cannot_fill_all_places() {
    let r = rig(json!({}));
    assert_eq!((r.take("1", "a"), r.take("2", "a"), r.take("3", "a")), (go(), go(), place(1)));
    assert_eq!(r.take("4", "b"), go());
    r.back("1");
    assert_eq!(r.take("3", "a"), go());
}

#[test]
fn the_line_is_fair_and_in_order() {
    let r = rig(json!({"at_once": 1, "for_one": 1}));
    r.take("1", "a");
    for (w, who) in [("2", "a"), ("3", "b"), ("4", "a")] {
        r.take(w, who);
    }
    r.back("1");
    // the place is kept for the first in line, whoever asks first
    assert_eq!((r.take("4", "a"), r.take("3", "b"), r.take("2", "a")), (place(3), place(2), go()));
}

#[test]
fn the_21st_waiting_is_refused() {
    let r = rig(json!({"at_once": 1}));
    r.take("work", "a");
    for n in 0..20 {
        assert_eq!(r.take(&format!("w{n}"), "b")["place"], n + 1);
    }
    let e = r.ask("limits.take", json!({"for": "more", "who": "c", "ms": 1000})).unwrap_err();
    assert_eq!(e.reason.as_deref(), Some("limits.full"));
    assert_eq!(r.now()["waiting"], 20);
    // one that waits already is not refused
    assert_eq!(r.take("w3", "b")["place"], 4);
}

#[test]
fn a_place_comes_back_after_a_crash() {
    let r = rig(json!({"at_once": 1}));
    assert_eq!((r.take("1", "a"), r.take("2", "b")), (go(), place(1)));
    // whoever worked never says that it ended
    r.later(59_000);
    assert_eq!(r.take("2", "b"), place(1));
    r.later(2_000);
    assert_eq!(r.take("2", "b"), go());
    // whoever waited and does not ask any more loses its place in the line
    assert_eq!((r.take("3", "c"), r.take("4", "d")), (place(1), place(2)));
    r.later(20_000);
    assert_eq!(r.take("4", "d"), place(1));
}

#[test]
fn giving_back_twice_is_harmless() {
    let r = rig(json!({"at_once": 2, "for_one": 2}));
    r.take("1", "a");
    r.take("2", "a");
    r.back("1");
    r.back("1");
    r.back("never");
    assert_eq!((r.take("3", "a"), r.take("4", "a")), (go(), place(1)));
    // one that waits can leave the line the same way
    r.back("4");
    assert_eq!(r.now(), json!({"working": 2, "waiting": 0, "most": 2}));
}

#[test]
fn a_person_cannot_take_a_place() {
    let r = rig(json!({}));
    let admin = Identity::new("root", "root", &["admin"]);
    assert_eq!(r.0.call_as(&admin, "limits.take", json!({"for": "1", "who": "a", "ms": 1}), None).unwrap_err().category, Category::Denied);
}
