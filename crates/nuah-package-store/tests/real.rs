// SPDX-License-Identifier: Apache-2.0
//! The whole way of a package: asked for, fetched by uv or npm in a real room through a real gate, kept, used by another room, cleared.
//! Only the package servers are stand-ins (`registry.py`). Runs in a container: `tests/run.sh`.
#![cfg(target_os = "linux")]
use nuah_adapters::*;
use nuah_egress::{Egress, Gate, Net};
use nuah_kernel::*;
use nuah_package_store::PackageStore;
use nuah_wall_light::{Hand, WallLight};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::os::unix::net::UnixListener;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

const SERVER: &str = "127.0.0.1:9100";
const DAY: i64 = 86_400_000;

/// Every name leads to the stand-in.
struct Through;
impl Net for Through {
    fn look_up(&self, _: &str) -> std::io::Result<Vec<IpAddr>> {
        Ok(vec!["93.184.215.14".parse().unwrap()])
    }
    fn connect(&self, _: SocketAddr) -> std::io::Result<TcpStream> {
        TcpStream::connect(SERVER)
    }
}
fn hand(name: &str, program: &str) {
    let at = format!("/tmp/{name}");
    let c = nuah_wall_light::Config {
        rooms: format!("{at}/rooms").into(),
        store: format!("{at}/store").into(),
        program: program.into(),
        shows: ["/usr", "/lib", "/lib64", "/bin", "/etc"].map(Into::into).to_vec(),
        files_mb: 5,
        results_mb: 5,
        log_mb: 1,
        reserve_mb: 0,
    };
    let hand = Arc::new(Hand::new(c, Box::new(nuah_wall::Light)).unwrap());
    let l = UnixListener::bind(format!("{at}.sock")).unwrap();
    std::thread::spawn(move || hand.serve(l));
}
/// The programs, once; and one test at a time, because one store has one keeper.
#[allow(clippy::zombie_processes)] // the stand-in lives as long as the container
fn world() -> MutexGuard<'static, ()> {
    static ONE: OnceLock<Mutex<()>> = OnceLock::new();
    let m = ONE.get_or_init(|| {
        let registry = std::env::var("REGISTRY").unwrap();
        std::process::Command::new("python3").args([&registry, "9100"]).spawn().unwrap();
        // the second one first: a new hand ends every room it finds
        hand("broken", "/bin/false");
        hand("hand", &std::env::var("NUAH_HAND").unwrap());
        let gate = Arc::new(Gate::new(nuah_egress::Config::default(), Box::new(Through)));
        let l = UnixListener::bind("/tmp/gate.sock").unwrap();
        std::thread::spawn(move || gate.serve(l));
        while TcpStream::connect(SERVER).is_err() {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        Mutex::new(())
    });
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn requests() -> u64 {
    let mut s = TcpStream::connect(SERVER).unwrap();
    s.write_all(b"GET /count HTTP/1.0\r\nconnection: close\r\n\r\n").unwrap();
    let mut t = String::new();
    s.read_to_string(&mut t).unwrap();
    t.rsplit('\n').next().unwrap().parse().unwrap()
}

/// The real time, and as much more as a test says.
#[derive(Clone, Default)]
struct Later(Arc<AtomicI64>);
impl Clock for Later {
    fn now(&self) -> Millis {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as Millis + self.0.load(Ordering::SeqCst)
    }
}
impl Plugin for Later {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/clock", "version": "1", "fills": "clock"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Clock(Arc::new(self.clone()))))
    }
}
/// Stands where the plugin that runs code will stand, and where one stands that keeps code and names the lists it needs.
#[derive(Default)]
struct Runs(Arc<Mutex<Value>>);
const OPS: [&str; 7] = ["packages:packages.ready", "walls:walls.start", "walls:walls.follow", "walls:walls.remove", "walls:walls.sets", "walls:walls.rooms", "walls:walls.forget"];
impl Plugin for Runs {
    fn manifest(&self) -> Manifest {
        let may: Vec<String> = OPS.iter().map(|o| format!("call:@nuah/{}", o.replace("packages:", "package-store:"))).collect();
        serde_json::from_value(json!({"id": "@nuah/code-runs", "version": "1", "namespaces": ["runs"], "requires": {"capabilities": may, "extension_points": ["packages.needed@^1"]}, "provides": [{"extension_point": "packages.needed"}], "operations": {"runs.ask": {"kind": "outbound"}}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.outbound("runs.ask", |cx, i| cx.call_as_self(i["op"].as_str().unwrap(), i["input"].clone()));
        let needed = self.0.clone();
        b.provide("packages.needed", move |_, _| Ok(needed.lock().unwrap().clone()));
    }
}
struct Rig {
    core: Core,
    clock: Later,
    needed: Arc<Mutex<Value>>,
}
fn rig(settings: Value) -> Rig {
    rig_at("/tmp/hand.sock", settings)
}
fn rig_at(socket: &str, settings: Value) -> Rig {
    let r = rig_on(Arc::new(AdapterMemory), socket, settings);
    // an empty store: what no record speaks of goes
    if socket == "/tmp/hand.sock" {
        r.tidy();
        assert_eq!(r.sets(), [""; 0]);
    }
    r
}
fn rig_on(db: Arc<dyn Plugin>, socket: &str, settings: Value) -> Rig {
    let clock = Later::default();
    let needed = Arc::new(Mutex::new(json!({"lists": []})));
    let plugins: Vec<Arc<dyn Plugin>> = vec![
        db, Arc::new(PolicyRoles), Arc::new(AuthLocal), Arc::new(clock.clone()), Arc::new(StdIds), Arc::new(Egress), Arc::new(nuah_walls::Walls), Arc::new(WallLight),
        Arc::new(nuah_runtimes::Runtimes), Arc::new(nuah_runtime_python::RuntimePython), Arc::new(nuah_runtime_node::RuntimeNode), Arc::new(PackageStore::default()), Arc::new(Runs(needed.clone())),
    ];
    let manifests: Vec<Manifest> = plugins.iter().map(|p| p.manifest()).collect();
    let mut p = Profile { name: "test".into(), enabled: manifests.iter().map(|m| m.id.clone()).collect(), ..Default::default() };
    for m in &manifests {
        p.grants.insert(m.id.clone(), nuah_kernel::asks(m, manifests.iter()).into_iter().map(|a| a.grant).collect());
    }
    for (id, s) in [
        ("db-sqlite", json!({"path": "/tmp/store.db"})), ("egress", json!({"socket": "/tmp/gate.sock"})), ("wall-light", json!({"socket": socket})), ("package-store", settings),
        ("runtime-python", json!({"index": "http://pypi.test/simple", "files_host": "files.test"})), ("runtime-node", json!({"registry": "http://npm.test/"})),
    ] {
        p.settings.insert(format!("@nuah/{id}"), s);
    }
    let core = Core::start(&Distribution { name: "test".into(), catalog: Catalog(plugins), profile: p }).unwrap_or_else(|e| panic!("{e:#?}"));
    Rig { core, clock, needed }
}
impl Rig {
    fn as_admin(&self, op: &str, i: Value) -> Result<Value> {
        self.core.call_as(&Identity::new("root", "root", &["admin"]), op, i, None).map(|r| r.output)
    }
    fn ask(&self, op: &str, i: Value) -> Result<Value> {
        self.core.call_as(&Identity::new("ada", "ada", &["member"]), "runs.ask", json!({"op": op, "input": i}), None).map(|r| r.output)
    }
    fn ready(&self, runtime: &str, packages: &[&str]) -> Result<Value> {
        self.ask("packages.ready", json!({"runtime": runtime, "packages": packages}))
    }
    fn refused(&self, runtime: &str, packages: &[&str]) -> (String, String) {
        let e = self.ready(runtime, packages).unwrap_err();
        (e.reason.unwrap_or_default(), e.message)
    }
    fn sets(&self) -> Vec<String> {
        serde_json::from_value(self.ask("walls.sets", json!({})).unwrap()["sets"].clone()).unwrap()
    }
    fn tidy(&self) {
        self.as_admin("packages.tidy", json!({})).unwrap();
    }
    fn room(&self, name: &str, set: &Value, command: &[&str]) {
        let limits = json!({"cores": 1, "memory_mb": 256, "ms": 20000, "disk_mb": 50, "processes": 32});
        self.ask("walls.start", json!({"room": name, "packages": set, "command": command, "limits": limits})).unwrap();
    }
    fn prints(&self, name: &str, set: &Value, command: &[&str]) -> String {
        self.room(name, set, command);
        let mut log = String::new();
        let mut at = json!(0);
        loop {
            let s = self.ask("walls.follow", json!({"room": name, "from": at, "wait_ms": 20000})).unwrap();
            log += s["log"].as_str().unwrap();
            at = s["next"].clone();
            if !s["ended"].is_null() {
                self.ask("walls.remove", json!({"room": name})).unwrap();
                return log;
            }
        }
    }
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn a_second_ask_fetches_nothing_and_order_and_spelling_do_not_matter() {
    let _one = world();
    let r = rig(json!({}));
    let a = r.ready("python", &["Greet", "helper"]).unwrap();
    assert_eq!((&a["fetched"], &a["versions"]), (&json!(true), &json!({"greet": "1.0", "helper": "1.5"})));
    let before = requests();
    let b = r.ready("python", &["helper", "greet"]).unwrap();
    assert_eq!((&b["fetched"], &b["set"], &b["versions"]), (&json!(false), &a["set"], &a["versions"]));
    assert_eq!(requests(), before);
    assert_eq!(r.sets(), [a["set"].as_str().unwrap()]);
    let code = "import sys; sys.path.insert(0, 'packages')
import greet, helper; print(greet.VERSION, helper.VERSION, greet.__cached__ is not None)
try: open('packages/greet.py', 'a'); print('written')
except OSError: print('closed')";
    assert_eq!(r.prints("uses", &a["set"], &["python3", "-c", code]), "1.0 1.5 True\nclosed\n");
    let list = r.as_admin("packages.list", json!({})).unwrap();
    assert_eq!((&list["sets"][0]["runtime"], &list["sets"][0]["packages"]), (&json!("python"), &json!(["greet", "helper"])));
    // the store was emptied behind its back: fetched again, not promised
    r.ask("walls.forget", json!({"set": a["set"]})).unwrap();
    assert_eq!(r.ready("python", &["greet", "helper"]).unwrap()["fetched"], true);
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn two_asks_at_once_fetch_once() {
    let _one = world();
    let r = Arc::new(rig(json!({})));
    let all: Vec<_> = (0..4).map(|_| { let r = r.clone(); std::thread::spawn(move || r.ready("python", &["helper"]).unwrap()) }).collect();
    let all: Vec<Value> = all.into_iter().map(|t| t.join().unwrap()).collect();
    assert_eq!(all.iter().filter(|a| a["fetched"] == true).count(), 1);
    assert!(all.iter().all(|a| a["set"] == all[0]["set"]));
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn younger_than_three_days_is_not_taken() {
    let _one = world();
    let r = rig(json!({}));
    for (runtime, old) in [("python", ("greet", "1.0")), ("node", ("hello", "1.0.0"))] {
        assert_eq!(r.ready(runtime, &[old.0]).unwrap()["versions"][old.0], old.1);
        let (reason, says) = r.refused(runtime, &["fresh"]);
        assert!(["packages.too_new", "packages.not_found"].contains(&reason.as_str()) && says.contains("fresh") && says.contains("3 days"), "{runtime}: {reason}: {says}");
    }
    let (reason, says) = r.refused("node", &["hello@2"]);
    assert!(reason == "packages.too_new" && says.contains("hello"), "{reason}: {says}");
    let now = rig(json!({"wait_days": 0}));
    assert_eq!(now.ready("python", &["greet"]).unwrap()["versions"]["greet"], "2.0");
    assert_eq!(now.ready("node", &["hello"]).unwrap()["versions"]["hello"], "2.0.0");
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn install_scripts_do_not_run() {
    let _one = world();
    let r = rig(json!({}));
    let a = r.ready("node", &["hello"]).unwrap();
    let said = r.prints("scripts", &a["set"], &["node", "-e", "console.log(require('hello'), require('fs').existsSync('node_modules/ran'))"]);
    assert_eq!(said, "1.0.0 false\n");
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn what_cannot_be_fetched_is_named_with_its_reason() {
    let _one = world();
    let r = rig(json!({}));
    let only = |runtime: &str, p: &str, reason: &str| {
        let (got, says) = r.refused(runtime, &[p]);
        assert_eq!(got, reason, "{p}: {says}");
        assert!(says.contains(p.split('=').next().unwrap()) && says.len() < 300 && !says.contains("error:"), "{says}");
    };
    only("python", "onlysource", "packages.no_ready_build");
    only("python", "nosuchthing", "packages.not_found");
    only("node", "nosuchthing", "packages.not_found");
    only("python", "greet==7", "packages.not_found");
    only("python", "git+https://example.com/x", "packages.invalid");
    only("node", "./x", "packages.invalid");
    for (runtime, packages) in [("python", ["quarrel", "helper>=1"]), ("node", ["quarrel", "hello@1"])] {
        let (reason, says) = r.refused(runtime, &packages);
        let other = packages[1].split(['>', '@']).next().unwrap();
        assert!(reason == "packages.conflict" && says.contains("“quarrel”") && says.contains(other), "{runtime}: {reason}: {says}");
    }
    assert_eq!(r.refused("cobol", &["x"]).0, "packages.no_runtime");
    assert_eq!(r.sets(), [""; 0]);
    assert_eq!(r.ask("walls.rooms", json!({})).unwrap()["rooms"], json!([]));
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn a_half_fetched_set_is_never_used() {
    let _one = world();
    for (settings, package, limit) in [(json!({"seconds": 2}), "slow", "time"), (json!({"disk_mb": 60}), "huge", "disk")] {
        let r = rig(settings);
        let (reason, says) = r.refused("python", &[package]);
        assert!(reason == "packages.limit" && says.contains(limit), "{reason}: {says}");
        assert_eq!(r.sets(), [""; 0]);
        assert_eq!(r.ask("walls.rooms", json!({})).unwrap()["rooms"], json!([]));
        assert_eq!(r.as_admin("packages.list", json!({})).unwrap()["sets"], json!([]));
    }
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn unused_sets_go_after_7_days_and_a_set_in_use_stays() {
    let _one = world();
    let r = rig(json!({}));
    let set = |p: &str| r.ready("python", &[p]).unwrap()["set"].clone();
    let (old, busy) = (set("helper"), set("greet"));
    r.room("long", &busy, &["sleep", "15"]);
    r.clock.0.store(6 * DAY, Ordering::SeqCst);
    r.tidy();
    assert_eq!(r.sets().len(), 2);
    r.clock.0.store(8 * DAY, Ordering::SeqCst);
    r.tidy();
    assert_eq!(r.sets(), [busy.as_str().unwrap()]);
    r.ask("walls.remove", json!({"room": "long"})).unwrap();
    // used again: seven days more
    assert_eq!(set("greet"), busy);
    r.clock.0.store(14 * DAY, Ordering::SeqCst);
    r.tidy();
    assert_eq!(r.sets().len(), 1);
    assert_ne!(old, busy);
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn over_the_size_limit_the_longest_unused_goes_first() {
    let _one = world();
    let r = rig(json!({"most_mb": 2}));
    let set = |p: &[&str]| r.ready("python", p).unwrap()["set"].as_str().unwrap().to_string();
    let (a, b) = (set(&["helper"]), set(&["greet"]));
    r.clock.0.store(DAY, Ordering::SeqCst);
    set(&["helper"]);
    r.clock.0.store(DAY + 3_600_000, Ordering::SeqCst);
    let c = r.ready("node", &["hello"]).unwrap()["set"].as_str().unwrap().to_string();
    let left = r.sets();
    assert!(left.contains(&a) && left.contains(&c) && !left.contains(&b), "{left:?}");
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn the_wall_must_hold_and_only_plugins_may_fetch() {
    let _one = world();
    let r = rig_at("/tmp/broken.sock", json!({}));
    let (reason, says) = r.refused("python", &["greet"]);
    assert_eq!(reason, "walls.not_proven", "{says}");
    assert_eq!(r.as_admin("walls.about", json!({})).unwrap()["holds"], false);
    assert_eq!(r.as_admin("packages.ready", json!({"runtime": "python", "packages": ["greet"]})).unwrap_err().category, Category::Denied);
    let ada = Identity::new("ada", "ada", &["member"]);
    for op in ["packages.list", "packages.tidy"] {
        assert_eq!(r.core.call_as(&ada, op, json!({}), None).unwrap_err().category, Category::Denied);
    }
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn a_list_brings_the_same_packages_again() {
    let _one = world();
    for (runtime, package, old, new) in [("python", "greet", "1.0", "2.0"), ("node", "hello", "1.0.0", "2.0.0")] {
        let _ = std::fs::remove_file("/tmp/store.db");
        let life = |days: u64| rig_on(Arc::new(AdapterSqlite), "/tmp/hand.sock", json!({"wait_days": days}));
        let r = life(3);
        let a = r.ready(runtime, &[package]).unwrap();
        assert_eq!(a["versions"][package], old);
        let list = a["list"].as_str().unwrap().to_string();
        r.ask("walls.forget", json!({"set": a["set"]})).unwrap();
        drop(r);
        // the newer version may be taken now, and by its name it is
        let r = life(0);
        *r.needed.lock().unwrap() = json!({"lists": [list]});
        r.clock.0.store(8 * DAY, Ordering::SeqCst);
        assert_eq!(r.ready(runtime, &[package]).unwrap()["versions"][package], new);
        let by_list = || r.ask("packages.ready", json!({"runtime": runtime, "list": list})).unwrap();
        let b = by_list();
        assert_eq!((&b["versions"], &b["set"], &b["list"], &b["fetched"]), (&a["versions"], &a["set"], &a["list"], &json!(true)));
        assert_eq!(by_list()["fetched"], false);
        let (folder, code) = if runtime == "python" { ("python3", "import sys; sys.path.insert(0, 'packages'); import greet; print(greet.VERSION)") } else { ("node", "console.log(require('hello'), require('fs').existsSync('node_modules/ran'))") };
        let said = r.prints("list", &b["set"], &[folder, if runtime == "python" { "-c" } else { "-e" }, code]);
        assert_eq!(said, if runtime == "python" { "1.0\n" } else { "1.0.0 false\n" });
    }
    let r = rig(json!({}));
    let e = r.ask("packages.ready", json!({"runtime": "python", "list": "0".repeat(64)})).unwrap_err();
    assert_eq!(e.reason.as_deref(), Some("packages.no_list"));
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn what_somebody_needs_is_kept_and_a_full_store_can_bring_it_back() {
    let _one = world();
    let r = rig(json!({"most_mb": 2}));
    let a = r.ready("python", &["greet"]).unwrap();
    let list = json!({"runtime": "python", "list": a["list"]});
    *r.needed.lock().unwrap() = json!({"lists": [a["list"]]});
    r.clock.0.store(100 * DAY, Ordering::SeqCst);
    r.tidy();
    assert_eq!(r.sets(), [a["set"].as_str().unwrap()]);
    // above the size its files go, and the list stays
    r.ready("python", &["helper"]).unwrap();
    r.ready("node", &["hello"]).unwrap();
    r.clock.0.store(100 * DAY + 3_600_000, Ordering::SeqCst);
    r.tidy();
    assert!(!r.sets().contains(&a["set"].as_str().unwrap().to_string()), "{:?}", r.sets());
    let b = r.ask("packages.ready", list.clone()).unwrap();
    assert_eq!((&b["set"], &b["versions"], &b["fetched"]), (&a["set"], &a["versions"], &json!(true)));
    // who cannot be asked may need it
    *r.needed.lock().unwrap() = json!("broken");
    r.clock.0.store(200 * DAY, Ordering::SeqCst);
    r.tidy();
    assert!(r.sets().contains(&a["set"].as_str().unwrap().to_string()));
    *r.needed.lock().unwrap() = json!({"lists": []});
    r.tidy();
    assert_eq!(r.sets(), [""; 0]);
    assert_eq!(r.ask("packages.ready", list).unwrap_err().reason.as_deref(), Some("packages.no_list"));
}
