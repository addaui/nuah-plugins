// SPDX-License-Identifier: Apache-2.0
//! The plugins that run code start together, each with what it asks for. Where the programs they speak to are missing, nothing runs, and it says so.
use nuah_adapters::*;
use nuah_kernel::*;
use serde_json::json;
use std::sync::Arc;

fn core(may: fn(&str) -> bool) -> Core {
    over(Arc::new(AdapterMemory), json!({}), may)
}
fn over(db: Arc<dyn Plugin>, settings: serde_json::Value, may: fn(&str) -> bool) -> Core {
    let base = db.manifest().id;
    let plugins: Vec<Arc<dyn Plugin>> = vec![
        db, Arc::new(PolicyRoles), Arc::new(AuthLocal), Arc::new(StdClock), Arc::new(StdIds), Arc::new(nuah_egress::Egress), Arc::new(nuah_walls::Walls),
        Arc::new(nuah_wall_light::WallLight), Arc::new(nuah_runtimes::Runtimes), Arc::new(nuah_runtime_python::RuntimePython), Arc::new(nuah_runtime_node::RuntimeNode),
        Arc::new(nuah_package_store::PackageStore::default()), Arc::new(nuah_run_limits::RunLimits::default()), Arc::new(nuah_files::Files), Arc::new(nuah_files::FilesDb), Arc::new(nuah_code_runs::CodeRuns::default()),
    ];
    let manifests: Vec<Manifest> = plugins.iter().map(|p| p.manifest()).collect();
    let mut p = Profile { name: "test".into(), enabled: manifests.iter().map(|m| m.id.clone()).collect(), ..Default::default() };
    for m in &manifests {
        p.grants.insert(m.id.clone(), nuah_kernel::asks(m, manifests.iter()).into_iter().map(|a| a.grant).filter(|g| may(g)).collect());
    }
    p.settings.insert(base, settings);
    Core::start(&Distribution { name: "test".into(), catalog: Catalog(plugins), profile: p }).unwrap_or_else(|e| panic!("{e:#?}"))
}

/// An instance from before it told of the end of a run did not give it that right. It starts all the same, and runs.
#[test]
fn without_the_right_to_tell_it_runs_all_the_same() {
    runs_and_says_what_is_missing(core(|g| g != "emit"));
}

#[test]
fn they_start_together_and_say_what_is_missing() {
    runs_and_says_what_is_missing(core(|_| true));
}

