// SPDX-License-Identifier: Apache-2.0
//! A schedule does one thing at its time, by the clock of a city, as the person, only while their yes stands, and without any AI near.
use nuah_actions::Actions;
use nuah_adapters::*;
use nuah_kernel::*;
use nuah_schedule::{next_after, zone::{days_of, Zone}, Schedule};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const DAY: i64 = 86_400_000;
/// Thursday 24 December 2026, noon in UTC.
fn noon() -> i64 {
    days_of(2026, 12, 24) * DAY + DAY / 2
}

#[derive(Clone, Default)]
struct Bell(Arc<Mutex<Vec<String>>>);
impl Plugin for Bell {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/bell", "version": "1", "namespaces": ["bell"], "requires": {"extension_points": ["actions.action@^1"]},
            "permissions": {"bell.use": {"default": ["member"]}},
            "provides": [{"extension_point": "actions.action", "operations": ["bell.ring", "bell.slow"], "data": {"actions": [
                {"id": "bell.ring", "operation": "bell.ring", "title": "Ring", "fields": [{"name": "text", "title": "Words", "type": "text", "required": true}]}, {"id": "bell.slow", "operation": "bell.slow", "title": "Ring for long"}]}}],
            "operations": {"bell.ring": {"kind": "command", "permission": "bell.use", "input": {"type": "object"}}, "bell.slow": {"kind": "outbound", "permission": "bell.use"}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("actions.action", |_, _| Ok(json!({})));
        let (a, s) = (self.0.clone(), self.0.clone());
        b.op("bell.ring", move |tx, i| {
            a.lock().unwrap().push(format!("{}:{}", tx.who().subject, i["text"].as_str().unwrap()));
            Ok(json!({}))
        });
        b.outbound("bell.slow", move |_, _| {
            s.lock().unwrap().push("slow".into());
            std::thread::sleep(Duration::from_millis(2500));
            Ok(json!({}))
        });
    }
}

/// Sign-in that knows everybody, but for those who left.
#[derive(Clone, Default)]
struct Door(Arc<Mutex<Vec<String>>>);
impl Auth for Door {
    fn name(&self) -> &str {
        "door"
    }
    fn authenticate(&self, _: &dyn DbRead, c: &str, _: Millis) -> Result<Option<Identity>> {
        Ok(Some(who(c)))
    }
    fn person(&self, _: &dyn DbRead, s: &str) -> Result<Option<Identity>> {
        Ok((!self.0.lock().unwrap().iter().any(|g| g == s)).then(|| who(s)))
    }
}
struct DoorPlugin(Door);
impl Plugin for DoorPlugin {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/door", "version": "1", "fills": "auth"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Auth(Arc::new(self.0.clone()))))
    }
}

