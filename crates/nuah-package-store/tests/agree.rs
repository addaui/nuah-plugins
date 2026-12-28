// SPDX-License-Identifier: Apache-2.0
//! The plugins that fetch packages start together, each with what it asks for, also where the programs they speak to are not there.
use nuah_adapters::*;
use nuah_kernel::*;
use serde_json::json;
use std::sync::Arc;

#[test]
fn they_start_together_and_say_what_is_missing() {
    let plugins: Vec<Arc<dyn Plugin>> = vec![
        Arc::new(AdapterMemory), Arc::new(PolicyRoles), Arc::new(AuthLocal), Arc::new(StdClock), Arc::new(StdIds), Arc::new(nuah_egress::Egress), Arc::new(nuah_walls::Walls),
        Arc::new(nuah_wall_light::WallLight), Arc::new(nuah_runtimes::Runtimes), Arc::new(nuah_runtime_python::RuntimePython), Arc::new(nuah_runtime_node::RuntimeNode),
        Arc::new(nuah_package_store::PackageStore::default()),
    ];
    let manifests: Vec<Manifest> = plugins.iter().map(|p| p.manifest()).collect();
    let mut p = Profile { name: "test".into(), enabled: manifests.iter().map(|m| m.id.clone()).collect(), ..Default::default() };
    for m in &manifests {
        p.grants.insert(m.id.clone(), nuah_kernel::asks(m, manifests.iter()).into_iter().map(|a| a.grant).collect());
    }
    let core = Core::start(&Distribution { name: "test".into(), catalog: Catalog(plugins), profile: p }).unwrap_or_else(|e| panic!("{e:#?}"));
    let root = Identity::new("root", "root", &["admin"]);
    let ask = |op: &str| core.call_as(&root, op, json!({}), None).map(|r| r.output);
    assert_eq!(ask("runtimes.list").unwrap(), json!({"runtimes": [{"id": "node", "title": "Node", "version": "24"}, {"id": "python", "title": "Python", "version": "3.13"}]}));
    assert_eq!(ask("packages.list").unwrap(), json!({"sets": []}));
    assert_eq!(ask("walls.about").unwrap_err().reason.as_deref(), Some("walls.no_answer"));
}
