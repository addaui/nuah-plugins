// SPDX-License-Identifier: Apache-2.0
//! Who may write a secret, who may use it, and that its value is nowhere to be found.
use nuah_adapters::*;
use nuah_egress::{Config, Gate, Net, Open};
use nuah_kernel::*;
use nuah_service_secrets::ServiceSecrets;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const VALUE: &str = "sk-live-0123456789-f3a9";

struct Nowhere;
impl Net for Nowhere {
    fn look_up(&self, _: &str) -> std::io::Result<Vec<std::net::IpAddr>> {
        Err(std::io::Error::other("nothing out here"))
    }
    fn connect(&self, _: std::net::SocketAddr) -> std::io::Result<std::net::TcpStream> {
        Err(std::io::Error::other("nothing out here"))
    }
}
fn place(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nuah-secrets-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn core(d: &Path) -> Core {
    let plugins: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterSqlite), Arc::new(PolicyRoles), Arc::new(AuthLocal), Arc::new(StdClock), Arc::new(StdIds), Arc::new(SecretsFile), Arc::new(ServiceSecrets)];
    let manifests: Vec<Manifest> = plugins.iter().map(|p| p.manifest()).collect();
    let mut p = Profile { name: "test".into(), enabled: manifests.iter().map(|m| m.id.clone()).collect(), ..Default::default() };
    for m in &manifests {
        p.grants.insert(m.id.clone(), nuah_kernel::asks(m, manifests.iter()).into_iter().map(|a| a.grant).collect());
    }
    p.settings.insert("@nuah/db-sqlite".into(), json!({"path": d.join("it.db")}));
    p.settings.insert("@nuah/secrets-file".into(), json!({"key_file": d.join("key")}));
    p.settings.insert("@nuah/service-secrets".into(), json!({"socket": d.join("gate.sock")}));
    Core::start(&Distribution { name: "test".into(), catalog: Catalog(plugins), profile: p }).unwrap_or_else(|e| panic!("{e:#?}"))
}
/// `ada` and `bob` are signed in on the page, `ada+key` came in with an access key.
fn call(c: &Core, who: &str, op: &str, i: Value) -> std::result::Result<Value, String> {
    let name = who.split('+').next().unwrap();
    let mut id = Identity::new(name, name, &["member"]);
    id.via = who.contains('+').then(|| "key-1".into());
    c.call_as(&id, &format!("service_secrets.{op}"), i, None).map(|r| r.output).map_err(|e| {
        assert!(!format!("{e:?}").contains(VALUE));
        e.reason.unwrap_or(e.message)
    })
}
fn weather() -> Value {
    json!({"name": "weather", "value": VALUE, "address": "API.example.com", "only_read": true})
}
fn why(w: &str) -> std::result::Result<Value, String> {
    Err(format!("service_secrets.{w}"))
}

#[test]
fn only_its_owner_on_the_page_writes_one_and_nobody_reads_it() {
    let c = core(&place("write"));
    assert_eq!(call(&c, "ada+key", "add", weather()), why("by_hand"));
    assert_eq!(call(&c, "ada", "add", weather()).unwrap(), json!({"name": "weather", "address": "api.example.com", "only_read": true, "env": "WEATHER_KEY"}));
    assert_eq!(call(&c, "ada", "add", weather()), why("exists"));
    let seen = call(&c, "ada+key", "list", json!({})).unwrap();
    assert_eq!((&seen["secrets"][0]["ends"], &seen["secrets"][0]["name"]), (&json!("f3a9"), &json!("weather")));
    assert!(!seen.to_string().contains("0123"));
    assert_eq!(call(&c, "bob", "list", json!({})).unwrap(), json!({"secrets": []}));
    for (op, i) in [("change", json!({"name": "weather", "only_read": false})), ("change", json!({"name": "weather", "value": "another-value"})), ("remove", json!({"name": "weather"}))] {
        assert_eq!(call(&c, "ada+key", op, i.clone()), why("by_hand"));
        // one of somebody else and one that is not there
        assert_eq!(call(&c, "bob", op, i.clone()), why("none"));
    }
    assert_eq!(call(&c, "bob", "known", json!({"names": ["weather"]})), why("none"));
    assert_eq!(call(&c, "bob", "lend", json!({"secrets": [{"name": "weather", "address": "api.example.com"}], "until": 1})), why("none"));
    assert_eq!(call(&c, "ada", "change", json!({"name": "weather", "value": "a-new-value-9999"})).unwrap()["only_read"], true);
    assert_eq!(call(&c, "ada", "list", json!({})).unwrap()["secrets"][0]["ends"], "9999");
    call(&c, "ada", "remove", json!({"name": "weather"})).unwrap();
    assert_eq!(call(&c, "ada", "list", json!({})).unwrap(), json!({"secrets": []}));
    call(&c, "ada", "add", weather()).unwrap();
}