struct Rig {
    core: Core,
    bell: Bell,
    door: Door,
    clock: Arc<FixedClock>,
    _on: Services,
}
fn start() -> Rig {
    let (bell, door, clock) = (Bell::default(), Door::default(), FixedClock::at(noon()));
    let cat = Catalog(vec![Arc::new(AdapterMemory), Arc::new(DoorPlugin(door.clone())), Arc::new(PolicyRoles), Arc::new(TestClock(clock.clone())), Arc::new(StdIds), Arc::new(Actions), Arc::new(Schedule), Arc::new(bell.clone())]);
    let mut p = Profile { name: "test".into(), enabled: cat.0.iter().map(|p| p.manifest().id).collect(), ..Default::default() };
    p.enabled.sort();
    p.grants.insert("@nuah/actions".into(), ["ring", "slow"].map(|o| format!("call:@test/bell:bell.{o}")).to_vec());
    p.grants.insert("@nuah/schedule".into(), Schedule.manifest().requires.capabilities);
    p.settings.insert("@nuah/schedule".into(), json!({"look_seconds": 1}));
    let core = Core::start(&Distribution { name: "test".into(), catalog: cat, profile: p }).unwrap_or_else(|e| panic!("{e:#?}"));
    let on = core.start_services().unwrap();
    Rig { core, bell, door, clock, _on: on }
}
fn who(n: &str) -> Identity {
    Identity::new(n, n, &["member"])
}
impl Rig {
    fn call(&self, n: &str, op: &str, i: Value) -> Result<Value> {
        self.core.call_as(&who(n), op, i, None).map(|r| r.output)
    }
    fn save(&self, n: &str, more: Value) -> Value {
        let mut i = json!({"name": "Bell", "action": "bell.ring", "input": {"text": "hi"}, "when": {"kind": "day", "at": "16:00"}, "zone": "Asia/Riyadh"});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.call(n, "schedule.save", i).unwrap()
    }
    fn rung(&self) -> Vec<String> {
        self.bell.0.lock().unwrap().clone()
    }
    fn until(&self, what: impl Fn(&Rig) -> bool) {
        let t = Instant::now();
        while !what(self) {
            assert!(t.elapsed() < Duration::from_secs(10), "it did not come: {:?}", self.rung());
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    /// Long enough for the clock to have looked again.
    fn a_look(&self) {
        std::thread::sleep(Duration::from_millis(1400));
    }
    fn only(&self, n: &str) -> Value {
        self.call(n, "schedule.list", json!({})).unwrap()["jobs"][0].clone()
    }
}
fn reason(r: Result<Value>) -> String {
    let e = r.unwrap_err();
    e.reason.unwrap_or(e.key)
}

#[test]
fn every_kind_of_time_comes_round_by_the_clock_of_the_city() {
    let z = |n: &str| Zone::named(n).unwrap();
    let next = |w: Value, n: &str, now: i64| next_after(&w, &z(n), now).unwrap();
    let on = |y, m, d, h: i64, min: i64| days_of(y, m, d) * DAY + (h * 60 + min) * 60_000;
    assert_eq!(next(json!({"kind": "minutes", "minutes": 30}), "UTC", noon()), noon() + 1_800_000);
    // 16:00 in Riyadh is 13:00 in UTC, still to come; 9:00 there is gone for today
    assert_eq!(next(json!({"kind": "day", "at": "16:00"}), "Asia/Riyadh", noon()), on(2026, 12, 24, 13, 0));
    assert_eq!(next(json!({"kind": "day", "at": "09:00"}), "Asia/Riyadh", noon()), on(2026, 12, 25, 6, 0));
    assert_eq!(next(json!({"kind": "week", "at": "09:00", "days": [1]}), "Asia/Riyadh", noon()), on(2026, 12, 28, 6, 0));
    // the same day a week later when today's time is exactly now
    assert_eq!(next(json!({"kind": "week", "at": "12:00", "days": [4]}), "UTC", noon()), on(2026, 12, 31, 12, 0));
    assert_eq!(next(json!({"kind": "month", "at": "08:00", "day": 31}), "UTC", on(2027, 2, 1, 0, 0)), on(2027, 2, 28, 8, 0));
    // nine in the morning in Berlin stays nine when the clocks change on 28 March 2027
    let w = json!({"kind": "day", "at": "09:00"});
    let before = next(w.clone(), "Europe/Berlin", on(2027, 3, 27, 0, 0));
    assert_eq!((before, next(w, "Europe/Berlin", before)), (on(2027, 3, 27, 8, 0), on(2027, 3, 28, 7, 0)));
}

#[test]
fn it_is_done_at_its_time_once_as_the_person_and_written_down() {
    let r = start();
    let j = r.save("ada", json!({}));
    assert_eq!((&j["state"], j["next"].as_i64()), (&json!("on"), Some(noon() + 3_600_000)));
    r.a_look();
    assert!(r.rung().is_empty(), "not before");
    r.clock.advance(3_600_000);
    r.until(|r| !r.rung().is_empty());
    r.a_look();
    assert_eq!(r.rung(), ["ada:hi"]);
    assert_eq!(r.only("ada")["next"].as_i64(), Some(noon() + 3_600_000 + DAY));
    let h = r.call("ada", "actions.history", json!({"from_id": j["id"]})).unwrap();
    assert_eq!((h["done"].as_array().unwrap().len(), &h["done"][0]["status"], &h["done"][0]["from_name"]), (1, &json!("done"), &json!("Bell")));
}

#[test]
fn many_times_slept_through_are_made_up_for_once() {
    let r = start();
    r.save("ada", json!({}));
    r.clock.advance(5 * DAY);
    r.until(|r| !r.rung().is_empty());
    r.a_look();
    assert_eq!(r.rung().len(), 1);
}

#[test]
fn off_changed_or_deleted_it_does_not_go_on() {
    let r = start();
    let (a, b) = (r.save("ada", json!({})), r.save("ada", json!({"input": {"text": "b"}})));
    let off = r.save("ada", json!({"id": a["id"], "enabled": false}));
    assert_eq!((&off["state"], &off["next"]), (&json!("off"), &Value::Null));
    r.save("ada", json!({"id": b["id"], "input": {"text": "changed"}}));
    let c = r.save("ada", json!({"input": {"text": "c"}}));
    r.call("ada", "schedule.delete", json!({"id": c["id"]})).unwrap();
    r.clock.advance(2 * 3_600_000);
    r.until(|r| !r.rung().is_empty());
    r.a_look();
    assert_eq!(r.rung(), ["ada:changed"]);
}

#[test]
fn the_yes_ends_and_saving_again_renews_it() {
    let r = start();
    let j = r.save("ada", json!({}));
    r.clock.advance(181 * DAY);
    r.a_look();
    assert!(r.rung().is_empty(), "the yes was for 180 days");
    assert_eq!(r.only("ada")["state"], "ended");
    let again = r.save("ada", json!({"id": j["id"]}));
    assert_eq!(again["state"], "on");
    r.clock.advance(DAY);
    r.until(|r| !r.rung().is_empty());
}

#[test]
fn someone_who_left_has_nothing_done_for_them() {
    let r = start();
    r.save("ada", json!({}));
    r.save("sam", json!({}));
    r.door.0.lock().unwrap().push("ada".into());
    r.clock.advance(2 * 3_600_000);
    r.until(|r| !r.rung().is_empty());
    r.a_look();
    assert_eq!(r.rung(), ["sam:hi"]);
}

#[test]
fn nobody_reaches_a_schedule_of_someone_else() {
    let r = start();
    let id = r.save("ada", json!({}))["id"].clone();
    assert_eq!(r.call("sam", "schedule.list", json!({})).unwrap()["jobs"], json!([]));
    for op in ["schedule.delete", "schedule.run"] {
        assert_eq!(reason(r.call("sam", op, json!({"id": id}))), "kernel.not_found", "{op}");
    }
    r.clock.advance(2 * 3_600_000);
    let taken = r.call("sam", "schedule.take", json!({"id": id, "due": noon() + 3_600_000})).unwrap();
    assert!(taken["job"].is_null());
    assert_eq!(reason(r.call("sam", "schedule.due", json!({}))), "kernel.denied");
}

#[test]
fn what_cannot_be_is_refused_when_it_is_saved() {
    let r = start();
    let save = |more: Value| {
        let mut i = json!({"name": "Bell", "action": "bell.ring", "input": {"text": "hi"}, "when": {"kind": "day", "at": "16:00"}, "zone": "UTC"});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        reason(r.call("ada", "schedule.save", i))
    };
    for when in [json!({"kind": "day", "at": "25:00"}), json!({"kind": "day"}), json!({"kind": "week", "at": "09:00", "days": []}), json!({"kind": "minutes", "minutes": 1}), json!({"kind": "month", "at": "09:00", "day": 32})] {
        assert_eq!(save(json!({"when": when})), "schedule.bad_time", "{when}");
    }
    assert_eq!(save(json!({"zone": "Nowhere/Land"})), "schedule.no_zone");
    assert_eq!(save(json!({"action": "gone.away"})), "actions.gone");
    assert_eq!(save(json!({"input": {}})), "actions.missing");
}

#[test]
fn a_slow_one_holds_up_no_other_and_is_not_started_twice() {
    let r = start();
    r.save("ada", json!({"action": "bell.slow", "input": {}, "when": {"kind": "minutes", "minutes": 5}}));
    r.save("ada", json!({"when": {"kind": "minutes", "minutes": 5}}));
    r.clock.advance(5 * 60_000);
    r.until(|r| r.rung().len() == 2);
    // the slow one is due again while it still works
    r.clock.advance(5 * 60_000);
    r.until(|r| r.rung().len() == 3);
    assert_eq!(r.rung().iter().filter(|x| *x == "slow").count(), 1);
}

#[test]
fn now_does_it_at_once_and_leaves_its_times() {
    let r = start();
    let j = r.save("ada", json!({}));
    assert_eq!(r.call("ada", "schedule.run", json!({"id": j["id"]})).unwrap()["status"], "done");
    assert_eq!((r.rung(), &r.only("ada")["next"]), (vec!["ada:hi".to_string()], &j["next"]));
}
