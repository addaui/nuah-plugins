// SPDX-License-Identifier: Apache-2.0
//! The plugins that run code start together, each with what it asks for. Where the programs they speak to are missing, nothing runs, and it says so.
use nuah_adapters::*;
use nuah_kernel::*;
use serde_json::json;
use std::sync::Arc;

fn core(may: fn(&str) -> bool) -> Core {
    let plugins: Vec<Arc<dyn Plugin>> = vec![
        Arc::new(AdapterMemory), Arc::new(PolicyRoles), Arc::new(AuthLocal), Arc::new(StdClock), Arc::new(StdIds), Arc::new(nuah_egress::Egress), Arc::new(nuah_walls::Walls),
        Arc::new(nuah_wall_light::WallLight), Arc::new(nuah_runtimes::Runtimes), Arc::new(nuah_runtime_python::RuntimePython), Arc::new(nuah_runtime_node::RuntimeNode),
        Arc::new(nuah_package_store::PackageStore::default()), Arc::new(nuah_run_limits::RunLimits::default()), Arc::new(nuah_files::Files), Arc::new(nuah_files::FilesDb), Arc::new(nuah_code_runs::CodeRuns::default()),
    ];
    let manifests: Vec<Manifest> = plugins.iter().map(|p| p.manifest()).collect();
    let mut p = Profile { name: "test".into(), enabled: manifests.iter().map(|m| m.id.clone()).collect(), ..Default::default() };
    for m in &manifests {
        p.grants.insert(m.id.clone(), nuah_kernel::asks(m, manifests.iter()).into_iter().map(|a| a.grant).filter(|g| may(g)).collect());
    }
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
