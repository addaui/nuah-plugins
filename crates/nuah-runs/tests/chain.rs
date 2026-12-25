// SPDX-License-Identifier: Apache-2.0
//! Work that starts more work: one at a time, a follow-up and helpers under the one approval a person gave, runs that are only a record,
//! and runs whose process is gone or is stopping. No right is ever added to what the person approved.
use nuah_actions::Actions;
use nuah_adapters::*;
use nuah_kernel::*;
use nuah_runs::Runs;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Barrier, Mutex};
use std::time::{Duration, Instant};

const DAY: i64 = 24 * 60 * 60 * 1000;
const CALLS: [&str; 6] = ["runs.status", "runs.record", "runs.start", "runs.finish", "runs.create", "runs.cancel"];

/// The world of one test: what was worked on, what the calls inside answered, a clock that can be moved, and who has no account any more.
#[derive(Default)]
struct World {
    worked: Mutex<Vec<String>>,
    said: Mutex<Vec<(String, Result<Value>)>>,
    ahead: AtomicI64,
    gone: Mutex<Vec<String>>,
}
impl World {
    fn worked(&self) -> Vec<String> {
        self.worked.lock().unwrap().clone()
    }
    fn answer(&self, op: &str) -> Result<Value> {
        self.said.lock().unwrap().iter().find(|(o, _)| o == op).unwrap_or_else(|| panic!("{op} was not called")).1.clone()
    }
}

/// Work that does what its input says, step by step: call an operation, sleep, or wait until it is told that the process stops.
struct Work(Arc<World>);
impl Plugin for Work {
    fn manifest(&self) -> Manifest {
        let out = json!({"kind": "outbound", "permission": "work.use"});
        serde_json::from_value(json!({
            "id": "@test/work", "version": "1", "namespaces": ["work"],
            "requires": {"capabilities": CALLS.map(|o| format!("call:@nuah/runs:{o}"))},
            "permissions": {"work.use": {"default": ["member"]}},
            "operations": {"work.main": out, "work.helper": out, "work.other": out, "work.hand_over": {"kind": "command", "permission": "work.use"}}
        }))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        for name in ["work.main", "work.helper", "work.other"] {
            let w = self.0.clone();
            b.outbound(name, move |cx, i| {
                let run = i["run"].as_str().unwrap_or("").to_string();
                w.worked.lock().unwrap().push(format!("{name}:{}", i["input"]["name"].as_str().unwrap_or("")));
                for s in i["input"]["steps"].as_array().cloned().unwrap_or_default() {
                    if let Some(ms) = s["sleep"].as_u64() {
                        std::thread::sleep(Duration::from_millis(ms));
                    } else if s["until_stop"] == true {
                        let t = Instant::now();
                        while t.elapsed() < Duration::from_secs(8) {
                            let st = cx.call("runs.status", json!({"run": run}))?;
                            if st["stopping"] == true {
                                return Ok(json!({"interrupted": true, "cost": 0.25}));
                            }
                            if st["status"] != "running" {
                                return Ok(json!({"cost": 0.25}));
                            }
                            std::thread::sleep(Duration::from_millis(10));
                        }
                    } else {
                        let op = s["op"].as_str().unwrap();
                        let mut input = s["input"].clone();
                        if s["me"] == true {
                            input["run"] = json!(run);
                        }
                        let r = cx.call(op, input);
                        w.said.lock().unwrap().push((op.into(), r));
                    }
                }
                Ok(i["input"].get("answer").cloned().unwrap_or(json!({"cost": 0.5})))
            });
        }
        // what a product does: its own writes and the hand-over in one transaction
        b.op("work.hand_over", |tx, i| tx.call("runs.finish", json!({"run": i["run"], "status": "done", "cost": 0.1, "next": i["next"]})));
    }
}

struct Base(Arc<World>, &'static str);
impl Plugin for Base {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": format!("@test/{}", self.1), "version": "1", "fills": self.1})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(if self.1 == "auth" { PortImpl::Auth(Arc::new(People(self.0.clone()))) } else { PortImpl::Clock(Arc::new(Moved(self.0.clone()))) }))
    }
}
struct Moved(Arc<World>);
impl Clock for Moved {
    fn now(&self) -> Millis {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64 + self.0.ahead.load(Ordering::SeqCst)
    }
}
struct People(Arc<World>);
impl Auth for People {
    fn name(&self) -> &str {
        "people"
    }
    fn authenticate(&self, _: &dyn DbRead, credential: &str, _: Millis) -> Result<Option<Identity>> {
        Ok(Some(who(credential)))
    }
    fn person(&self, _: &dyn DbRead, subject: &str) -> Result<Option<Identity>> {
        Ok((!self.0.gone.lock().unwrap().iter().any(|g| g == subject)).then(|| who(subject)))
    }
}

