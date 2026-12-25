// SPDX-License-Identifier: Apache-2.0
//! A rule does one thing when something happens that its person may see, as that person, while their yes stands, and never goes in circles.
use nuah_actions::Actions;
use nuah_adapters::*;
use nuah_kernel::*;
use nuah_triggers::{fill, holds, Triggers};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Arc, Mutex,
};
use std::time::{Duration, Instant};

/// Jobs that people add, in a room each: adding one is an Event and an action at the same time.
#[derive(Clone, Default)]
struct Jobs(Arc<Mutex<Vec<String>>>);
impl Plugin for Jobs {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/jobs", "version": "1", "namespaces": ["jobs"], "scopes": ["jobs.room"],
            "requires": {"capabilities": ["emit"], "extension_points": ["actions.action@^1", "triggers.event@^1"]},
            "permissions": {"jobs.use": {"default": ["member"]}}, "events": {"jobs.added": {}, "jobs.quiet": {}},
            "provides": [
                {"extension_point": "actions.action", "operations": ["jobs.add"], "data": {"actions": [{"id": "jobs.add", "operation": "jobs.add", "title": "Add a job",
                    "fields": [{"name": "title", "title": "Title", "type": "text", "required": true}, {"name": "room", "title": "Room", "type": "text"}]}]}},
                {"extension_point": "triggers.event", "data": {"events": [
                    {"id": "jobs.added", "kind": "jobs.added", "title": "A job is added", "fields": [{"name": "title", "title": "Title", "path": "job.title"}, {"name": "by", "title": "By", "path": "by"}, {"name": "size", "title": "Size", "path": "job.size"}]},
                    {"id": "jobs.mine", "kind": "jobs.added", "title": "A job is given to me", "to": "for", "fields": [{"name": "title", "title": "Title", "path": "job.title"}]}]}}],
            "operations": {"jobs.add": {"kind": "command", "permission": "jobs.use", "input": {"type": "object"}}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("actions.action", |_, _| Ok(json!({})));
        b.provide("triggers.event", |_, _| Ok(json!({})));
        // room `ada` is hers alone, `all` is everyone's
        b.scope("jobs.room", |_, id, who| Ok(id == "all" || id == who));
        let all = self.0.clone();
        b.op("jobs.add", move |tx, i| {
            let by = tx.who().subject.clone();
            all.lock().unwrap().push(format!("{by}:{}", i["title"].as_str().unwrap()));
            tx.emit("jobs.added", Audience::scope("jobs.room", i["room"].as_str().unwrap_or("all")), json!({"job": {"title": i["title"], "size": i["size"]}, "by": by, "for": i["for"]}))?;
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
            "requires": {"capabilities": ["serve", "delegate", "call:@test/jobs:jobs.add"], "extension_points": ["actions.action@^1"]},
            "permissions": {"work.use": {"default": ["member"]}},
            "provides": [{"extension_point": "actions.action", "operations": ["work.start", "work.do", "work.end"], "data": {"actions": [
                {"id": "work.start", "operation": "work.start", "title": "Work", "later": ["work.do", "work.end"], "fields": [{"name": "title", "title": "Title", "type": "text"}]},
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
        b.op("work.do", |tx, i| {
            tx.call("jobs.add", json!({"title": i["title"]}))?;
            Ok(json!(tx.who().subject))
        });
        b.op("work.end", |_, _| Ok(json!({})));
        b.op("work.secret", |_, _| Ok(json!({})));
    }
    fn serve(&self, ctx: ServiceContext) -> Result<Option<Box<dyn Service>>> {
        *self.core.lock().unwrap() = Some(ctx.core);
        Ok(Some(Box::new(Idle)))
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
    fn person(&self, _: &dyn DbRead, s: &str) -> Result<Option<Identity>> {
        Ok(Some(who(s)))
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

struct Rig {
    core: Core,
    jobs: Jobs,
    work: Work,
    clock: Arc<FixedClock>,
    _on: Services,
}
fn start() -> Rig {
    let (jobs, work, clock) = (Jobs::default(), Work::default(), FixedClock::at(1_800_000_000_000));
    let cat = Catalog(vec![Arc::new(AdapterMemory), Arc::new(EverybodyPlugin), Arc::new(PolicyRoles), Arc::new(TestClock(clock.clone())), Arc::new(StdIds), Arc::new(Actions), Arc::new(Triggers), Arc::new(jobs.clone()), Arc::new(work.clone())]);
    let mut p = Profile { name: "test".into(), enabled: cat.0.iter().map(|p| p.manifest().id).collect(), ..Default::default() };
    p.enabled.sort();
    p.grants.insert("@test/jobs".into(), vec!["emit".into()]);
    p.grants.insert("@nuah/actions".into(), ["jobs:jobs.add", "work:work.start", "work:work.do", "work:work.end"].map(|o| format!("call:@test/{o}")).to_vec());
    p.grants.insert("@test/work".into(), work.manifest().requires.capabilities);
    let mut g = Triggers.manifest().requires.capabilities;
    g.push("event:@test/jobs:jobs.added".into());
    p.grants.insert("@nuah/triggers".into(), g);
    p.settings.insert("@nuah/triggers".into(), json!({"per_hour": 5}));
    let core = Core::start(&Distribution { name: "test".into(), catalog: cat, profile: p }).unwrap_or_else(|e| panic!("{e:#?}"));
    let on = core.start_services().unwrap();
    Rig { core, jobs, work, clock, _on: on }
}
fn who(n: &str) -> Identity {
    Identity::new(n, n, &["member"])
}
impl Rig {
    fn call(&self, n: &str, op: &str, i: Value) -> Result<Value> {
        self.core.call_as(&who(n), op, i, None).map(|r| r.output)
    }
    fn save(&self, n: &str, more: Value) -> Value {
        self.try_save(n, more).unwrap()
    }
    fn try_save(&self, n: &str, more: Value) -> Result<Value> {
        let mut i = json!({"name": "Echo", "event": "jobs.added", "action": "jobs.add", "input": {"title": "after {title}"}});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.call(n, "triggers.save", i)
    }
    fn add(&self, n: &str, i: Value) {
        self.call(n, "jobs.add", i).unwrap();
    }
    /// What rules have added, once it has been quiet long enough for every rule to have looked.
    fn echoes(&self) -> Vec<String> {
        let (mut n, mut since) = (0, Instant::now());
        while since.elapsed() < Duration::from_millis(1500) {
            let now = self.jobs.0.lock().unwrap().len();
            if now != n {
                (n, since) = (now, Instant::now());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let mut v: Vec<String> = self.jobs.0.lock().unwrap().iter().filter(|j| j.contains(":after ")).cloned().collect();
        v.sort();
        v
    }
    fn only(&self, n: &str) -> Value {
        self.call(n, "triggers.list", json!({})).unwrap()["rules"][0].clone()
    }
}
fn reason(r: Result<Value>) -> String {
    let e = r.unwrap_err();
    e.reason.unwrap_or(e.key)
}

#[test]
fn words_are_put_in_once_and_conditions_look_past_capitals() {
    let w = json!({"title": "Pay {by}", "by": "ada"});
    assert_eq!(fill(&json!({"a": "x {title} y {none} {", "n": 3, "l": ["{by}"]}), &w), json!({"a": "x Pay {by} y {none} {", "n": 3, "l": ["ada"]}));
    let c = |f: &str, is: &str, v: &str| holds(&json!([{"field": f, "is": is, "value": v}]), &w);
    assert!(c("title", "contains", "PAY") && c("by", "is", " Ada ") && c("by", "is_not", "sam"));
    assert!(!c("title", "contains", "x") && !c("by", "is_not", "ada") && !c("by", "like", "ada"));
    assert!(holds(&json!([]), &w));
}

#[test]
fn a_number_is_compared_as_a_number_and_what_is_none_never_fits() {
    let w = json!({"cost": "10.5", "owed": "-3", "title": "milk", "empty": "", "odd": "NaN", "all": "inf"});
    let c = |f: &str, is: &str, v: &str| holds(&json!([{"field": f, "is": is, "value": v}]), &w);
    assert!(c("cost", "at_least", "9") && c("cost", "at_least", " 10.50 ") && c("cost", "at_most", "10.5") && c("owed", "at_most", "-2"));
    assert!(!c("cost", "at_least", "10.51") && !c("cost", "at_most", "9") && !c("owed", "at_least", "0"));
    for f in ["title", "empty", "odd", "all", "gone"] {
        assert!(!c(f, "at_least", "0") && !c(f, "at_most", "99"), "{f}");
    }
    assert!(!c("cost", "at_least", "much") && !c("cost", "at_least", "NaN") && !c("cost", "at_most", "inf"));
}

#[test]
fn when_it_happens_it_is_done_as_the_person_and_written_down_and_never_goes_in_circles() {
    let r = start();
    let rule = r.save("ada", json!({}));
    r.add("sam", json!({"title": "milk"}));
    // what the rule added is an Event of the same kind: it must not start the rule again
    assert_eq!(r.echoes(), ["ada:after milk"]);
    let h = r.call("ada", "actions.history", json!({"from_id": rule["id"]})).unwrap();
    assert_eq!((h["done"].as_array().unwrap().len(), &h["done"][0]["status"], &h["done"][0]["from"]), (1, &json!("done"), &json!("rule")));
    assert!(r.only("ada")["last"].is_i64());
}

#[test]
fn what_one_rule_does_starts_no_rule_of_anyone() {
    let r = start();
    r.save("ada", json!({}));
    r.save("sam", json!({}));
    r.add("ada", json!({"title": "milk"}));
    assert_eq!(r.echoes(), ["ada:after milk", "sam:after milk"]);
}

#[test]
fn only_what_the_person_may_see_and_what_the_rule_asks_for() {
    let r = start();
    r.save("sam", json!({"only": [{"field": "title", "is": "contains", "value": "invoice"}]}));
    r.add("ada", json!({"title": "Invoice secret", "room": "ada"}));
    r.add("ada", json!({"title": "milk"}));
    r.add("ada", json!({"title": "Invoice 7"}));
    assert_eq!(r.echoes(), ["sam:after Invoice 7"]);
}

#[test]
fn something_about_one_person_is_for_their_rules() {
    let r = start();
    r.save("ada", json!({"event": "jobs.mine"}));
    r.save("sam", json!({"event": "jobs.mine"}));
    r.add("ada", json!({"title": "milk", "for": "sam"}));
    assert_eq!(r.echoes(), ["sam:after milk"]);
}

#[test]
fn off_or_deleted_it_does_nothing_and_changed_it_does_the_new_thing() {
    let r = start();
    let off = r.save("ada", json!({}));
    assert_eq!(r.save("ada", json!({"id": off["id"], "enabled": false}))["state"], "off");
    let gone = r.save("ada", json!({"input": {"title": "after gone"}}));
    r.call("ada", "triggers.delete", json!({"id": gone["id"]})).unwrap();
    let new = r.save("ada", json!({}));
    r.save("ada", json!({"id": new["id"], "input": {"title": "after new"}}));
    r.add("sam", json!({"title": "milk"}));
    assert_eq!(r.echoes(), ["ada:after new"]);
}

#[test]
fn a_flood_is_held_and_said_once() {
    let r = start();
    let rule = r.save("ada", json!({}));
    for n in 0..12 {
        r.add("sam", json!({"title": n.to_string()}));
    }
    assert_eq!(r.echoes().len(), 5);
    let h = r.call("ada", "actions.history", json!({"from_id": rule["id"]})).unwrap();
    let skipped: Vec<&Value> = h["done"].as_array().unwrap().iter().filter(|d| d["status"] == "skipped").collect();
    assert_eq!(skipped.len(), 1, "{h}");
    // an hour later it goes on
    r.clock.advance(3_600_000);
    r.add("sam", json!({"title": "later"}));
    assert_eq!(r.echoes().len(), 6);
}

#[test]
fn the_yes_ends_and_saving_again_renews_it() {
    let r = start();
    let rule = r.save("ada", json!({}));
    r.clock.advance(181 * 86_400_000);
    r.add("sam", json!({"title": "milk"}));
    assert!(r.echoes().is_empty());
    assert_eq!(r.only("ada")["state"], "ended");
    assert_eq!(r.save("ada", json!({"id": rule["id"]}))["state"], "on");
    r.add("sam", json!({"title": "eggs"}));
    assert_eq!(r.echoes(), ["ada:after eggs"]);
}

#[test]
fn what_cannot_be_is_refused_and_a_rule_is_its_persons_alone() {
    let r = start();
    assert_eq!(reason(r.try_save("ada", json!({"event": "jobs.never"}))), "triggers.no_event");
    assert_eq!(reason(r.try_save("ada", json!({"only": [{"field": "colour", "is": "is", "value": "red"}]}))), "triggers.no_field");
    assert_eq!(reason(r.try_save("ada", json!({"input": {}}))), "actions.missing");
    for value in ["much", "1,000", "NaN"] {
        assert_eq!(reason(r.try_save("ada", json!({"only": [{"field": "size", "is": "at_least", "value": value}]}))), "triggers.no_number");
    }
    let id = r.save("ada", json!({}))["id"].clone();
    assert_eq!(r.call("sam", "triggers.list", json!({})).unwrap()["rules"], json!([]));
    assert_eq!(reason(r.call("sam", "triggers.delete", json!({"id": id}))), "kernel.not_found");
    assert_eq!(reason(r.call("sam", "triggers.pending", json!({}))), "kernel.denied");
    let e = r.call("ada", "triggers.events", json!({})).unwrap();
    assert_eq!((e["events"].as_array().unwrap().len(), &e["events"][0]["plugin"]), (2, &json!("@test/jobs")));
}

#[test]
fn a_rule_waits_for_a_number() {
    let r = start();
    r.save("sam", json!({"only": [{"field": "size", "is": "at_least", "value": "10"}, {"field": "size", "is": "at_most", "value": "20"}]}));
    for size in [json!(9), json!(10), json!(20.5), json!("12"), Value::Null] {
        r.add("ada", json!({"title": size.to_string(), "size": size}));
    }
    assert_eq!(r.echoes(), ["sam:after \"12\"", "sam:after 10"]);
}

#[test]
fn three_rules_in_a_ring_stop_after_the_first_also_when_their_work_goes_on_later() {
    let r = start();
    for (when, then) in [("after one", "after two"), ("after two", "after three"), ("after three", "after one")] {
        let rule = r.save("ada", json!({"only": [{"field": "title", "is": "is", "value": when}], "action": "work.start", "input": {"title": then}}));
        assert_eq!(rule["later"], json!(["work.do", "work.end"]));
    }
    r.add("sam", json!({"title": "after one"}));
    assert_eq!(r.echoes(), ["ada:after two", "sam:after one"]);
    assert_eq!(*r.work.ended.lock().unwrap(), ["ada"]);
    // someone's own work goes on starting them
    r.add("sam", json!({"title": "after three"}));
    assert_eq!(r.echoes().len(), 4);
}

#[test]
fn work_a_rule_started_stops_with_the_rule_and_does_no_more_than_was_said() {
    let r = start();
    r.work.held.store(true, Ordering::SeqCst);
    let rule = r.save("ada", json!({"action": "work.start"}));
    let greedy = r.save("ada", json!({"action": "work.greedy", "input": {}}));
    r.add("sam", json!({"title": "milk"}));
    let since = Instant::now();
    let failed = || r.call("ada", "actions.history", json!({"from_id": greedy["id"]})).unwrap()["done"][0]["status"] == "failed";
    while r.work.started.load(Ordering::SeqCst) == 0 || !failed() {
        assert!(since.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(20));
    }
    r.call("ada", "triggers.delete", json!({"id": rule["id"]})).unwrap();
    r.work.held.store(false, Ordering::SeqCst);
    assert_eq!(r.echoes(), [""; 0]);
    assert_eq!((&*r.work.ended.lock().unwrap(), r.work.started.load(Ordering::SeqCst)), (&vec!["kernel.delegation_ended".to_string()], 1));
}
