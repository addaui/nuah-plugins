// SPDX-License-Identifier: Apache-2.0
//! Who may ask for a way out, and what the plugin says when the gate is not there. The gate is real, the outside is not.
use nuah_adapters::*;
use nuah_egress::{Config, Egress, Gate, Net};
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::Arc;

const OPS: &[&str] = &["egress.open", "egress.close", "egress.seen"];
/// A plugin that asks for whatever it is told, under its own name.
struct Asker(&'static str, &'static str, &'static [&'static str]);
impl Plugin for Asker {
    fn manifest(&self) -> Manifest {
        let op = format!("{}.ask", self.1);
        serde_json::from_value(json!({"id": self.0, "version": "1", "namespaces": [self.1], "requires": {"capabilities": self.2.iter().map(|o| format!("call:@nuah/egress:{o}")).collect::<Vec<_>>()},
            "operations": {op: {"kind": "outbound"}}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.outbound(&format!("{}.ask", self.1), |cx, i| cx.call_as_self(i["op"].as_str().unwrap(), i["input"].clone()));
    }
}
struct Nowhere;
impl Net for Nowhere {
    fn look_up(&self, _: &str) -> std::io::Result<Vec<std::net::IpAddr>> {
        Err(std::io::Error::other("nothing out here"))
    }
    fn connect(&self, _: std::net::SocketAddr) -> std::io::Result<std::net::TcpStream> {
        Err(std::io::Error::other("nothing out here"))
    }
}
fn core(socket: &str) -> Core {
    let plugins: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(PolicyRoles), Arc::new(AuthLocal), Arc::new(StdClock), Arc::new(StdIds), Arc::new(Egress), Arc::new(Asker("@nuah/package-store", "store", OPS)), Arc::new(Asker("@test/other", "other", OPS))];
    let manifests: Vec<Manifest> = plugins.iter().map(|p| p.manifest()).collect();
    let mut p = Profile { name: "test".into(), enabled: manifests.iter().map(|m| m.id.clone()).collect(), ..Default::default() };
    for m in &manifests {
        p.grants.insert(m.id.clone(), nuah_kernel::asks(m, manifests.iter()).into_iter().map(|a| a.grant).collect());
    }
    p.settings.insert("@nuah/egress".into(), json!({"socket": socket}));
    Core::start(&Distribution { name: "test".into(), catalog: Catalog(plugins), profile: p }).unwrap_or_else(|e| panic!("{e:#?}"))
}
/// `store` and `other` are plugins, everybody else a person.
fn call(c: &Core, who: &str, op: &str, i: Value) -> Result<Value> {
    let ada = Identity::new("ada", "ada", &["member"]);
    match who {
        "store" | "other" => c.call_as(&ada, &format!("{who}.ask"), json!({"op": op, "input": i}), None),
        "root" => c.call_as(&Identity::new("root", "root", &["admin"]), op, i, None),
        _ => c.call_as(&ada, op, i, None),
    }
    .map(|r| r.output)
}

#[test]
fn a_way_out_is_opened_seen_and_closed_by_the_plugins_that_may() {
    let socket = std::env::temp_dir().join(format!("gate-{}.sock", std::process::id()));
    let _ = std::fs::remove_file(&socket);
    let l = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    let gate = Arc::new(Gate::new(Config { ports: 19000..=19100, ..Config::default() }, Box::new(Nowhere)));
    std::thread::spawn(move || gate.serve(l));
    let c = core(socket.to_str().unwrap());
    let until = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64 + 60_000;
    let ask = |reach: &str| json!({"for": "room-1", "reach": [reach], "until": until});
    for who in ["root", "ada", "other"] {
        for (op, i) in [("egress.open", ask("api.example.com")), ("egress.close", json!({"for": "room-1"}))] {
            assert_eq!(call(&c, who, op, i).unwrap_err().category, Category::Denied);
        }
    }
    let e = call(&c, "store", "egress.open", ask("10.0.0.1")).unwrap_err();
    assert_eq!((e.category, e.reason.as_deref()), (Category::Invalid, Some("egress.address")));
    assert!(e.message.contains("10.0.0.1"), "{}", e.message);
    let w = call(&c, "store", "egress.open", ask("api.example.com")).unwrap();
    assert_eq!(w["host"], "127.0.0.1");
    assert_eq!(call(&c, "store", "egress.open", ask("api.example.com")).unwrap_err().reason.as_deref(), Some("egress.exists"));
    use std::io::{Read, Write};
    let mut s = std::net::TcpStream::connect(("127.0.0.1", w["port"].as_u64().unwrap() as u16)).unwrap();
    s.write_all(b"CONNECT other.example.com:443 HTTP/1.1\r\n\r\n").unwrap();
    s.read_to_string(&mut String::new()).unwrap();
    let seen = call(&c, "store", "egress.seen", json!({"for": "room-1"})).unwrap();
    assert_eq!((&seen["connections"][0]["address"], &seen["connections"][0]["refused"]), (&json!("other.example.com:443"), &json!("not_named")));
    assert_eq!(call(&c, "ada", "egress.seen", json!({"for": "room-1"})).unwrap_err().category, Category::Denied);
    call(&c, "store", "egress.close", json!({"for": "room-1"})).unwrap();
    call(&c, "store", "egress.close", json!({"for": "room-1"})).unwrap();
}

#[test]
fn without_a_gate_there_is_no_way_out_and_a_plain_reason() {
    let e = call(&core("/nowhere/gate.sock"), "store", "egress.open", json!({"for": "a", "reach": [], "until": 1})).unwrap_err();
    assert_eq!((e.category, e.reason.as_deref()), (Category::Unsupported, Some("egress.no_gate")));
}