/// A plugin that starts a run later, under an approval of its own, as a schedule does.
struct Later;
static LATER: Mutex<Option<Core>> = Mutex::new(None);
static LATER_ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
struct Nothing;
impl Service for Nothing {
    fn stop(self: Box<Self>) {
        *LATER.lock().unwrap() = None;
    }
}
impl Plugin for Later {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({
            "id": "@test/later", "version": "1", "namespaces": ["later"],
            "requires": {"capabilities": ["serve", "delegate", "call:@nuah/runs:runs.start"]},
            "permissions": {"later.use": {"default": ["member"]}},
            "operations": {"later.approve": {"kind": "command", "permission": "later.use"}, "later.fire": {"kind": "outbound", "permission": "later.use"}}
        }))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.op("later.approve", |tx, i| {
            let operations = i["operations"].as_array().unwrap().iter().map(|o| o.as_str().unwrap().to_string()).collect();
            let until = tx.now() + i["days"].as_i64().unwrap() * DAY;
            Ok(json!({"id": tx.delegate(NewDelegation { purpose: "Later".into(), operations, until })?}))
        });
        b.outbound("later.fire", |cx, i| cx.call("runs.start", i));
    }
    fn serve(&self, ctx: ServiceContext) -> Result<Option<Box<dyn Service>>> {
        *LATER.lock().unwrap() = Some(ctx.core);
        Ok(Some(Box::new(Nothing)))
    }
}

