// SPDX-License-Identifier: Apache-2.0
//! The plugin starts beside the ones it needs, with what it asks for, also where the programs they speak to are not there.
use nuah_adapters::*;
use nuah_kernel::*;
use serde_json::json;
use std::sync::Arc;

fn core(may: fn(&str) -> bool) -> Core {
    let plugins: Vec<Arc<dyn Plugin>> = vec![
        Arc::new(AdapterMemory), Arc::new(PolicyRoles), Arc::new(AuthLocal), Arc::new(StdClock), Arc::new(StdIds), Arc::new(nuah_egress::Egress), Arc::new(nuah_walls::Walls),
        Arc::new(nuah_wall_light::WallLight), Arc::new(nuah_runtimes::Runtimes), Arc::new(nuah_runtime_python::RuntimePython), Arc::new(nuah_runtime_node::RuntimeNode),
        Arc::new(nuah_package_store::PackageStore::default()), Arc::new(nuah_run_limits::RunLimits::default()), Arc::new(nuah_code_runs::CodeRuns::default()), Arc::new(nuah_lambdas::Lambdas),
    ];
    let manifests: Vec<Manifest> = plugins.iter().map(|p| p.manifest()).collect();
    let mut p = Profile { name: "test".into(), enabled: manifests.iter().map(|m| m.id.clone()).collect(), ..Default::default() };
    for m in &manifests {
        p.grants.insert(m.id.clone(), nuah_kernel::asks(m, manifests.iter()).into_iter().map(|a| a.grant).filter(|g| may(g)).collect());
    }
    Core::start(&Distribution { name: "test".into(), catalog: Catalog(plugins), profile: p }).unwrap_or_else(|e| panic!("{e:#?}"))
}


#[test]
fn they_start_together_and_nothing_is_kept_when_nothing_can_run() {
    let core = core(|_| true);
    let ada = Identity::new("ada", "ada", &["member"]);
    let ask = |op: &str, i| core.call_as(&ada, op, i, None).map(|r| r.output);
    // the services were not started, so no run can begin; the version that was kept for it goes again
    let e = ask("lambdas.save", json!({"name": "a", "runtime": "python", "code": "def main(i): return 1"})).unwrap_err();
    assert_eq!(e.reason.as_deref(), Some("code_runs.stopping"));
    assert_eq!(ask("lambdas.list", json!({})).unwrap(), json!({"lambdas": []}));
}

/// Without the news of its end a version would be looked at for ever.
#[test]
fn nothing_is_kept_when_runs_may_not_tell_of_their_end() {
    let core = core(|g| g != "emit");
    let services = core.start_services().unwrap();
    let ada = Identity::new("ada", "ada", &["member"]);
    let e = core.call_as(&ada, "lambdas.save", json!({"name": "a", "runtime": "python", "code": "def main(i): return 1"}), None).unwrap_err();
    assert_eq!(e.reason.as_deref(), Some("code_runs.no_news"), "{e:?}");
    assert_eq!(core.call_as(&ada, "lambdas.list", json!({}), None).unwrap().output, json!({"lambdas": []}));
    services.stop();
}