#[test]
fn what_cannot_be_used_is_not_kept() {
    let c = core(&place("wrong"));
    for (k, v, w) in [("name", "Weather", "name"), ("name", "a_b", "name"), ("name", "1a", "name"), ("address", "https://api.example.com", "address"), ("address", "*.example.com", "address"), ("address", "10.0.0.1", "address"), ("value", "short", "value"), ("value", "two words here", "value")] {
        let mut i = weather();
        i[k] = json!(v);
        assert_eq!(call(&c, "ada", "add", i), why(w), "{v}");
    }
    assert_eq!(call(&c, "ada", "list", json!({})).unwrap(), json!({"secrets": []}));
}

#[test]
fn a_loan_goes_to_the_gate_and_the_value_nowhere_else() {
    let d = place("lend");
    let c = core(&d);
    call(&c, "ada", "add", weather()).unwrap();
    let until = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64 + 60_000;
    let ask = |address: &str| json!({"secrets": [{"name": "weather", "address": address}], "until": until});
    assert_eq!(call(&c, "ada", "lend", ask("api.example.com")), why("no_gate"));
    let roots = std::fs::read_to_string("/etc/ssl/certs/ca-certificates.crt").or_else(|_| std::fs::read_to_string("/etc/pki/tls/certs/ca-bundle.crt")).ok();
    let gate = Arc::new(Gate::new(Config { ports: 18000..=18100, roots, ..Config::default() }, Box::new(Nowhere)));
    let (l, g) = (std::os::unix::net::UnixListener::bind(d.join("gate.sock")).unwrap(), gate.clone());
    std::thread::spawn(move || g.serve(l));
    assert_eq!(call(&c, "ada", "lend", ask("other.example.com")), why("moved"));
    assert!(call(&c, "ada", "list", json!({})).unwrap()["secrets"][0].get("used").is_none());
    let lent = call(&c, "ada", "lend", ask("api.example.com")).unwrap();
    assert_eq!(lent["env"][0][0], "WEATHER_KEY");
    assert!(lent["env"][0][1].as_str().unwrap().starts_with("nuah") && !lent.to_string().contains(VALUE));
    assert!(call(&c, "ada", "list", json!({})).unwrap()["secrets"][0]["used"].as_u64().unwrap() > 0);
    let open = |room: &str| gate.open(Open { room: room.into(), reach: vec![], until, ticket: lent["ticket"].as_str().map(String::from) });
    assert!(open("one").unwrap().trust.unwrap().contains("BEGIN CERTIFICATE"));
    assert_eq!(open("two").unwrap_err().code, "gate.ticket");
    // the records, and what goes beside them
    drop(c);
    for f in std::fs::read_dir(&d).unwrap().flatten().filter(|f| f.file_type().unwrap().is_file()) {
        let bytes = std::fs::read(f.path()).unwrap();
        assert!(!bytes.windows(VALUE.len()).any(|w| w == VALUE.as_bytes()), "{:?}", f.path());
    }
}