fn core(runs: Runs, extra: Vec<Arc<dyn Plugin>>, more: &[(&str, &[&str])]) -> (Core, Arc<World>) {
    core_with(runs, extra, more, json!({}))
}
fn core_with(runs: Runs, extra: Vec<Arc<dyn Plugin>>, more: &[(&str, &[&str])], settings: Value) -> (Core, Arc<World>) {
    let w = Arc::new(World::default());
    let mut cat = Catalog(vec![Arc::new(AdapterMemory), Arc::new(Base(w.clone(), "auth")), Arc::new(Base(w.clone(), "clock")), Arc::new(PolicyRoles), Arc::new(StdIds), Arc::new(runs), Arc::new(Work(w.clone()))]);
    cat.0.extend(extra);
    let mut p = Profile { name: "test".into(), enabled: cat.0.iter().map(|p| p.manifest().id).collect(), ..Default::default() };
    p.enabled.sort();
    p.grants.insert("@nuah/runs".into(), ["emit", "serve", "delegate"].map(String::from).to_vec());
    p.grants.insert("@test/work".into(), CALLS.map(|o| format!("call:@nuah/runs:{o}")).to_vec());
    p.settings.insert("@nuah/runs".into(), settings);
    for (plugin, grants) in more {
        p.grants.insert(plugin.to_string(), grants.iter().map(|g| g.to_string()).collect());
    }
    (Core::start(&Distribution { name: "test".into(), catalog: cat, profile: p }).unwrap_or_else(|p| panic!("start failed: {p:#?}")), w)
}
fn start() -> (Core, Services, Arc<World>) {
    let (c, w) = core(Runs::default(), vec![], &[]);
    let s = c.start_services().unwrap();
    (c, s, w)
}
fn who(n: &str) -> Identity {
    Identity::new(n, n, &["member"])
}
fn key(n: &str) -> Identity {
    Identity { via: Some("key-1".into()), ..who(n) }
}
fn call(c: &Core, w: &Identity, op: &str, input: Value) -> Result<Value> {
    c.call_as(w, op, input, None).map(|r| r.output)
}
fn begin(c: &Core, w: &Identity, input: Value) -> String {
    call(c, w, "runs.start", input).unwrap()["run"].as_str().unwrap().to_string()
}
fn get(c: &Core, w: &Identity, run: &str) -> Value {
    call(c, w, "runs.get", json!({"id": run})).unwrap()
}
fn reason<T: std::fmt::Debug>(r: Result<T>) -> String {
    let e = r.unwrap_err();
    e.reason.unwrap_or(e.key)
}
fn soon(what: &str, f: impl Fn() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(5), "not in time: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn ends(c: &Core, w: &Identity, run: &str, status: &str) -> Value {
    let t = Instant::now();
    loop {
        let g = get(c, w, run);
        if g["status"] == status {
            return g;
        }
        assert!(t.elapsed() < Duration::from_secs(5), "not {status}: {g}");
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn list(c: &Core, w: &Identity, i: Value) -> Vec<Value> {
    call(c, w, "runs.list", i).unwrap()["runs"].as_array().unwrap().clone()
}

#[test]
fn two_starts_at_the_same_moment_give_one_run() {
    let (c, _s, w) = start();
    let at = Barrier::new(8);
    let got: Vec<Result<Value>> = std::thread::scope(|s| {
        let all: Vec<_> = (0..8).map(|_| s.spawn(|| {
            at.wait();
            call(&c, &who("ada"), "runs.start", json!({"executor": "work.main", "ref": "room", "kind": "talk", "alone": true, "input": {"steps": [{"sleep": 400}]}}))
        })).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let run = got.iter().find_map(|r| r.as_ref().ok()).expect("one was started")["run"].clone();
    let refused: Vec<&Error> = got.iter().filter_map(|r| r.as_ref().err()).collect();
    assert_eq!(refused.len(), 7);
    assert!(refused.iter().all(|e| e.reason.as_deref() == Some("runs.already_running") && e.params["run"] == run), "each is told which one: {refused:?}");
    let again = |i: Value| {
        let mut all = json!({"executor": "work.main", "ref": "room", "kind": "talk", "alone": true});
        all.as_object_mut().unwrap().extend(i.as_object().unwrap().clone());
        call(&c, &who("ada"), "runs.start", all)
    };
    assert!(again(json!({"ref": "another"})).is_ok() && again(json!({"kind": "tidy"})).is_ok(), "one for each ref and kind");
    assert!(call(&c, &who("bob"), "runs.start", json!({"executor": "work.main", "ref": "room", "kind": "talk", "alone": true})).is_ok(), "and for each person");
    assert_eq!(reason(again(json!({"ref": ""}))), "kernel.invalid", "one of what?");
    ends(&c, &who("ada"), run.as_str().unwrap(), "done");
    assert!(again(json!({})).is_ok(), "free again");
    drop(w);
}

#[test]
fn a_stopped_run_holds_its_place_until_its_work_has_ended() {
    let (c, _s, _w) = start();
    let a = who("ada");
    let run = begin(&c, &a, json!({"executor": "work.main", "ref": "room", "alone": true, "input": {"steps": [{"sleep": 300}]}}));
    assert_eq!(call(&c, &a, "runs.cancel", json!({"run": run})).unwrap()["cancelled"], true);
    assert_eq!(reason(call(&c, &a, "runs.start", json!({"executor": "work.main", "ref": "room", "alone": true}))), "runs.already_running", "its last step is still going on");
    soon("free", || call(&c, &a, "runs.start", json!({"executor": "work.main", "ref": "room", "alone": true})).is_ok());
    assert_eq!(get(&c, &a, &run)["cost"], 0.5, "what it used before the stop is kept");
}

#[test]
fn a_follow_up_runs_under_the_same_approval_and_ends_with_it() {
    let (c, _s, w) = start();
    let a = who("ada");
    let slow = json!({"name": "second", "steps": [{"sleep": 400}, {"op": "runs.record", "me": true, "input": {"kind": "late"}}, {"sleep": 1}]});
    let first = begin(&c, &a, json!({"executor": "work.main", "ref": "room", "kind": "talk", "alone": true, "input": {"name": "first", "steps": [{"sleep": 200}, {"op": "work.hand_over", "me": true, "input": {"next": {"input": slow, "meta": {"n": 2}}}}]}}));
    // most of the approval's week is over when the second begins (and the clock's first look, which would find silence, is behind us)
    std::thread::sleep(Duration::from_millis(100));
    w.ahead.store(6 * DAY, Ordering::SeqCst);
    let done = ends(&c, &a, &first, "done");
    let second = done["next"].as_str().expect("it names what came after").to_string();
    let g = get(&c, &a, &second);
    assert_eq!((&g["ref"], &g["kind"], &g["executor"], &g["meta"]["n"]), (&json!("room"), &json!("talk"), &json!("work.main"), &json!(2)));
    assert_eq!(done["cost"], 0.1, "what the first said when it ended stays");
    soon("the second works", || w.worked() == ["work.main:first", "work.main:second"]);
    w.ahead.store(7 * DAY + 60_000, Ordering::SeqCst);
    soon("its call was refused", || w.said.lock().unwrap().iter().any(|(o, _)| o == "runs.record"));
    assert_eq!(reason(w.answer("runs.record")), "kernel.delegation_ended", "a day later, not a week later");
    ends(&c, &a, &second, "interrupted");
}

#[test]
fn only_the_work_itself_hands_over_and_only_to_what_was_approved() {
    let (c, _s, w) = start();
    let a = who("ada");
    let run = begin(&c, &a, json!({"executor": "work.main", "ref": "r", "input": {"steps": [
        {"op": "work.hand_over", "me": true, "input": {"next": {"executor": "work.other"}}}, {"sleep": 300}]}}));
    soon("tried", || !w.said.lock().unwrap().is_empty());
    assert_eq!(reason(w.answer("work.hand_over")), "runs.not_approved");
    for i in [&key("ada"), &a] {
        assert_eq!(reason(call(&c, i, "runs.finish", json!({"run": run, "status": "done", "next": {"input": {"name": "sneaked"}}}))), "runs.not_approved", "an approval is not lent to who holds a key");
    }
    assert_eq!(get(&c, &a, &run)["status"], "running", "a refused hand-over changes nothing");
    ends(&c, &a, &run, "done");
    // a run the person stopped is followed by nothing
    let run = begin(&c, &a, json!({"executor": "work.main", "input": {"steps": [{"sleep": 150}, {"op": "runs.finish", "me": true, "input": {"status": "done", "next": {"input": {"name": "after the stop"}}}}]}}));
    call(&c, &a, "runs.cancel", json!({"run": run})).unwrap();
    soon("tried", || w.said.lock().unwrap().iter().any(|(o, _)| o == "runs.finish"));
    assert_eq!(reason(w.answer("runs.finish")), "runs.not_running");
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(w.worked(), ["work.main:", "work.main:"]);
    assert_eq!(get(&c, &a, &run)["status"], "cancelled");
}

#[test]
fn an_account_closed_between_two_runs_starts_nothing() {
    let (c, _s, w) = start();
    let a = who("ada");
    let first = begin(&c, &a, json!({"executor": "work.main", "ref": "r", "input": {"name": "first", "steps": [{"op": "work.hand_over", "me": true, "input": {"next": {"input": {"name": "second"}}}}, {"sleep": 200}]}}));
    let second = ends(&c, &a, &first, "done")["next"].as_str().unwrap().to_string();
    w.gone.lock().unwrap().push("ada".into());
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(w.worked(), ["work.main:first"]);
    ends(&c, &a, &second, "interrupted");
    w.gone.lock().unwrap().clear();
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(w.worked(), ["work.main:first"], "nor when the account comes back, until the person says so");
    call(&c, &a, "runs.resume", json!({"run": second})).unwrap();
    ends(&c, &a, &second, "done");
}

#[test]
fn a_helper_runs_only_when_the_person_approved_it_with_the_first() {
    let (c, _s, w) = start();
    let a = who("ada");
    let help = |op: &str| json!({"op": "runs.start", "input": {"executor": op, "ref": "help", "input": {"name": "h"}}});
    let run = begin(&c, &a, json!({"executor": "work.main", "helpers": ["work.helper"], "input": {"steps": [help("work.helper"), {"sleep": 200}]}}));
    ends(&c, &a, &run, "done");
    assert_eq!(w.worked(), ["work.main:", "work.helper:h"]);
    let helper = &list(&c, &a, json!({"ref": "help"}))[0];
    assert_eq!((&helper["parent"], &helper["status"], &helper["cost"]), (&json!(run), &json!("done"), &json!(0.5)));
    // not named: the first work itself, a second copy of it, or a helper's own wish for more
    for (helpers, step) in [(json!([]), help("work.helper")), (json!(["work.helper"]), help("work.main")), (json!(["work.helper"]), help("work.other")),
        (json!(["work.helper"]), json!({"op": "runs.start", "input": {"executor": "work.helper", "helpers": ["work.other"]}}))] {
        w.said.lock().unwrap().clear();
        let run = begin(&c, &a, json!({"executor": "work.main", "helpers": helpers, "input": {"steps": [step]}}));
        ends(&c, &a, &run, "done");
        assert_eq!(reason(w.answer("runs.start")), "runs.not_approved", "{step}");
    }
    assert_eq!(w.worked().iter().filter(|x| !x.starts_with("work.main")).count(), 1);
    assert_eq!(reason(call(&c, &a, "runs.start", json!({"executor": "work.main", "helpers": ["nobody.has_this"]}))), "kernel.not_found");
    assert_eq!(call(&c, &key("ada"), "runs.start", json!({"executor": "work.main", "helpers": ["work.helper"]})).unwrap_err().category, Category::Denied);
}

#[test]
fn a_helper_ends_with_the_work_it_helps_and_says_what_it_used() {
    let (c, _s, _w) = start();
    let a = who("ada");
    let help = json!({"op": "runs.start", "input": {"executor": "work.helper", "ref": "help", "input": {"steps": [{"until_stop": true}]}}});
    let run = begin(&c, &a, json!({"executor": "work.main", "helpers": ["work.helper"], "input": {"steps": [help, {"sleep": 50}]}}));
    ends(&c, &a, &run, "done");
    let id = list(&c, &a, json!({"ref": "help"}))[0]["id"].as_str().unwrap().to_string();
    soon("its cost is known", || get(&c, &a, &id)["cost"] == 0.25);
    assert_eq!(get(&c, &a, &id)["status"], "cancelled");
    assert_eq!(get(&c, &a, &run)["status"], "done", "the first keeps its own end");
    // stopping the first stops its helper too
    let help = json!({"op": "runs.start", "input": {"executor": "work.helper", "ref": "help2", "input": {"steps": [{"until_stop": true}]}}});
    let run = begin(&c, &a, json!({"executor": "work.main", "helpers": ["work.helper"], "input": {"steps": [help, {"until_stop": true}]}}));
    soon("helping", || !list(&c, &a, json!({"ref": "help2"})).is_empty());
    call(&c, &a, "runs.cancel", json!({"run": run})).unwrap();
    assert_eq!(list(&c, &a, json!({"ref": "help2"}))[0]["status"], "cancelled");
}

#[test]
fn a_run_that_is_only_a_record_needs_no_approval_and_starts_nothing() {
    let (c, _s, w) = start();
    let made = call(&c, &key("ada"), "runs.create", json!({"kind": "question", "ref": "q", "meta": {"n": 1}})).unwrap();
    assert!(made.get("delegation").is_none(), "{made}");
    let (a, run) = (who("ada"), made["run"].as_str().unwrap().to_string());
    assert_eq!((&get(&c, &a, &run)["status"], &get(&c, &a, &run)["executor"]), (&json!("running"), &Value::Null));
    assert_eq!(reason(call(&c, &a, "runs.finish", json!({"run": run, "status": "done", "next": {}}))), "runs.not_approved", "nothing was approved, so nothing follows");
    call(&c, &key("ada"), "runs.finish", json!({"run": run, "status": "done", "cost": 0.2, "usage": {"input": 1}})).unwrap();
    assert_eq!((&get(&c, &a, &run)["status"], &get(&c, &a, &run)["cost"]), (&json!("done"), &json!(0.2)));
    assert!(call(&c, &a, "runs.create", json!({"helpers": ["work.helper"]})).is_err(), "a record has no helpers");
    assert!(call(&c, &a, "runs.start", json!({"kind": "x"})).is_err(), "and cannot be started");
    // inside a run too, where a new approval would be refused
    let run = begin(&c, &a, json!({"executor": "work.main", "input": {"steps": [{"op": "runs.create", "input": {"kind": "aside"}}]}}));
    ends(&c, &a, &run, "done");
    assert!(w.answer("runs.create").is_ok());
}

#[test]
fn a_dead_run_is_settled_with_nobody_signed_in() {
    let (c, w) = core(Runs::as_left_by("a-process-that-is-gone"), vec![], &[]);
    let (a, z) = (who("ada"), who("zoe"));
    let made = |p: &Identity, i: Value| call(&c, p, "runs.create", i).unwrap()["run"].as_str().unwrap().to_string();
    let run = made(&a, json!({"executor": "work.main", "ref": "r", "alone": true}));
    let note = made(&a, json!({"kind": "question"}));
    let closed = made(&z, json!({"executor": "work.main"}));
    w.gone.lock().unwrap().push("zoe".into());
    let before = c.pulse_now().unwrap();
    let _s = c.start_services().unwrap();
    soon("settled", || c.pulse(&a, Some(&before), 100).unwrap().events.iter().any(|e| e.kind == "runs.event" && e.data["kind"] == "run.interrupted" && e.data["run"] == run.as_str()));
    let g = get(&c, &a, &run);
    assert_eq!((&g["status"], g["finished"].is_i64()), (&json!("interrupted"), true), "stored so, not only shown so");
    assert_eq!(get(&c, &a, &note)["status"], "interrupted");
    assert_eq!(get(&c, &z, &closed)["status"], "interrupted");
    assert!(w.worked().is_empty(), "nothing was started again by itself");
    // the clock's own operations are nobody else's
    for (op, i) in [("runs.stale", json!({})), ("runs.drop", json!({"run": run}))] {
        assert_eq!(call(&c, &Identity::new("root", "root", &["admin", "member"]), op, i).unwrap_err().category, Category::Denied, "{op}");
    }
}

#[test]
fn an_interrupted_run_is_resumed_once_and_not_beside_another() {
    let (c, w) = core(Runs::as_left_by("a-process-that-is-gone"), vec![], &[]);
    let a = who("ada");
    let slow = json!({"steps": [{"sleep": 300}]});
    let run = call(&c, &a, "runs.create", json!({"executor": "work.main", "ref": "r", "alone": true, "input": slow})).unwrap()["run"].clone();
    let _s = c.start_services().unwrap();
    let at = Barrier::new(4);
    let ok = std::thread::scope(|s| {
        let all: Vec<_> = (0..4).map(|_| s.spawn(|| {
            at.wait();
            call(&c, &a, "runs.resume", json!({"run": run})).is_ok()
        })).collect();
        all.into_iter().map(|t| t.join().unwrap()).filter(|x| *x).count()
    });
    assert_eq!(ok, 1);
    let other = call(&c, &a, "runs.create", json!({"executor": "work.main", "ref": "r", "input": {}})).unwrap()["run"].clone();
    assert_eq!(reason(call(&c, &a, "runs.reopen", json!({"run": run}))), "runs.not_interrupted");
    ends(&c, &a, run.as_str().unwrap(), "done");
    assert_eq!(w.worked().len(), 1);
    // `other` was left by a process that is gone: it is no reason to refuse, and asking settles it
    assert!(call(&c, &a, "runs.start", json!({"executor": "work.main", "ref": "r", "alone": true, "input": slow})).is_ok());
    assert_eq!(get(&c, &a, other.as_str().unwrap())["status"], "interrupted");
}

#[test]
fn work_that_says_nothing_for_half_an_hour_is_over_and_a_helper_that_speaks_keeps_it_going() {
    let (c, _s, w) = start();
    let a = who("ada");
    let speak = json!({"op": "runs.start", "input": {"executor": "work.helper", "ref": "help", "input": {"steps": [{"sleep": 200}, {"op": "runs.record", "me": true, "input": {"kind": "step"}}, {"sleep": 600}]}}});
    let run = begin(&c, &a, json!({"executor": "work.main", "helpers": ["work.helper"], "input": {"steps": [speak, {"sleep": 800}]}}));
    soon("helping", || w.worked().len() == 2);
    w.ahead.store(20 * 60_000, Ordering::SeqCst);
    soon("spoken", || w.said.lock().unwrap().iter().any(|(o, _)| o == "runs.record"));
    w.ahead.store(40 * 60_000, Ordering::SeqCst);
    assert_eq!(call(&c, &a, "runs.settle", json!({})).unwrap()["ended"], 0);
    w.ahead.store(60 * 60_000, Ordering::SeqCst);
    assert_eq!(call(&c, &a, "runs.settle", json!({})).unwrap()["ended"], 2);
    assert_eq!(get(&c, &a, &run)["status"], "interrupted");
}

#[test]
fn work_is_told_that_the_process_stops_and_can_go_on_later() {
    let (c, s, w) = start();
    let a = who("ada");
    let run = begin(&c, &a, json!({"executor": "work.main", "input": {"steps": [{"until_stop": true}]}}));
    soon("at work", || w.worked().len() == 1);
    assert_eq!(call(&c, &a, "runs.status", json!({"run": run})).unwrap(), json!({"status": "running", "stopping": false}));
    let t = Instant::now();
    s.stop();
    assert!(t.elapsed() < Duration::from_secs(3), "it did not wait for the work to be cut off: {:?}", t.elapsed());
    let g = get(&c, &a, &run);
    assert_eq!((&g["status"], &g["cost"]), (&json!("interrupted"), &json!(0.25)));
    assert!(call(&c, &a, "runs.start", json!({"executor": "work.main"})).is_err(), "nothing new begins");
}

#[test]
fn the_status_is_looked_at_before_the_limit() {
    let (c, _s, _w) = start();
    let a = who("ada");
    let old = begin(&c, &a, json!({"executor": "work.main", "ref": "r", "input": {"steps": [{"sleep": 600}]}}));
    for _ in 0..3 {
        std::thread::sleep(Duration::from_millis(3));
        let n = begin(&c, &a, json!({"executor": "work.main", "ref": "r"}));
        ends(&c, &a, &n, "done");
    }
    let running = list(&c, &a, json!({"ref": "r", "status": "running", "limit": 1}));
    assert_eq!(running.iter().map(|r| r["id"].as_str().unwrap()).collect::<Vec<_>>(), [old.as_str()]);
    assert_eq!(list(&c, &a, json!({"ref": "r", "status": "done", "limit": 2})).len(), 2);
    assert_eq!(list(&c, &a, json!({"ref": "r", "limit": 2})).len(), 2);
}

#[test]
fn a_run_started_under_another_plugins_approval_stays_inside_it() {
    let _one = LATER_ONE_AT_A_TIME.lock().unwrap();
    let (c, w) = core(Runs::default(), vec![Arc::new(Later)], &[("@test/later", &["serve", "delegate", "call:@nuah/runs:runs.start"])]);
    let _s = c.start_services().unwrap();
    let a = who("ada");
    let fire = |operations: Value, days: i64| {
        let id = call(&c, &a, "later.approve", json!({"operations": operations, "days": days})).unwrap()["id"].as_str().unwrap().to_string();
        let later = LATER.lock().unwrap().clone().unwrap();
        later.call_delegated(&id, "later.fire", json!({"executor": "work.main", "ref": "later"}))
    };
    assert_eq!(fire(json!(["later.fire"]), 30).unwrap_err().category, Category::Denied, "a yes to a schedule is no yes to the work it starts");
    assert!(list(&c, &a, json!({})).is_empty() && w.worked().is_empty(), "nothing is left of it");
    let run = fire(json!(["later.fire", "work.main", "runs.finish"]), 30).unwrap()["run"].as_str().unwrap().to_string();
    ends(&c, &a, &run, "done");
}

#[test]
fn starting_and_stopping_are_offered_as_actions_for_the_work_the_operator_lists() {
    let grants: &[(&str, &[&str])] = &[("@nuah/actions", &["call:@nuah/runs:runs.begin", "call:@nuah/runs:runs.cancel", "call:@nuah/runs:runs.finish"])];
    let (c, w) = core_with(Runs::default(), vec![Arc::new(Actions)], grants, json!({"startable": [{"executor": "work.main", "title": "Main work"}]}));
    let _s = c.start_services().unwrap();
    let a = who("ada");
    let l = call(&c, &a, "actions.list", json!({})).unwrap();
    assert_eq!(l["actions"].as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap()).collect::<Vec<_>>(), ["runs.start", "runs.stop"]);
    assert_eq!(call(&c, &a, "runs.startable", json!({})).unwrap()["work"][0]["title"], "Main work");
    let run = |i: Value| call(&c, &a, "actions.run", json!({"action": "runs.start", "input": i})).unwrap();
    assert_eq!(run(json!({"executor": "work.other"}))["status"], "failed", "an action is no way to every operation");
    assert_eq!(run(json!({"executor": "work.main", "ref": "by action", "text": "hello"}))["status"], "done");
    let id = list(&c, &a, json!({"ref": "by action"}))[0]["id"].as_str().unwrap().to_string();
    assert_eq!(call(&c, &a, "runs.input", json!({"run": id})).unwrap()["input"], json!({"text": "hello"}));
    ends(&c, &a, &id, "done");
    assert_eq!(w.worked(), ["work.main:"]);
    assert_eq!(call(&c, &a, "actions.run", json!({"action": "runs.stop", "input": {"run": id}})).unwrap()["status"], "done");
    // nothing is offered until the operator lists it
    let (c, _w) = core(Runs::default(), vec![Arc::new(Actions)], grants);
    let _s = c.start_services().unwrap();
    assert_eq!(call(&c, &a, "actions.run", json!({"action": "runs.start", "input": {"executor": "work.main"}})).unwrap()["status"], "failed");
}

/// A product that offers its work as an action and says what the work goes on to do later.
struct Offer;
impl Plugin for Offer {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({
            "id": "@test/offer", "version": "1", "namespaces": ["offer"],
            "requires": {"extension_points": ["actions.action@^1"], "capabilities": ["call:@nuah/runs:runs.start"]},
            "permissions": {"offer.use": {"default": ["member"]}},
            "provides": [{"extension_point": "actions.action", "operations": ["offer.start", "offer.work"], "data": {"actions": [
                {"id": "offer.start", "operation": "offer.start", "title": "Work", "later": ["offer.work", "runs.finish"]}]}}],
            "operations": {"offer.start": {"kind": "outbound", "permission": "offer.use"}, "offer.work": {"kind": "outbound", "permission": "offer.use", "description": "Do the work"}}
        }))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("actions.action", |_, _| Ok(json!({})));
        b.outbound("offer.start", |cx, _| cx.call("runs.start", json!({"executor": "offer.work", "ref": "offered"})));
        b.outbound("offer.work", |_, _| Ok(json!({"cost": 0.5})));
    }
}

#[test]
fn an_action_whose_work_is_a_run_is_done_later_under_a_yes_that_ends_soon() {
    let _one = LATER_ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let (c, _w) = core(Runs::default(), vec![Arc::new(Actions), Arc::new(Offer), Arc::new(Later)], &[
        ("@nuah/actions", &["call:@nuah/runs:runs.begin", "call:@nuah/runs:runs.cancel", "call:@nuah/runs:runs.finish", "call:@test/offer:offer.start", "call:@test/offer:offer.work"]),
        ("@test/offer", &["call:@nuah/runs:runs.start"]),
        ("@test/later", &["serve", "delegate", "call:@nuah/runs:runs.start"])]);
    let _s = c.start_services().unwrap();
    let a = who("ada");
    let later = call(&c, &a, "actions.check", json!({"action": "offer.start"})).unwrap()["later"].clone();
    let later: Vec<&str> = later.as_array().unwrap().iter().map(|l| l["operation"].as_str().unwrap()).collect();
    assert_eq!(later, ["offer.work", "runs.finish"]);
    let fire = |more: &[&str]| {
        let operations = [&["later.fire"], more].concat();
        let id = call(&c, &a, "later.approve", json!({"operations": operations, "days": 1})).unwrap()["id"].as_str().unwrap().to_string();
        let core = LATER.lock().unwrap().clone().unwrap();
        core.call_delegated(&id, "later.fire", json!({"executor": "offer.work", "ref": "offered"}))
    };
    assert_eq!(fire(&["offer.work"]).unwrap_err().category, Category::Denied, "without the end of a run there is no run");
    let run = fire(&later).unwrap()["run"].as_str().unwrap().to_string();
    assert_eq!(ends(&c, &a, &run, "done")["cost"], 0.5);
}

/// All that is kept of a person's runs, as one text.
fn kept(c: &Core, w: &Identity) -> String {
    let mut all = String::new();
    for r in list(c, w, json!({})) {
        for op in ["runs.input", "runs.events"] {
            all += &call(c, w, op, json!({"run": r["id"]})).unwrap().to_string();
        }
        all += &r.to_string();
    }
    all
}

#[test]
fn words_are_erased_from_every_run_of_the_person_and_of_nobody_else() {
    let (c, _s, _w) = start();
    let (a, b) = (who("ada"), who("ben"));
    let secret = "The key is under the \"blue\" pot\nby the door";
    let words = json!({"text": format!("Noted: {secret}."), "deep": [{"flat": "The key is under the \"blue\" pot by the door", "coded": json!({"said": secret}).to_string()}]});
    let run = |w: &Identity| {
        let say = json!({"op": "runs.record", "me": true, "input": {"kind": "step", "data": words}});
        let help = json!({"op": "runs.start", "input": {"executor": "work.helper", "ref": "help", "input": {"name": secret, "steps": [say, {"until_stop": true}]}}});
        begin(&c, w, json!({"executor": "work.main", "ref": "main", "helpers": ["work.helper"], "meta": {"about": secret}, "input": {"steps": [say, help, {"until_stop": true}]}}))
    };
    let (mine, theirs) = (run(&a), run(&b));
    // one that has ended, with what went wrong
    let failed = call(&c, &a, "runs.create", json!({"kind": "note"})).unwrap()["run"].clone();
    call(&c, &a, "runs.finish", json!({"run": failed, "status": "failed", "error": format!("cannot read {secret}")})).unwrap();
    for w in [&a, &b] {
        soon("the helper said it", || list(&c, w, json!({"ref": "help"})).first().is_some_and(|h| call(&c, w, "runs.events", json!({"run": h["id"]})).unwrap().to_string().contains("step")));
    }
    let before = kept(&c, &b);
    let n = call(&c, &a, "runs.erase", json!({"texts": ["not there", secret]})).unwrap();
    assert!(n["changed"].as_u64().unwrap() >= 5, "{n}");
    let left = kept(&c, &a);
    assert!(!left.contains("blue") && left.contains("Noted: [erased]."), "{left}");
    assert!(left.contains("cannot read [erased]"), "{left}");
    assert_eq!(kept(&c, &b), before, "another person's runs are theirs");
    // the work goes on, and can still be stopped and ended
    assert_eq!(get(&c, &a, &mine)["status"], "running");
    call(&c, &a, "runs.cancel", json!({"run": mine})).unwrap();
    ends(&c, &a, &mine, "cancelled");
    soon("its cost is known", || get(&c, &a, &mine)["cost"] == 0.25);
    call(&c, &b, "runs.cancel", json!({"run": theirs})).unwrap();
    assert_eq!(call(&c, &a, "runs.erase", json!({"texts": [secret]})).unwrap()["changed"], 0, "nothing is left to change");
}

#[test]
fn a_log_that_was_cut_short_in_the_middle_of_the_words_keeps_no_beginning_of_them() {
    let (c, _s, _w) = start();
    let a = who("ada");
    let run = call(&c, &a, "runs.create", json!({})).unwrap()["run"].clone();
    let say = |text: &str| call(&c, &a, "runs.record", json!({"run": run, "kind": "step", "data": {"text": text}})).map(|_| ()).unwrap();
    say("Result: The spare key hangs in the ha");
    say("Result: The spare key hangs in the ha…");
    say("The spare room is free");
    say("Is it The");
    call(&c, &a, "runs.erase", json!({"texts": ["The spare key hangs in the hall"]})).unwrap();
    let said: Vec<Value> = call(&c, &a, "runs.events", json!({"run": run})).unwrap()["events"].as_array().unwrap().iter().skip(1).map(|e| e["data"]["text"].clone()).collect();
    assert_eq!(said, ["Result: [erased]", "Result: [erased]", "The spare room is free", "Is it The"]);
}

#[test]
fn a_log_of_any_length_is_erased_and_names_stay_as_they_are() {
    let (c, _s, _w) = start();
    let a = who("ada");
    let run = call(&c, &a, "runs.create", json!({"kind": "tidy", "ref": "tidy"})).unwrap()["run"].clone();
    for n in 0..450 {
        call(&c, &a, "runs.record", json!({"run": run, "kind": "tidy", "data": {"tidy": format!("tidy {n}")}})).unwrap();
    }
    assert_eq!(call(&c, &a, "runs.erase", json!({"texts": ["tidy", "erased"]})).unwrap()["changed"], 450);
    let events = call(&c, &a, "runs.events", json!({"run": run})).unwrap()["events"].as_array().unwrap().clone();
    assert!(events[1..].iter().enumerate().all(|(n, e)| e["kind"] == "tidy" && e["data"]["tidy"] == format!("[erased] {n}")), "{:?}", events.last());
    let r = &list(&c, &a, json!({"ref": "tidy", "kind": "tidy"}))[0];
    assert_eq!(r["id"], run);
    call(&c, &a, "runs.erase", json!({"texts": ["erased"]})).unwrap();
    assert_eq!(call(&c, &a, "runs.events", json!({"run": run})).unwrap()["events"][1]["data"]["tidy"], "[erased] 0", "the mark itself is not erased again");
}

#[test]
fn a_text_too_short_to_mean_anything_is_refused_and_nothing_is_erased() {
    let (c, _s, _w) = start();
    let a = who("ada");
    let run = call(&c, &a, "runs.create", json!({"input": {"text": "the blue pot"}})).unwrap()["run"].clone();
    for texts in [json!(["blue pot", "the"]), json!(["blue pot", "   a   "]), json!(["blue pot", ""]), json!([]), json!(vec!["blue pot"; 101])] {
        assert_eq!(call(&c, &a, "runs.erase", json!({"texts": texts})).unwrap_err().category, Category::Invalid, "{texts}");
    }
    assert_eq!(call(&c, &a, "runs.input", json!({"run": run})).unwrap()["input"]["text"], "the blue pot");
}
