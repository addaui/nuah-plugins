// SPDX-License-Identifier: Apache-2.0
//! A schedule does one thing at its time, by the clock of a city, as the person, only while their yes stands, and without any AI near.
use nuah_actions::Actions;
use nuah_adapters::*;
use nuah_kernel::*;
use nuah_schedule::{next_after, zone::{days_of, Zone}, Schedule};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Arc, Mutex,
};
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

/// Work that goes on after the call that started it, under an approval of its own that asks for a week, as long runs do.
#[derive(Clone, Default)]
struct Work {
    core: Arc<Mutex<Option<Core>>>,
    /// While it is held, work that was started waits.
    held: Arc<AtomicBool>,
    started: Arc<AtomicUsize>,
    ended: Arc<Mutex<Vec<String>>>,
}
struct Idle;
impl Service for Idle {
    fn stop(self: Box<Self>) {}
}
impl Plugin for Work {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/work", "version": "1", "namespaces": ["work"],
            "requires": {"capabilities": ["serve", "delegate"], "extension_points": ["actions.action@^1"]},
            "permissions": {"work.use": {"default": ["member"]}},
            "provides": [{"extension_point": "actions.action", "operations": ["work.start", "work.do", "work.end"], "data": {"actions": [
                {"id": "work.start", "operation": "work.start", "title": "Work", "later": ["work.do", "work.end"]},
                {"id": "work.unsaid", "operation": "work.start", "title": "Work, and nobody is told that it goes on"},
                {"id": "work.greedy", "operation": "work.start", "title": "Work that wants more", "fixed": {"more": true}, "later": ["work.do", "work.end"]}]}}],
            "operations": {"work.start": {"kind": "outbound", "permission": "work.use", "input": {"type": "object"}}, "work.approve": {"kind": "command", "permission": "work.use", "input": {"type": "object"}},
                "work.do": {"kind": "command", "permission": "work.use", "description": "Do the work", "input": {"type": "object"}}, "work.end": {"kind": "command", "permission": "work.use"}, "work.secret": {"kind": "command", "permission": "work.use"}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("actions.action", |_, _| Ok(json!({})));
        b.op("work.approve", |tx, i| {
            let mut operations: Vec<String> = vec!["work.do".into(), "work.end".into()];
            if i["more"] == true {
                operations.push("work.secret".into());
            }
            let until = tx.now() + 7 * 86_400_000;
            Ok(json!({"yes": tx.delegate(NewDelegation { purpose: "Work".into(), operations, until })?}))
        });
        let me = self.clone();
        b.outbound("work.start", move |cx, i| {
            let yes = cx.call("work.approve", i.clone())?["yes"].as_str().unwrap().to_string();
            let (me, core) = (me.clone(), me.core.lock().unwrap().clone().unwrap());
            me.started.fetch_add(1, Ordering::SeqCst);
            std::thread::spawn(move || {
                while me.held.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(5));
                }
                let said = match core.call_delegated(&yes, "work.do", i) {
                    Ok(who) => who.as_str().unwrap().to_string(),
                    Err(e) => e.key,
                };
                let _ = core.call_delegated(&yes, "work.end", json!({}));
                me.ended.lock().unwrap().push(said);
            });
            Ok(json!({}))
        });
        b.op("work.do", |tx, _| Ok(json!(tx.who().subject)));
        b.op("work.end", |_, _| Ok(json!({})));
        b.op("work.secret", |_, _| Ok(json!({})));
    }
    fn serve(&self, ctx: ServiceContext) -> Result<Option<Box<dyn Service>>> {
        *self.core.lock().unwrap() = Some(ctx.core);
        Ok(Some(Box::new(Idle)))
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
    work: Work,
    door: Door,
    clock: Arc<FixedClock>,
    _on: Services,
}
fn start() -> Rig {
    start_on(Bell::default(), FixedClock::at(noon()), None, 180)
}
/// Two that are given the same file, bell and clock are two copies of one instance.
fn start_on(bell: Bell, clock: Arc<FixedClock>, file: Option<&std::path::Path>, yes_days: i64) -> Rig {
    let (door, work) = (Door::default(), Work::default());
    let db: Arc<dyn Plugin> = if file.is_some() { Arc::new(AdapterSqlite) } else { Arc::new(AdapterMemory) };
    let cat = Catalog(vec![db, Arc::new(work.clone()), Arc::new(DoorPlugin(door.clone())), Arc::new(PolicyRoles), Arc::new(TestClock(clock.clone())), Arc::new(StdIds), Arc::new(Actions), Arc::new(Schedule), Arc::new(bell.clone())]);
    let mut p = Profile { name: "test".into(), enabled: cat.0.iter().map(|p| p.manifest().id).collect(), ..Default::default() };
    p.enabled.sort();
    p.grants.insert("@nuah/actions".into(), ["bell:bell.ring", "bell:bell.slow", "work:work.start", "work:work.do", "work:work.end"].map(|o| format!("call:@test/{o}")).to_vec());
    p.grants.insert("@test/work".into(), vec!["serve".into(), "delegate".into()]);
    if let Some(f) = file {
        p.settings.insert("@nuah/db-sqlite".into(), json!({"path": f}));
    }
    p.grants.insert("@nuah/schedule".into(), Schedule.manifest().requires.capabilities);
    p.settings.insert("@nuah/schedule".into(), json!({"look_seconds": 1, "yes_days": yes_days}));
    let core = Core::start(&Distribution { name: "test".into(), catalog: cat, profile: p }).unwrap_or_else(|e| panic!("{e:#?}"));
    let on = core.start_services().unwrap();
    Rig { core, bell, work, door, clock, _on: on }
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
impl Rig {
    /// How the work that was started in the background ended.
    fn ended(&self) -> Vec<String> {
        self.work.ended.lock().unwrap().clone()
    }
    fn history(&self, n: &str) -> Vec<Value> {
        self.call(n, "actions.history", json!({})).unwrap()["done"].as_array().unwrap().clone()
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
    for when in [json!({"kind": "minutes", "minutes": 7 * 1440 + 1}), json!({"kind": "day", "at": "25:00"}), json!({"kind": "day"}), json!({"kind": "week", "at": "09:00", "days": []}), json!({"kind": "minutes", "minutes": 1}), json!({"kind": "month", "at": "09:00", "day": 32})] {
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

#[test]
fn work_that_goes_on_later_is_shown_with_the_yes_and_done_as_the_person_even_when_the_yes_ends_soon() {
    // the work asks for a week, and the yes is for a day
    let r = start_on(Bell::default(), FixedClock::at(noon()), None, 1);
    let j = r.save("ada", json!({"action": "work.start", "input": {}}));
    assert_eq!(j["later"], json!(["work.do", "work.end"]));
    assert_eq!(r.only("ada")["later"], j["later"]);
    r.clock.advance(3_600_000);
    r.until(|r| !r.ended().is_empty());
    assert_eq!(r.ended(), ["ada"]);
    assert_eq!(r.history("ada")[0]["status"], "done");
    let off = r.save("ada", json!({"id": j["id"], "action": "work.start", "input": {}, "enabled": false}));
    assert_eq!(off["later"], json!([]), "switched off, nothing is approved");
    assert_eq!(r.save("ada", json!({"id": j["id"]}))["later"], json!([]), "nor does the bell need more");
}

#[test]
fn work_that_was_not_said_to_go_on_or_wants_more_is_refused_and_says_so() {
    for action in ["work.unsaid", "work.greedy"] {
        let r = start();
        r.save("ada", json!({"action": action, "input": {}}));
        r.clock.advance(3_600_000);
        r.until(|r| r.history("ada").first().is_some_and(|h| h["status"] != "running"));
        let h = r.history("ada");
        assert_eq!((&h[0]["status"], r.work.started.load(Ordering::SeqCst)), (&json!("failed"), 0), "{action}");
        assert!(h[0]["why"].as_str().unwrap().contains("more than the person approved"), "{h:?}");
    }
}

type Stop<'a> = &'a dyn Fn(&Rig, &Value);
#[test]
fn work_that_has_begun_stops_when_the_yes_is_taken_back_or_the_person_leaves() {
    let by_deleting = |r: &Rig, id: &Value| drop(r.call("ada", "schedule.delete", json!({"id": id})).unwrap());
    let by_changing = |r: &Rig, id: &Value| drop(r.save("ada", json!({"id": id})));
    let by_leaving = |r: &Rig, _: &Value| r.door.0.lock().unwrap().push("ada".into());
    let ways: [(Stop, &str); 3] = [(&by_deleting, "kernel.delegation_ended"), (&by_changing, "kernel.delegation_ended"), (&by_leaving, "kernel.unauthenticated")];
    for (stop, said) in ways {
        let r = start();
        r.work.held.store(true, Ordering::SeqCst);
        let j = r.save("ada", json!({"action": "work.start", "input": {}}));
        r.clock.advance(3_600_000);
        r.until(|r| r.work.started.load(Ordering::SeqCst) == 1);
        stop(&r, &j["id"]);
        r.work.held.store(false, Ordering::SeqCst);
        r.until(|r| !r.ended().is_empty());
        assert_eq!(r.ended(), [said]);
    }
}

#[test]
fn two_copies_of_the_clock_do_it_once_each_time() {
    let dir = std::env::temp_dir().join(format!("nuah-schedule-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (bell, clock, file) = (Bell::default(), FixedClock::at(noon()), dir.join("two.db"));
    let (a, b) = (start_on(bell.clone(), clock.clone(), Some(&file), 180), start_on(bell, clock, Some(&file), 180));
    for n in 0..8 {
        a.save("ada", json!({"input": {"text": n.to_string()}, "when": {"kind": "minutes", "minutes": 5}}));
    }
    for round in 1..=3 {
        a.clock.advance(5 * 60_000);
        b.until(|r| r.rung().len() >= 8 * round);
        a.a_look();
        assert_eq!(a.rung().len(), 8 * round);
    }
    drop((a, b));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_week_is_the_longest_time_between_two() {
    let r = start();
    let j = r.save("ada", json!({"when": {"kind": "minutes", "minutes": 7 * 1440}}));
    assert_eq!(j["next"].as_i64(), Some(noon() + 7 * DAY));
}