fn runs_and_says_what_is_missing(core: Core) {
    let ada = Identity::new("ada", "ada", &["member"]);
    let ask = |op: &str, i: serde_json::Value| core.call_as(&ada, op, i, None).map(|r| r.output);
    let code = json!({"runtime": "python", "code": "print(1)"});
    // without its service it takes nothing in
    assert_eq!(ask("code_runs.start", code.clone()).unwrap_err().reason.as_deref(), Some("code_runs.stopping"));
    let services = core.start_services().unwrap();
    let run = ask("code_runs.start", code).unwrap()["run"].clone();
    let look = || ask("code_runs.look", json!({"run": run, "wait_ms": 1000})).unwrap();
    let mut a = look();
    for _ in 0..50 {
        if a["state"] == "failed" {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        a = look();
    }
    // nobody answered before it began, so it is certain that nothing ran
    assert_eq!((&a["state"], &a["reason"]), (&json!("failed"), &json!("walls.no_answer")), "{a}");
    services.stop();
}

/// The operations a plugin keeps for itself, called the way it calls them.
fn itself() -> Identity {
    Identity::new("plugin:@nuah/code-runs", "", &["plugin:@nuah/code-runs"])
}
/// Write down a run that ended, without a room.
fn ended(core: &Core, id: &str, owner: &str, of: Option<&str>, state: &str, more: serde_json::Value) {
    let mut set = json!({"owner": owner, "state": state, "runtime": "python", "code_hash": "x", "limits": {}});
    if let Some(l) = of {
        (set["of"], set["how"]) = (json!({"by": "plugin:@nuah/lambdas", "id": l, "name": l, "version": 1}), json!("call"));
    }
    set.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    let mut first = set.clone();
    first["state"] = json!("working");
    for (new, set) in [(true, first), (false, set)] {
        core.call_as(&itself(), "code_runs.note", json!({"run": id, "set": set, "new": new}), None).unwrap_or_else(|e| panic!("{e:?}"));
    }
}
fn ids(v: &serde_json::Value) -> Vec<String> {
    let mut all: Vec<String> = v["runs"].as_array().unwrap().iter().map(|r| r["run"].as_str().unwrap().into()).collect();
    all.sort();
    all
}

/// Runs of kept code are many. They do not push the others out of a list, and each piece of kept code has a list of its own.
#[test]
fn a_list_can_be_of_one_kind_or_of_one_kept_code() {
    let core = core(|_| true);
    let ask = |who: &str, i: serde_json::Value| core.call_as(&Identity::new(who, who, &["member"]), "code_runs.list", i, None).map(|r| r.output);
    for (id, who, of) in [("a", "ada", None), ("b", "ada", Some("l1")), ("c", "ada", Some("l2")), ("d", "ada", Some("l1")), ("e", "bob", Some("l1"))] {
        ended(&core, id, who, of, "done", json!({}));
    }
    assert_eq!(ids(&ask("ada", json!({})).unwrap()), ["a", "b", "c", "d"]);
    assert_eq!(ids(&ask("ada", json!({"kind": "run"})).unwrap()), ["a"]);
    assert_eq!(ids(&ask("ada", json!({"kind": "kept"})).unwrap()), ["b", "c", "d"]);
    assert_eq!(ids(&ask("ada", json!({"of": "l1"})).unwrap()), ["b", "d"], "and never those of somebody else");
    let (two, all) = (ask("ada", json!({"limit": 2})).unwrap(), ask("ada", json!({"limit": 4})).unwrap());
    assert_eq!((ids(&two).len(), &two["more"], &all["more"]), (2, &json!(true), &json!(false)));
}

/// The numbers of an hour, one line for each kind. They stay when a run is deleted.
#[test]
fn what_ended_is_counted_once_and_stays_counted() {
    let core = core(|_| true);
    let as_ada = |op: &str, i: serde_json::Value| core.call_as(&Identity::new("ada", "ada", &["member"]), op, i, None).map(|r| r.output).unwrap();
    let times = |load: u64| json!({"times": {"wait": 9, "load": load, "run": 20, "reply": 3}, "memory_mb": load});
    ended(&core, "a", "ada", None, "done", times(100));
    ended(&core, "b", "ada", None, "failed", times(300));
    ended(&core, "c", "ada", None, "stopped", json!({}));
    ended(&core, "d", "ada", Some("l1"), "unknown", json!({}));
    ended(&core, "e", "bob", None, "done", times(7));
    // one that ended is not changed any more, so it is not counted again
    core.call_as(&itself(), "code_runs.note", json!({"run": "a", "set": {"state": "failed"}}), None).unwrap();
    let sum = |k: &str, kind: &str| as_ada("code_runs.stats", json!({"days": 1}))["counts"].as_array().unwrap().iter().filter(|c| c["kind"] == kind).map(|c| c[k].as_u64().unwrap()).sum::<u64>();
    let seen = || ["done", "failed", "stopped", "measured", "load", "run", "reply"].map(|k| sum(k, "run"));
    assert_eq!(seen(), [1, 1, 1, 2, 400, 40, 6]);
    assert_eq!((sum("failed", "kept"), sum("done", "kept")), (1, 0));
    as_ada("code_runs.remove", json!({"run": "a"}));
    assert_eq!(seen(), [1, 1, 1, 2, 400, 40, 6]);
}

/// What this plugin was before it counted: only its records.
struct Before;
impl Plugin for Before {
    fn manifest(&self) -> Manifest {
        let any = json!({"type": "object", "additionalProperties": true});
        serde_json::from_value(json!({"manifest": 2, "id": "@nuah/code-runs", "publisher": "nuah", "version": "0.4.0", "name": "Code runs", "description": "Runs, as they were", "namespaces": ["code_runs"],
            "permissions": {"code_runs.write": {"description": "Write", "default": ["admin"]}},
            "data": {"schema": serde_json::from_str::<serde_json::Value>(include_str!("version-4.json")).unwrap()},
            "operations": {"code_runs.put": {"kind": "command", "permission": "code_runs.write", "description": "Write", "input": any, "output": any, "effects": {"changes": "A record", "recovery": "irreversible", "retry": "safe"}}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.op("code_runs.put", |tx, i| {
            let mut body = json!({"owner": "ada", "runtime": "python", "code_hash": "x", "limits": {}, "asked": tx.now(), "until": tx.now() + 86_400_000});
            body.as_object_mut().unwrap().extend(i["body"].as_object().unwrap().clone());
            tx.put(nuah_code_runs::RUNS, i["id"].as_str().unwrap(), body, Expect::Absent)?;
            Ok(json!({}))
        });
    }
}

#[test]
fn runs_from_before_it_counted_are_sorted_and_counted_once() {
    let file = std::env::temp_dir().join(format!("code-runs-{}.db", std::process::id()));
    let clean = || ["", "-wal", "-shm"].iter().for_each(|e| drop(std::fs::remove_file(format!("{}{e}", file.display()))));
    clean();
    let at = json!({"path": file.display().to_string()});
    {
        let plugins: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterSqlite), Arc::new(PolicyRoles), Arc::new(AuthLocal), Arc::new(StdClock), Arc::new(StdIds), Arc::new(Before)];
        let mut p = Profile { name: "test".into(), enabled: plugins.iter().map(|p| p.manifest().id).collect(), ..Default::default() };
        p.settings.insert("@nuah/db-sqlite".into(), at.clone());
        let old = Core::start(&Distribution { name: "test".into(), catalog: Catalog(plugins), profile: p }).unwrap_or_else(|e| panic!("{e:#?}"));
        let of = json!({"by": "@nuah/lambdas", "id": "l1", "name": "weather", "version": 1});
        let mut all: Vec<(String, serde_json::Value)> = (0..450).map(|n| (format!("r{n}"), json!({"state": "done"}))).collect();
        all.extend([("k".into(), json!({"state": "failed", "of": of, "how": "call"})), ("open".into(), json!({"state": "working", "of": of, "how": "call", "began": true}))]);
        for (id, body) in all {
            old.call_as(&Identity::new("root", "root", &["admin"]), "code_runs.put", json!({"id": id, "body": body}), None).unwrap_or_else(|e| panic!("{e:?}"));
        }
    }
    for _ in 0..2 {
        // also when it starts a second time
        let core = over(Arc::new(AdapterSqlite), at.clone(), |_| true);
        let ask = |op: &str, i: serde_json::Value| core.call_as(&Identity::new("ada", "ada", &["member"]), op, i, None).map(|r| r.output).unwrap();
        let services = core.start_services().unwrap();
        for _ in 0..100 {
            if ask("code_runs.get", json!({"run": "open"}))["reason"] == "restarted" {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert_eq!(ids(&ask("code_runs.list", json!({"of": "l1"}))), ["k", "open"]);
        assert_eq!(ask("code_runs.list", json!({"kind": "run", "limit": 1000}))["runs"].as_array().unwrap().len(), 450);
        let counts = ask("code_runs.stats", json!({}))["counts"].clone();
        let sum = |k: &str, kind: &str| counts.as_array().unwrap().iter().filter(|c| c["kind"] == kind).map(|c| c[k].as_u64().unwrap()).sum::<u64>();
        assert_eq!((sum("done", "run"), sum("failed", "kept")), (450, 2));
        services.stop();
    }
    clean();
}
