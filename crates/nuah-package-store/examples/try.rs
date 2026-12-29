// SPDX-License-Identifier: Apache-2.0
//! Runs one file with packages, twice: the first time they are fetched, the second time they are there. `hand` and `nuah-gate` must be
//! running (NUAH_HAND_SOCKET, NUAH_GATE_SOCKET). Usage: `try <file.py|file.js> <package>...`
use base64::{engine::general_purpose::STANDARD, Engine};
use nuah_adapters::*;
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Instant;

/// Stands where the plugin that runs code will stand.
struct Runs;
impl Plugin for Runs {
    fn manifest(&self) -> Manifest {
        let may = ["package-store:packages.ready", "walls:walls.start", "walls:walls.follow", "walls:walls.remove"].map(|o| format!("call:@nuah/{o}"));
        serde_json::from_value(json!({"id": "@nuah/code-runs", "version": "1", "namespaces": ["runs"], "requires": {"capabilities": may}, "operations": {"runs.ask": {"kind": "outbound"}}})).expect("a valid manifest")
    }
    fn bind(&self, b: &mut Bindings) {
        b.outbound("runs.ask", |cx, i| cx.call_as_self(i["op"].as_str().unwrap_or(""), i["input"].clone()));
    }
}

fn main() {
    if let Err(e) = go() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
fn go() -> std::result::Result<(), String> {
    let mut asked = std::env::args().skip(1);
    let file = asked.next().ok_or("which file?")?;
    let packages: Vec<String> = asked.collect();
    let code = STANDARD.encode(std::fs::read(&file).map_err(|e| format!("{file}: {e}"))?);
    let (runtime, name, start) = if file.ends_with(".js") { ("node", "code.js", vec!["node", "code.js"]) } else { ("python", "code.py", vec!["python3", "-u", "code.py"]) };
    let plugins: Vec<Arc<dyn Plugin>> = vec![
        Arc::new(AdapterMemory), Arc::new(PolicyRoles), Arc::new(AuthLocal), Arc::new(StdClock), Arc::new(StdIds), Arc::new(nuah_egress::Egress), Arc::new(nuah_walls::Walls), Arc::new(nuah_wall_light::WallLight),
        Arc::new(nuah_runtimes::Runtimes), Arc::new(nuah_runtime_python::RuntimePython), Arc::new(nuah_runtime_node::RuntimeNode), Arc::new(nuah_package_store::PackageStore::default()), Arc::new(Runs),
    ];
    let manifests: Vec<Manifest> = plugins.iter().map(|p| p.manifest()).collect();
    let mut p = Profile { name: "try".into(), enabled: manifests.iter().map(|m| m.id.clone()).collect(), ..Default::default() };
    for m in &manifests {
        p.grants.insert(m.id.clone(), asks(m, manifests.iter()).into_iter().map(|a| a.grant).collect());
    }
    for (id, socket) in [("@nuah/egress", "NUAH_GATE_SOCKET"), ("@nuah/wall-light", "NUAH_HAND_SOCKET")] {
        p.settings.insert(id.into(), json!({"socket": std::env::var(socket).map_err(|_| format!("{socket} is not set"))?}));
    }
    let core = Core::start(&Distribution { name: "try".into(), catalog: Catalog(plugins), profile: p }).map_err(|e| format!("{e:#?}"))?;
    let ask = |op: &str, input: Value| core.call_as(&Identity::new("you", "you", &["member"]), "runs.ask", json!({"op": op, "input": input}), None).map(|r| r.output).map_err(|e| e.message);
    for (n, time) in ["first time", "second time"].iter().enumerate() {
        let began = Instant::now();
        let set = if packages.is_empty() { Value::Null } else { ask("packages.ready", json!({"runtime": runtime, "packages": packages}))? };
        let ready = began.elapsed().as_millis();
        let room = format!("try-{n}");
        let mut order = json!({"room": room, "command": start, "files": [{"name": name, "data": code}], "env": [["PYTHONPATH", "packages"]],
            "limits": {"cores": 1, "memory_mb": 512, "ms": 60000, "disk_mb": 1024, "processes": 64}});
        if let Some(s) = set.get("set") {
            order["packages"] = s.clone();
        }
        ask("walls.start", order)?;
        let mut from = json!(0);
        let ended = loop {
            let now = ask("walls.follow", json!({"room": room, "from": from, "wait_ms": 20000}))?;
            print!("{}", now["log"].as_str().unwrap_or(""));
            from = now["next"].clone();
            if now["ended"].is_object() {
                break now["ended"].clone();
            }
        };
        let all = began.elapsed().as_millis();
        ask("walls.remove", json!({"room": room}))?;
        let limit = ended["limit"].as_str().map_or(String::new(), |l| format!(" · stopped at its limit of {l}"));
        println!("--- {time}: {all} ms (packages {ready} ms, code {} ms) · ended with {}{limit} · {} MB · room deleted", all - ready, ended["code"], ended["memory_mb"]);
    }
    Ok(())
}
