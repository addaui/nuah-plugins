// SPDX-License-Identifier: Apache-2.0
//! The whole way of a lambda: saved, looked at, called, made better, locked, in real rooms with a real gate. Only the servers outside are
//! stand-ins. Every test has a container of its own: `tests/run.sh`.
#![cfg(target_os = "linux")]
use nuah_adapters::*;
use nuah_egress::{Egress, Gate, Net};
use nuah_kernel::*;
use nuah_wall_light::{Hand, WallLight};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::os::unix::net::UnixListener;
use std::process::Command;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

mod service;
use service::KEY;
const SERVER: &str = "127.0.0.1:9100";
const DAY: i64 = 86_400_000;

struct Through;
impl Net for Through {
    fn look_up(&self, _: &str) -> std::io::Result<Vec<IpAddr>> {
        Ok(vec!["93.184.215.14".parse().unwrap()])
    }
    fn connect(&self, to: SocketAddr) -> std::io::Result<TcpStream> {
        TcpStream::connect(if to.port() == 443 { service::AT } else { SERVER })
    }
}
/// The stand-in, the hand and the gate, once.
#[allow(clippy::zombie_processes)] // it lives as long as the container
fn world() {
    static ONCE: OnceLock<()> = OnceLock::new();
    if ONCE.set(()).is_err() {
        return;
    }
    // the stand-in may be there already, from a life that was ended
    if TcpStream::connect(SERVER).is_err() {
        Command::new("python3").args([&std::env::var("REGISTRY").unwrap(), "9100"]).spawn().unwrap();
    }
    let c = nuah_wall_light::Config {
        rooms: "/tmp/hand/rooms".into(),
        store: "/tmp/hand/store".into(),
        program: std::env::var("NUAH_HAND").unwrap().into(),
        shows: ["/usr", "/lib", "/lib64", "/bin", "/etc"].map(Into::into).to_vec(),
        files_mb: 64,
        results_mb: 22,
        log_mb: 1,
        reserve_mb: 0,
    };
    let hand = Arc::new(Hand::new(c, Box::new(nuah_wall::Light)).unwrap());
    let l = UnixListener::bind("/tmp/hand.sock").unwrap();
    std::thread::spawn(move || hand.serve(l));
    let gate = Arc::new(Gate::new(nuah_egress::Config { roots: Some(service::open()), ..Default::default() }, Box::new(Through)));
    let l = UnixListener::bind("/tmp/gate.sock").unwrap();
    std::thread::spawn(move || gate.serve(l));
    until("the stand-in", || TcpStream::connect(SERVER).is_ok());
}
fn until(what: &str, done: impl Fn() -> bool) {
    let t = Instant::now();
    while !done() {
        assert!(t.elapsed() < Duration::from_secs(40), "{what} never came");
        std::thread::sleep(Duration::from_millis(20));
    }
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
struct Rig {
    core: Core,
    clock: Later,
    _services: Services,
}
/// A life of the program; its records outlive it.
fn life(wait_days: u32) -> Rig {
    world();
    let clock = Later::default();
    let plugins: Vec<Arc<dyn Plugin>> = vec![
        Arc::new(AdapterSqlite), Arc::new(PolicyRoles), Arc::new(AuthLocal), Arc::new(clock.clone()), Arc::new(StdIds), Arc::new(Egress), Arc::new(nuah_walls::Walls), Arc::new(WallLight),
        Arc::new(nuah_runtimes::Runtimes), Arc::new(nuah_runtime_python::RuntimePython), Arc::new(nuah_runtime_node::RuntimeNode), Arc::new(nuah_package_store::PackageStore::default()),
        Arc::new(nuah_run_limits::RunLimits::default()), Arc::new(nuah_code_runs::CodeRuns::default()), Arc::new(nuah_lambdas::Lambdas),
        Arc::new(SecretsFile), Arc::new(nuah_service_secrets::ServiceSecrets),
    ];
    let manifests: Vec<Manifest> = plugins.iter().map(|p| p.manifest()).collect();
    let mut p = Profile { name: "test".into(), enabled: manifests.iter().map(|m| m.id.clone()).collect(), ..Default::default() };
    for m in &manifests {
        p.grants.insert(m.id.clone(), nuah_kernel::asks(m, manifests.iter()).into_iter().map(|a| a.grant).collect());
    }
    for (id, s) in [
        ("db-sqlite", json!({"path": "/tmp/lambdas.db"})), ("egress", json!({"socket": "/tmp/gate.sock"})), ("service-secrets", json!({"socket": "/tmp/gate.sock"})), ("secrets-file", json!({"key_file": "/tmp/secrets.key"})), ("wall-light", json!({"socket": "/tmp/hand.sock"})), ("package-store", json!({"wait_days": wait_days})),
        ("runtime-python", json!({"index": "http://pypi.test/simple", "files_host": "files.test"})), ("runtime-node", json!({"registry": "http://npm.test/"})),
    ] {
        p.settings.insert(format!("@nuah/{id}"), s);
    }
    let core = Core::start(&Distribution { name: "test".into(), catalog: Catalog(plugins), profile: p }).unwrap_or_else(|e| panic!("{e:#?}"));
    let _services = core.start_services().unwrap();
    Rig { core, clock, _services }
}
fn rig() -> Rig {
    life(3)
}
/// Python that answers this, for any input.
fn answers(what: &str) -> Value {
    json!({"code": format!("def main(input): return {what}")})
}
const OUT: &str = "import urllib.request\ndef main(input): return urllib.request.urlopen('http://pypi.test/simple/greet/').status";
impl Rig {
    /// `ada` is signed in on the page, `ada+key` is an AI with a key of hers.
    fn by(&self, who: &str, op: &str, i: Value) -> Result<Value> {
        let name = who.split('+').next().unwrap();
        let mut id = Identity::new(name, name, &["member"]);
        id.via = who.contains('+').then(|| "key-1".into());
        self.core.call_as(&id, op, i, None).map(|r| r.output)
    }
    fn ada(&self, op: &str, i: Value) -> Value {
        self.by("ada", op, i).unwrap_or_else(|e| panic!("{op}: {e:?}"))
    }
    fn refused(&self, op: &str, i: Value) -> String {
        self.by("ada", op, i).unwrap_err().reason.unwrap_or_default()
    }
    fn end(&self, run: &Value) -> Value {
        let look = || self.ada("code_runs.look", json!({"run": run}));
        until("the end", || !["waiting", "working"].contains(&look()["state"].as_str().unwrap()));
        look()
    }
    fn begin(&self, name: &str, more: Value) -> Value {
        let mut i = json!({"name": name, "runtime": "python"});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.ada("lambdas.save", i)
    }
    /// Saved and looked at: how that run ended.
    fn save(&self, name: &str, more: Value) -> Value {
        let s = self.begin(name, more);
        let a = self.end(&s["run"]);
        until("its state", || self.by("ada", "lambdas.get", json!({"name": name, "version": s["version"]})).map_or(true, |v| v["state"] != "checking"));
        a
    }
    fn call(&self, name: &str, more: Value) -> Value {
        let mut i = json!({"name": name});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let c = self.ada("lambdas.call", i);
        let mut a = self.end(&c["run"]);
        until("the news", || self.get(name)["last"]["run"] == c["run"]);
        (a["version"], a["first"]) = (c["version"].clone(), c["first"].clone());
        a
    }
    fn get(&self, name: &str) -> Value {
        self.ada("lambdas.get", json!({"name": name}))
    }
    /// The states of its versions, newest first.
    fn states(&self, name: &str) -> Vec<(i64, String)> {
        self.get(name)["versions"].as_array().unwrap().iter().map(|v| (v["version"].as_i64().unwrap(), v["state"].as_str().unwrap().into())).collect()
    }
}
fn is(n: i64, s: &str) -> (i64, String) {
    (n, s.into())
}
/// The rooms there are on the disk.
fn rooms() -> Vec<String> {
    let all = std::fs::read_dir("/tmp/hand/rooms").into_iter().flatten().flatten();
    all.map(|e| e.path().display().to_string()).filter(|p| walk(p).iter().any(|f| f.contains("run-"))).collect()
}
fn walk(at: &str) -> Vec<String> {
    let said = Command::new("find").arg(at).output().unwrap();
    String::from_utf8_lossy(&said.stdout).lines().map(String::from).collect()
}

fn requests() -> u64 {
    let mut s = TcpStream::connect(SERVER).unwrap();
    s.write_all(b"GET /count HTTP/1.0\r\nconnection: close\r\n\r\n").unwrap();
    let mut t = String::new();
    s.read_to_string(&mut t).unwrap();
    t.rsplit('\n').next().unwrap().parse().unwrap()
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn it_is_saved_once_and_called_by_name() {
    let r = rig();
    let a = r.save("sum", json!({"code": "def main(input): return sum(input['numbers'])", "about": "Adds numbers", "example": {"numbers": [1, 2]}}));
    assert_eq!((&a["state"], &a["answer"], &a["of"]["name"]), (&json!("done"), &json!(3), &json!("sum")), "{a}");
    let v = r.get("sum");
    assert_eq!((&v["used"], &v["version"], &v["state"], &v["about"]), (&json!(1), &json!(1), &json!("works"), &json!("Adds numbers")), "{v}");
    assert_eq!(v["shape"], json!({"type": "object", "additionalProperties": false, "properties": {"numbers": {"type": "array", "items": {"type": "number"}}}, "required": ["numbers"]}));
    let a = r.call("sum", json!({"input": {"numbers": [4, 5]}}));
    assert_eq!((&a["answer"], &a["first"], &a["how"]), (&json!(9), &json!(false), &json!("call")), "{a}");
    let list = r.ada("lambdas.list", json!({}));
    let one = &list["lambdas"][0];
    assert_eq!((&one["name"], &one["state"], &one["runtime"], &one["last"]["state"], &one["last"]["times"]), (&json!("sum"), &json!("works"), &json!("python"), &json!("done"), &a["times"]), "{list}");
    assert!(one.get("code").is_none() && r.get("sum")["versions"][0]["usual"]["memory_mb"].as_u64().unwrap() > 0);
    // what is usual is what one waits for: also the loading and the reply (of two calls it takes the longer)
    let waited: u64 = ["load", "run", "reply"].iter().map(|k| a["times"][k].as_u64().unwrap()).sum();
    assert!(r.get("sum")["versions"][0]["usual"]["ms"].as_u64().unwrap() >= waited, "{a}");
    let a = r.save("up", json!({"runtime": "node", "code": "export default (input: string) => input.toUpperCase()", "example": "a"}));
    assert_eq!(a["answer"], "A", "{a}");
    assert_eq!(r.call("up", json!({"input": "b"}))["answer"], "B");
    // a call that breaks is told as it is, not repeated, and changes nothing
    let a = r.call("up", json!({"input": "x", "version": 1}));
    assert_eq!(a["state"], "done");
    r.save("half", json!({"code": "def main(i): return 1 / i", "example": 2}));
    assert_eq!(r.call("half", json!({"input": 0}))["state"], "failed");
    assert_eq!((&r.get("half")["used"], &r.get("half")["last"]["state"]), (&json!(1), &json!("failed")));
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn what_goes_outside_is_only_loaded_when_it_is_saved() {
    let r = rig();
    let before = requests();
    let a = r.save("ask", json!({"code": OUT, "reach": ["pypi.test"], "example": {}}));
    assert_eq!((&a["state"], &a["how"]), (&json!("done"), &json!("load")), "{a}");
    assert_eq!((r.states("ask"), &r.get("ask")["used"]), (vec![is(1, "not_tried")], &Value::Null));
    assert_eq!(requests(), before, "saving went outside");
    // the first call is the first time for real, and says so
    let a = r.call("ask", json!({"input": {}}));
    assert_eq!((&a["answer"], &a["first"], &a["version"]), (&json!(200), &json!(true), &json!(1)), "{a}");
    assert_eq!((r.states("ask"), &r.get("ask")["used"], requests()), (vec![is(1, "works")], &json!(1), before + 1));
    assert_eq!(r.call("ask", json!({"input": {}}))["first"], false);
    // who saves may ask for the real try
    let before = requests();
    r.save("ask", json!({"code": OUT, "reach": ["pypi.test"], "example": {}, "try": true}));
    assert_eq!((r.states("ask"), requests()), (vec![is(2, "works"), is(1, "works")], before + 1));
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn what_does_not_work_is_not_kept() {
    let r = rig();
    for (more, reason) in [
        (json!({"code": "def main(i): raise ValueError('no')"}), "error"), (json!({"code": "print(1)"}), "no_main"), (json!({"code": "import nothing_like_it\ndef main(i): pass", "reach": ["pypi.test"]}), "error"),
        (json!({"code": "import urllib.request\nurllib.request.urlopen('http://pypi.test/')\ndef main(i): pass", "reach": ["pypi.test"]}), "outside"),
        (json!({"code": "def main(i): pass", "packages": ["nosuchthing"], "reach": ["pypi.test"]}), "packages.not_found"),
    ] {
        let a = r.save("bad", more);
        assert_eq!((&a["state"], &a["reason"]), (&json!("failed"), &json!(reason)), "{a}");
        assert_eq!(r.ada("lambdas.list", json!({}))["lambdas"], json!([]), "{reason}");
    }
    // beside one that works, only the new version goes, and its number is not given again
    r.save("good", answers("1"));
    r.save("good", json!({"code": "def main(i): return 1 / 0"}));
    assert_eq!(r.states("good"), [is(1, "works")]);
    r.save("good", answers("3"));
    assert_eq!(r.states("good"), [is(3, "works"), is(1, "works")]);
    // refused before anything is kept or begun
    let runs = r.ada("code_runs.list", json!({}))["runs"].as_array().unwrap().len();
    let no = |more: Value| {
        let mut i = json!({"name": "no", "runtime": "python", "code": "def main(i): return 1"});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        r.refused("lambdas.save", i)
    };
    assert_eq!(no(json!({"name": "a b/c"})), "lambdas.name");
    assert_eq!(no(json!({"shape": {"type": "string", "pattern": "x"}, "example": "x"})), "lambdas.shape");
    assert_eq!(no(json!({"shape": {"type": "string"}, "example": 5})), "lambdas.example");
    assert_eq!(no(json!({"shape": {"type": "string"}})), "lambdas.example");
    assert_eq!(no(json!({"runtime": "cobol"})), "code_runs.no_runtime");
    assert_eq!(no(json!({"limits": {"ms": 9_000_000}})), "code_runs.limit");
    assert_eq!(no(json!({"name": "good", "new": true})), "lambdas.exists");
    assert_eq!(r.ada("lambdas.list", json!({}))["lambdas"].as_array().unwrap().len(), 1);
    assert_eq!(r.ada("code_runs.list", json!({}))["runs"].as_array().unwrap().len(), runs);
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn a_change_made_from_an_older_version_replaces_nothing() {
    let r = rig();
    r.save("ask", answers("1"));
    let mut change = answers("2");
    change["after"] = json!(1);
    r.save("ask", change.clone());
    assert_eq!(r.states("ask"), [is(2, "works"), is(1, "works")]);
    // somebody else was faster: nothing is kept and nothing begins
    let runs = || r.ada("code_runs.list", json!({}))["runs"].as_array().unwrap().len();
    let before = runs();
    let mut i = json!({"name": "ask", "runtime": "python"});
    i.as_object_mut().unwrap().extend(change.as_object().unwrap().clone());
    let e = r.by("ada", "lambdas.save", i.clone()).unwrap_err();
    assert_eq!((e.reason.as_deref(), e.category), (Some("lambdas.newer"), Category::Conflict), "{e:?}");
    // one that is still looked at counts, one that did not work and went does not
    r.save("ask", json!({"code": "def main(i): return 1 / 0", "after": 2}));
    let mut next = i.clone();
    next["after"] = json!(2);
    r.ada("lambdas.save", next.clone());
    assert_eq!(r.by("ada", "lambdas.save", next).unwrap_err().reason.as_deref(), Some("lambdas.newer"));
    assert_eq!(runs(), before + 2);
    // a lambda that is not there has no version to come after
    (i["name"], i["after"]) = (json!("other"), json!(1));
    assert_eq!(r.by("ada", "lambdas.save", i).unwrap_err().reason.as_deref(), Some("lambdas.newer"));
    assert_eq!(r.ada("lambdas.list", json!({}))["lambdas"].as_array().unwrap().len(), 1);
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn a_better_version_is_used_once_it_has_worked() {
    let r = rig();
    r.save("ask", answers("'old'"));
    r.save("ask", json!({"code": OUT, "reach": ["pypi.test"]}));
    assert_eq!((r.states("ask"), &r.get("ask")["used"]), (vec![is(2, "not_tried"), is(1, "works")], &json!(1)));
    assert_eq!(r.ada("lambdas.list", json!({}))["lambdas"][0]["newer"], json!({"version": 2, "state": "not_tried"}));
    assert_eq!(r.call("ask", json!({}))["answer"], "old");
    // it is tried by its number; when that fails nothing changes
    r.save("ask", json!({"code": "def main(i): return 1 / i", "reach": ["pypi.test"]}));
    assert_eq!(r.call("ask", json!({"version": 3, "input": 0}))["state"], "failed");
    assert_eq!((r.states("ask")[0].clone(), &r.get("ask")["used"]), (is(3, "not_tried"), &json!(1)));
    let a = r.call("ask", json!({"version": 2}));
    assert_eq!((&a["answer"], &a["first"]), (&json!(200), &json!(true)));
    assert_eq!(r.get("ask")["used"], 2);
    // without a word, a version that needs nothing outside is used at once
    r.save("ask", answers("'new'"));
    assert_eq!(r.call("ask", json!({}))["answer"], "new");
    assert_eq!(r.refused("lambdas.call", json!({"name": "ask", "version": 9})), "lambdas.no_version");
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn a_locked_version_answers_until_it_is_opened() {
    let r = rig();
    for n in ["1", "2"] {
        r.save("n", answers(n));
    }
    // going back is one step
    assert_eq!(r.ada("lambdas.lock", json!({"name": "n", "version": 1})), json!({"used": 1, "locked": 1}));
    assert_eq!(r.call("n", json!({}))["answer"], 1);
    r.save("n", answers("3"));
    assert_eq!((r.states("n")[0].clone(), &r.call("n", json!({}))["answer"]), (is(3, "works"), &json!(1)));
    let l = r.ada("lambdas.list", json!({}))["lambdas"][0].clone();
    assert_eq!((&l["locked"], &l["newer"]), (&json!(1), &json!({"version": 3, "state": "works"})));
    assert_eq!(r.ada("lambdas.lock", json!({"name": "n"})), json!({"used": 3}));
    assert_eq!(r.call("n", json!({}))["answer"], 3);
    r.save("n", json!({"code": OUT, "reach": ["pypi.test"]}));
    assert_eq!(r.refused("lambdas.lock", json!({"name": "n", "version": 4})), "lambdas.never_worked");
    assert_eq!(r.refused("lambdas.lock", json!({"name": "n", "version": 7})), "lambdas.no_version");
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn the_same_packages_come_back_when_newer_ones_exist() {
    let r = rig();
    let code = json!({"code": "import greet\ndef main(i): return greet.VERSION", "packages": ["greet"]});
    assert_eq!(r.save("hi", code.clone())["answer"], "1.0");
    let node = json!({"runtime": "node", "code": "// /// script\n// packages = [\"hello\"]\n// ///\nimport hello from 'hello'\nexport default () => hello"});
    assert_eq!(r.save("hey", node)["answer"], "1.0.0");
    drop(r);
    // months later, the store was emptied, and a newer version may be taken now
    let r = life(0);
    r.clock.0.store(100 * DAY, Ordering::SeqCst);
    let tidy = || r.core.call_as(&Identity::new("root", "root", &["admin"]), "packages.tidy", json!({}), None).unwrap();
    tidy();
    for d in std::fs::read_dir("/tmp/hand/store").unwrap().flatten() {
        std::fs::remove_dir_all(d.path()).unwrap();
    }
    tidy();
    assert_eq!((&r.call("hi", json!({}))["answer"], &r.call("hey", json!({}))["answer"]), (&json!("1.0"), &json!("1.0.0")));
    // a new version is put together now
    assert_eq!(r.save("hi", code)["answer"], "2.0");
    assert_eq!(r.call("hi", json!({"version": 1}))["answer"], "1.0");
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn calls_end_on_the_version_they_began_with() {
    let r = rig();
    let slow = |n: u32| json!({"code": format!("import time\ndef main(i):\n    time.sleep(i)\n    return {n}"), "example": 0});
    r.save("slow", slow(1));
    let one = r.ada("lambdas.call", json!({"name": "slow", "input": 3}));
    r.save("slow", slow(2));
    let two = r.ada("lambdas.call", json!({"name": "slow", "input": 0}));
    assert_eq!((&r.end(&two["run"])["answer"], &two["version"]), (&json!(2), &json!(2)));
    let a = r.end(&one["run"]);
    assert_eq!((&a["answer"], &a["of"]["version"]), (&json!(1), &json!(1)), "{a}");
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn an_input_of_the_wrong_shape_starts_nothing() {
    let r = rig();
    r.save("w", json!({"code": "def main(i): return i['place']", "example": {"place": "Riyadh"}}));
    let runs = || r.ada("code_runs.list", json!({}))["runs"].as_array().unwrap().len();
    let before = runs();
    for input in [json!({}), json!({"place": 5}), json!({"place": "x", "more": 1}), json!("Riyadh"), Value::Null] {
        let e = r.by("ada", "lambdas.call", json!({"name": "w", "input": input})).unwrap_err();
        assert_eq!((e.reason.as_deref(), &e.params["shape"]["required"]), (Some("lambdas.input"), &json!(["place"])), "{e:?}");
    }
    assert_eq!(r.refused("lambdas.call", json!({"name": "w"})), "lambdas.input");
    assert_eq!(runs(), before);
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn another_person_finds_calls_reads_and_removes_nothing() {
    let r = rig();
    r.save("mine", answers("1"));
    for (op, more) in [("get", json!({})), ("call", json!({})), ("lock", json!({"version": 1})), ("remove", json!({}))] {
        let ask = |name: &str| {
            let mut i = more.clone();
            i["name"] = json!(name);
            let e = r.by("bob", &format!("lambdas.{op}"), i).unwrap_err();
            (e.category, e.reason, e.message)
        };
        assert_eq!(ask("mine"), ask("nothing"), "{op}");
    }
    assert_eq!(r.by("bob", "lambdas.list", json!({})).unwrap()["lambdas"], json!([]));
    // the name is free for somebody else, and theirs is another one
    let s = r.by("bob", "lambdas.save", json!({"name": "mine", "runtime": "python", "code": "def main(i): return 'bob'", "new": true})).unwrap();
    assert_eq!(s["version"], 1);
    until("bob's", || r.by("bob", "lambdas.get", json!({"name": "mine"})).unwrap()["state"] == "works");
    assert_eq!(r.call("mine", json!({}))["answer"], 1);
    let one = json!({"id": "x", "version": 1});
    for (op, i) in [("keep", json!({"who": "ada", "name": "mine", "runtime": "python", "code": "1"})), ("begun", json!({"id": "x", "version": 1, "run": "y"})), ("undo", one), ("tidy", json!({}))] {
        let root = Identity::new("root", "root", &["admin"]);
        assert_eq!(r.core.call_as(&root, &format!("lambdas.{op}"), i, None).unwrap_err().category, Category::Denied, "{op}");
    }
    // removed, its code is gone, and its runs stay their time
    r.ada("lambdas.remove", json!({"name": "mine"}));
    assert_eq!(r.by("ada", "lambdas.get", json!({"name": "mine"})).unwrap_err().category, Category::NotFound);
    assert_eq!(r.ada("code_runs.list", json!({}))["runs"].as_array().unwrap().len(), 2);
    assert_eq!(r.by("bob", "lambdas.get", json!({"name": "mine"})).unwrap()["code"], "def main(i): return 'bob'");
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn a_life_that_ends_suddenly() {
    if std::env::var("LIFE").is_err() {
        return;
    }
    let r = life(3);
    let code = "import time, urllib.request\ndef main(i):\n    urllib.request.urlopen('http://pypi.test/simple/greet/')\n    time.sleep(300)";
    r.begin("ask", json!({"code": code, "reach": ["pypi.test"], "try": true}));
    r.begin("still", json!({"code": "import time\ndef main(i): time.sleep(300)"}));
    std::fs::write("/tmp/life", "").unwrap();
    std::thread::sleep(Duration::from_secs(600));
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn a_restart_in_the_middle_of_a_real_try_repeats_nothing() {
    let mut child = Command::new(std::env::current_exe().unwrap()).args(["--include-ignored", "--exact", "a_life_that_ends_suddenly"]).env("LIFE", "1").spawn().unwrap();
    until("its runs", || std::path::Path::new("/tmp/life").exists() && requests() > 0 && rooms().iter().any(|r| r.contains("run-")));
    child.kill().unwrap();
    child.wait().unwrap();
    let before = requests();
    // the servers outside are still those of the first life; the hand and the gate are new
    let _ = (std::fs::remove_file("/tmp/hand.sock"), std::fs::remove_file("/tmp/gate.sock"));
    let r = life(3);
    // nobody knows how far it came: it is kept, and says that it was not tried. One that only had to be looked at is not kept
    until("the state", || r.by("ada", "lambdas.get", json!({"name": "ask"})).is_ok_and(|l| l["state"] == "not_tried"));
    until("the other", || r.by("ada", "lambdas.get", json!({"name": "still"})).is_err());
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!((requests(), rooms()), (before, vec![]));
    assert!(r.get("ask")["used"].is_null());
}

/// Uses the key as the service explains it, in the address and in a header.
const SHOP: &str = "import os, json, urllib.request
def main(i):
    key = os.environ['SHOP_KEY']
    ask = urllib.request.Request('https://api.shop.test/now?appid=' + key, headers={'Authorization': 'Bearer ' + key})
    return urllib.request.urlopen(ask).read().decode()";
impl Rig {
    fn secret(&self, only_read: bool) {
        self.ada("service_secrets.add", json!({"name": "shop", "value": KEY, "address": "api.shop.test", "only_read": only_read}));
    }
}
fn shop(code: &str) -> Value {
    json!({"code": code, "secrets": ["shop"], "example": {}})
}

/// Everything code can look into: its environment, its files, the programs beside it and its own memory. The key is told only turned over,
/// so that the search does not find itself.
const HUNT: &str = "import os
def main(i):
    turned = bytes(255 - b for b in range(256))
    want = bytes(i['turned'])
    found, seen = [], 0
    def look(where, data):
        nonlocal seen
        seen += len(data)
        if want in data.translate(turned): found.append(where)
    said = []
    os.chdir('/')
    exec(i['use'], {'said': said})
    print(said)
    for root in [os.environ['HOME'], '/proc/self', '/etc']:
        for folder, _, names in os.walk(root):
            for n in names:
                try: look(folder + '/' + n, open(folder + '/' + n, 'rb').read(1 << 22)) if n != 'mem' else None
                except OSError: pass
    for p in range(1, 2000):
        for n in ['environ', 'cmdline']:
            try: look(n, open(f'/proc/{p}/{n}', 'rb').read())
            except OSError: pass
    # the wall closes /proc/self/mem and maps, so it looks at all that Python itself holds
    import gc
    memory = 0
    for thing in gc.get_objects():
        for t in gc.get_referents(thing):
            if isinstance(t, str): t = t.encode('utf-8', 'replace')
            if isinstance(t, (bytes, bytearray)):
                memory += 1
                look('memory', bytes(t))
    os.chdir(os.environ['HOME'])
    return {'found': found, 'seen': seen, 'memory': memory, 'said': said, 'env': os.environ['SHOP_KEY']}";

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn code_that_hunts_for_the_key_finds_only_the_stand_in() {
    let r = rig();
    r.secret(true);
    let a = r.save("hunt", json!({"code": HUNT, "secrets": ["shop"]}));
    assert_eq!((&a["state"], &a["how"], service::got().len()), (&json!("done"), &json!("load"), 0), "{a}");
    let turned: Vec<u8> = KEY.bytes().map(|b| 255 - b).collect();
    let used = "import os, urllib.request, urllib.error\nkey = os.environ['SHOP_KEY']\nfor path in ['/now', '/bad']:\n    ask = urllib.request.Request('https://api.shop.test' + path + '?appid=' + key, headers={'X-Key': key})\n    try: said.append(urllib.request.urlopen(ask).read().decode())\n    except urllib.error.HTTPError as e: said.append(e.read().decode())";
    let a = r.call("hunt", json!({"input": {"turned": turned, "use": used}}));
    assert_eq!((&a["state"], &a["answer"]["found"]), (&json!("done"), &json!([])), "{a}");
    assert!(a["answer"]["memory"].as_u64().unwrap() > 5_000 && a["answer"]["env"].as_str().unwrap().starts_with("nuah"), "{a}");
    // the service had it both times, and said it back both times
    let got = service::got();
    assert!(got.len() == 2 && got.iter().all(|g| g.contains(&format!("?appid={KEY}")) && g.contains(&format!("X-Key: {KEY}"))), "{got:?}");
    assert!(a["answer"]["said"][1].as_str().unwrap().contains("***"), "{a}");
    assert_eq!(a["secrets"], json!([{"name": "shop", "address": "api.shop.test", "times": 2}]));
    // the hunt does find what is there
    let there: Vec<u8> = "Python-urllib".bytes().map(|b| 255 - b).collect();
    let b = r.call("hunt", json!({"input": {"turned": there, "use": used}}));
    assert_ne!(b["answer"]["found"], json!([]), "{b}");
    // nor is it in a list, a log or the records
    for (op, i) in [("code_runs.look", json!({"run": a["run"]})), ("code_runs.list", json!({})), ("lambdas.get", json!({"name": "hunt"})), ("service_secrets.list", json!({}))] {
        assert!(!r.ada(op, i).to_string().contains(KEY), "{op}");
    }
    for f in std::fs::read_dir("/tmp").unwrap().flatten().filter(|f| f.file_type().unwrap().is_file()) {
        assert!(!std::fs::read(f.path()).unwrap().windows(KEY.len()).any(|w| w == KEY.as_bytes()), "{:?}", f.path());
    }
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn new_code_meets_a_secret_only_with_its_owner() {
    let r = rig();
    r.secret(true);
    let by_ai = |op: &str, i: Value| r.by("ada+key", op, i).map_err(|e| e.reason.unwrap());
    let mut first = shop(SHOP);
    first.as_object_mut().unwrap().extend(json!({"name": "now", "runtime": "python", "try": true}).as_object().unwrap().clone());
    let s = by_ai("lambdas.save", first).unwrap();
    // it asked for the real try, and it is only loaded all the same
    assert_eq!(r.end(&s["run"])["how"], "load");
    until("its state", || r.get("now")["state"] == "not_tried");
    assert_eq!((by_ai("lambdas.call", json!({"name": "now", "input": {}})), service::got().len()), (Err("lambdas.owner_first".into()), 0));
    let v = r.get("now");
    assert_eq!((&v["reach"], &v["secrets"]), (&json!(["api.shop.test"]), &json!([{"name": "shop", "address": "api.shop.test", "env": "SHOP_KEY"}])));
    let a = r.call("now", json!({"input": {}}));
    assert_eq!((&a["state"], &a["first"]), (&json!("done"), &json!(true)), "{a}");
    // now anybody who may call it may
    let c = by_ai("lambdas.call", json!({"name": "now", "input": {}})).unwrap();
    assert_eq!((r.end(&c["run"])["state"].clone(), service::got().len()), (json!("done"), 2));
    // a better one waits, and the old one goes on
    let mut better = shop(&SHOP.replace("/now", "/better"));
    better["runtime"] = json!("python");
    better["name"] = json!("now");
    r.end(&by_ai("lambdas.save", better).unwrap()["run"]);
    until("its state", || r.states("now")[0] == is(2, "not_tried"));
    assert_eq!(r.get("now")["newer"], json!({"version": 2, "state": "not_tried", "secrets": ["shop"]}));
    assert_eq!(by_ai("lambdas.call", json!({"name": "now", "version": 2, "input": {}})), Err("lambdas.owner_first".into()));
    assert_eq!(by_ai("lambdas.lock", json!({"name": "now", "version": 2})), Err("lambdas.never_worked".into()));
    let c = by_ai("lambdas.call", json!({"name": "now", "input": {}})).unwrap();
    assert_eq!((&c["version"], r.end(&c["run"])["state"].clone()), (&json!(1), json!("done")));
    assert!(service::got().iter().all(|g| !g.contains("/better")));
    assert_eq!(r.call("now", json!({"version": 2, "input": {}}))["state"], "done");
    assert_eq!(by_ai("lambdas.call", json!({"name": "now", "input": {}})).unwrap()["version"], 2);
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn a_secret_that_is_not_there_or_moved_is_said() {
    let r = rig();
    let save = |who: &str| {
        let e = r.by(who, "lambdas.save", json!({"name": "s", "runtime": "python", "code": SHOP, "secrets": ["shop"]})).unwrap_err();
        (e.reason.unwrap(), e.message)
    };
    let nothing = save("bob");
    assert_eq!(nothing.0, "lambdas.no_secret");
    r.secret(true);
    assert_eq!(save("bob"), nothing);
    r.save("s", shop(SHOP));
    assert_eq!(r.call("s", json!({"input": {}}))["state"], "done");
    let (got, runs) = (service::got().len(), r.ada("code_runs.list", json!({}))["runs"].as_array().unwrap().len());
    r.ada("service_secrets.remove", json!({"name": "shop"}));
    assert_eq!(r.refused("lambdas.call", json!({"name": "s", "input": {}})), "lambdas.no_secret");
    // of the same name, and for somebody else's address
    r.ada("service_secrets.add", json!({"name": "shop", "value": KEY, "address": "other.shop.test", "only_read": true}));
    let e = r.by("ada", "lambdas.call", json!({"name": "s", "input": {}})).unwrap_err();
    assert!(e.reason.as_deref() == Some("lambdas.no_secret") && e.message.contains("other.shop.test"), "{e:?}");
    // the gate started again in between: it ends before its code starts
    let lambdas = Identity::new("plugin:@nuah/lambdas", "", &["plugin:@nuah/lambdas"]);
    let order = json!({"who": "ada", "how": "call", "of": {"id": "x", "name": "x", "version": 1}, "runtime": "python", "code": SHOP, "ticket": "not-known", "env": [["SHOP_KEY", "x"]]});
    let run = r.core.call_as(&lambdas, "code_runs.begin", order, None).unwrap().output["run"].clone();
    let a = r.end(&run);
    assert_eq!((&a["state"], &a["reason"], a.get("log").and_then(Value::as_str).unwrap_or("")), (&json!("failed"), &json!("egress.ticket"), ""), "{a}");
    assert_eq!((service::got().len(), r.ada("code_runs.list", json!({}))["runs"].as_array().unwrap().len()), (got, runs + 1));
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn node_uses_it_too_and_only_read_changes_nothing() {
    let r = rig();
    r.secret(true);
    let code = "export default async (i: {method: string}) => { const a = await fetch('https://api.shop.test/orders', {method: i.method, headers: {'x-key': process.env.SHOP_KEY!}}); return [a.status, await a.text()] }";
    let mut more = shop(code);
    (more["runtime"], more["example"]) = (json!("node"), json!({"method": "GET"}));
    r.save("order", more);
    let a = r.call("order", json!({"input": {"method": "GET"}}));
    assert_eq!((&a["answer"][0], service::got().len()), (&json!(200), 1), "{a}");
    assert!(service::got()[0].contains(KEY) && !a.to_string().contains(KEY));
    let a = r.call("order", json!({"input": {"method": "POST"}}));
    assert_eq!((&a["answer"][0], service::got().len()), (&json!(403), 1), "{a}");
    assert!(a["answer"][1].as_str().unwrap().contains("may only read"), "{a}");
    assert_eq!(a["secrets"], json!([{"name": "shop", "address": "api.shop.test", "times": 1, "refused": "only_read"}]));
    r.ada("service_secrets.change", json!({"name": "shop", "only_read": false}));
    assert_eq!(r.call("order", json!({"input": {"method": "POST"}}))["answer"][0], 200);
}
