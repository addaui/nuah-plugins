// SPDX-License-Identifier: Apache-2.0
//! A rule does one thing when something happens that its person may see, as that person, while their yes stands, and never goes in circles.
use nuah_actions::Actions;
use nuah_adapters::*;
use nuah_kernel::*;
use nuah_triggers::{fill, holds, Triggers};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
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
                    {"id": "jobs.added", "kind": "jobs.added", "title": "A job is added", "fields": [{"name": "title", "title": "Title", "path": "job.title"}, {"name": "by", "title": "By", "path": "by"}]},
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
            tx.emit("jobs.added", Audience::scope("jobs.room", i["room"].as_str().unwrap_or("all")), json!({"job": {"title": i["title"]}, "by": by, "for": i["for"]}))?;
            Ok(json!({}))
        });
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
    clock: Arc<FixedClock>,
    _on: Services,
}
fn start() -> Rig {
    let (jobs, clock) = (Jobs::default(), FixedClock::at(1_800_000_000_000));
    let cat = Catalog(vec![Arc::new(AdapterMemory), Arc::new(EverybodyPlugin), Arc::new(PolicyRoles), Arc::new(TestClock(clock.clone())), Arc::new(StdIds), Arc::new(Actions), Arc::new(Triggers), Arc::new(jobs.clone())]);
    let mut p = Profile { name: "test".into(), enabled: cat.0.iter().map(|p| p.manifest().id).collect(), ..Default::default() };
    p.enabled.sort();
    p.grants.insert("@test/jobs".into(), vec!["emit".into()]);
    p.grants.insert("@nuah/actions".into(), vec!["call:@test/jobs:jobs.add".into()]);
    let mut g = Triggers.manifest().requires.capabilities;
    g.push("event:@test/jobs:jobs.added".into());
    p.grants.insert("@nuah/triggers".into(), g);
    p.settings.insert("@nuah/triggers".into(), json!({"per_hour": 5}));
    let core = Core::start(&Distribution { name: "test".into(), catalog: cat, profile: p }).unwrap_or_else(|e| panic!("{e:#?}"));
    let on = core.start_services().unwrap();
    Rig { core, jobs, clock, _on: on }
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
    let id = r.save("ada", json!({}))["id"].clone();
    assert_eq!(r.call("sam", "triggers.list", json!({})).unwrap()["rules"], json!([]));
    assert_eq!(reason(r.call("sam", "triggers.delete", json!({"id": id}))), "kernel.not_found");
    assert_eq!(reason(r.call("sam", "triggers.pending", json!({}))), "kernel.denied");
    let e = r.call("ada", "triggers.events", json!({})).unwrap();
    assert_eq!((e["events"].as_array().unwrap().len(), &e["events"][0]["plugin"]), (2, &json!("@test/jobs")));
}
