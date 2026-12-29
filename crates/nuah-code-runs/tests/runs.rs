// SPDX-License-Identifier: Apache-2.0
//! The whole way of a run through real rooms, a real gate and real package tools. Only the package servers are stand-ins.
//! Every test has a container of its own: `tests/run.sh`.
#![cfg(target_os = "linux")]
use base64::{engine::general_purpose::STANDARD, Engine};
use nuah_adapters::*;
use nuah_egress::{Egress, Gate, Net};
use nuah_kernel::*;
use nuah_wall_light::{Hand, WallLight};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::os::unix::net::{UnixListener, UnixStream};
use std::process::Command;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const SERVER: &str = "127.0.0.1:9100";
const DAY: i64 = 86_400_000;
const MARK: &str = "MARK_7f3a91c2";

struct Through;
impl Net for Through {
    fn look_up(&self, _: &str) -> std::io::Result<Vec<IpAddr>> {
        Ok(vec!["93.184.215.14".parse().unwrap()])
    }
    fn connect(&self, _: SocketAddr) -> std::io::Result<TcpStream> {
        TcpStream::connect(SERVER)
    }
}
/// The stand-in, the hand, the gate, and a second way to the hand on which a start is never passed on.
#[allow(clippy::zombie_processes)] // it lives as long as the container
fn world() {
    Command::new("python3").args([&std::env::var("REGISTRY").unwrap(), "9100"]).spawn().unwrap();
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
    let gate = Arc::new(Gate::new(nuah_egress::Config::default(), Box::new(Through)));
    let l = UnixListener::bind("/tmp/gate.sock").unwrap();
    std::thread::spawn(move || gate.serve(l));
    let l = UnixListener::bind("/tmp/held.sock").unwrap();
    std::thread::spawn(move || {
        for from in l.incoming().map(|s| s.unwrap()) {
            std::thread::spawn(move || pass_on(from));
        }
    });
    until("the stand-in", || TcpStream::connect(SERVER).is_ok());
}
fn pass_on(mut from: UnixStream) {
    let (mut line, mut b) = (vec![], [0]);
    while line.last() != Some(&b'\n') {
        if from.read(&mut b).unwrap_or(0) == 0 {
            return;
        }
        line.push(b[0]);
    }
    if serde_json::from_slice::<Value>(&line).unwrap()["order"] == "start" {
        std::fs::write("/tmp/held", "").unwrap();
        std::thread::sleep(Duration::from_secs(600));
    }
    let mut to = UnixStream::connect("/tmp/hand.sock").unwrap();
    to.write_all(&line).unwrap();
    let (mut a, mut b) = (from.try_clone().unwrap(), to.try_clone().unwrap());
    std::thread::spawn(move || std::io::copy(&mut a, &mut b));
    let _ = std::io::copy(&mut to, &mut from);
    let _ = from.shutdown(std::net::Shutdown::Both);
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
/// Everything that is logged, down to the smallest.
#[derive(Clone, Default)]
struct Heard(Arc<Mutex<String>>);
impl nuah_kernel::telemetry::LogAdapter for Heard {
    fn name(&self) -> &str {
        "heard"
    }
    fn min_level(&self) -> Level {
        Level::Debug
    }
    fn record(&self, r: &nuah_kernel::telemetry::Record) {
        *self.0.lock().unwrap() += &(serde_json::to_string(r).unwrap() + "\n");
    }
}
impl Plugin for Heard {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/log", "version": "1", "fills": "log"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Log(Arc::new(self.clone()))))
    }
}

/// Stands where a plugin stands that keeps code: it has code run for a person, and hears how it ended.
#[derive(Clone, Default)]
struct Keeper(Arc<Mutex<Vec<Value>>>);
impl Plugin for Keeper {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@nuah/lambdas", "version": "1", "namespaces": ["keeper"],
            "imports": {"runs": {"plugin": "@nuah/code-runs", "version": ">=0.1.0", "operations": ["code_runs.begin"], "events": ["code_runs.ended"]}},
            "listeners": [{"id": "keeper.hear", "from": "runs", "on": ["code_runs.ended"], "handler": "keeper.hear"}],
            "operations": {"keeper.begin": {"kind": "outbound"}}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.outbound("keeper.begin", |cx, i| cx.call_as_self("code_runs.begin", i));
        let heard = self.0.clone();
        b.listener("keeper.hear", move |_, d| {
            heard.lock().unwrap().push(d.event.data.clone());
            Ok(())
        });
    }
}

struct Rig {
    core: Core,
    clock: Later,
    heard: Heard,
    keeper: Keeper,
    services: Option<Services>,
}
fn rig() -> Rig {
    world();
    life("/tmp/hand.sock", json!({}))
}
fn life(socket: &str, line: Value) -> Rig {
    let (clock, heard, keeper) = (Later::default(), Heard::default(), Keeper::default());
    let plugins: Vec<Arc<dyn Plugin>> = vec![
        Arc::new(AdapterSqlite), Arc::new(PolicyRoles), Arc::new(AuthLocal), Arc::new(clock.clone()), Arc::new(heard.clone()), Arc::new(StdIds), Arc::new(nuah_files::Files), Arc::new(nuah_files::FilesDb),
        Arc::new(Egress), Arc::new(nuah_walls::Walls), Arc::new(WallLight), Arc::new(nuah_runtimes::Runtimes), Arc::new(nuah_runtime_python::RuntimePython), Arc::new(nuah_runtime_node::RuntimeNode),
        Arc::new(nuah_package_store::PackageStore::default()), Arc::new(nuah_run_limits::RunLimits::default()), Arc::new(nuah_code_runs::CodeRuns::default()), Arc::new(keeper.clone()),
    ];
    let manifests: Vec<Manifest> = plugins.iter().map(|p| p.manifest()).collect();
    let mut p = Profile { name: "test".into(), enabled: manifests.iter().map(|m| m.id.clone()).collect(), ..Default::default() };
    for m in &manifests {
        p.grants.insert(m.id.clone(), nuah_kernel::asks(m, manifests.iter()).into_iter().map(|a| a.grant).collect());
    }
    for (id, s) in [
        ("db-sqlite", json!({"path": "/tmp/runs.db"})), ("egress", json!({"socket": "/tmp/gate.sock"})), ("wall-light", json!({"socket": socket})), ("run-limits", line),
        ("runtime-python", json!({"index": "http://pypi.test/simple", "files_host": "files.test"})), ("runtime-node", json!({"registry": "http://npm.test/"})),
    ] {
        p.settings.insert(format!("@nuah/{id}"), s);
    }
    let core = Core::start(&Distribution { name: "test".into(), catalog: Catalog(plugins), profile: p }).unwrap_or_else(|e| panic!("{e:#?}"));
    let services = Some(core.start_services().unwrap());
    Rig { core, clock, heard, keeper, services }
}
impl Rig {
    fn by(&self, who: &str, role: &str, op: &str, i: Value) -> Result<Value> {
        self.core.call_as(&Identity::new(who, who, &[role]), op, i, None).map(|r| r.output)
    }
    fn ada(&self, op: &str, i: Value) -> Result<Value> {
        self.by("ada", "member", op, i)
    }
    fn send(&self, i: Value) -> String {
        self.ada("code_runs.start", i).unwrap_or_else(|e| panic!("{e:?}"))["run"].as_str().unwrap().into()
    }
    fn look(&self, run: &str) -> Value {
        self.ada("code_runs.look", json!({"run": run})).unwrap()
    }
    fn wait(&self, run: &str, state: &str) {
        until(state, || self.look(run)["state"] == state);
    }
    fn end(&self, run: &str) -> Value {
        until("the end", || !["waiting", "working"].contains(&self.look(run)["state"].as_str().unwrap()));
        self.look(run)
    }
    fn run(&self, i: Value) -> Value {
        self.end(&self.send(i))
    }
    fn python(&self, code: &str) -> Value {
        self.run(json!({"runtime": "python", "code": code}))
    }
    fn node(&self, code: &str) -> Value {
        self.run(json!({"runtime": "node", "code": code}))
    }
    /// Code that a plugin keeps, run for ada.
    fn kept_code(&self, how: &str, more: Value) -> Value {
        let mut i = json!({"who": "ada", "of": {"id": "l1", "name": "weather", "version": 3}, "how": how, "runtime": "python"});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let run = self.ada("keeper.begin", i).unwrap_or_else(|e| panic!("{e:?}"))["run"].as_str().unwrap().to_string();
        self.end(&run)
    }
    fn kept(&self, run: &str) -> Value {
        self.ada("code_runs.get", json!({"run": run})).unwrap()
    }
    fn refused(&self, i: Value) -> (String, String) {
        let e = self.ada("code_runs.start", i).unwrap_err();
        (e.reason.unwrap_or_default(), e.message)
    }
    fn file(&self, run: &str, name: &str) -> Vec<u8> {
        let (mut all, mut index) = (vec![], 0);
        loop {
            let p = self.ada("code_runs.file", json!({"run": run, "name": name, "index": index})).unwrap();
            all.extend(STANDARD.decode(p["data"].as_str().unwrap()).unwrap());
            index += 1;
            if index == p["pieces"].as_u64().unwrap() {
                return all;
            }
        }
    }
    fn nothing_is_left(&self) {
        until("an empty house", || rooms().is_empty() && self.by("root", "admin", "limits.now", json!({})).unwrap()["working"] == 0);
    }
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

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn code_in_answer_out() {
    let r = rig();
    let code = "import json\ndef main(input, files):\n    print('hello')\n    return {'sum': sum(input), 'text': open(files['a.txt']).read()}, {'out.csv': 'a,b\\n1,2\\n', 'p.png': b'\\x89PNG\\r\\n\\x1a\\n'}\n";
    let a = r.run(json!({"runtime": "python", "code": code, "input": [1, 2, 3], "files": [{"name": "a.txt", "data": STANDARD.encode("beside")}]}));
    assert_eq!((&a["state"], &a["answer"]), (&json!("done"), &json!({"sum": 6, "text": "beside"})), "{a}");
    assert_eq!(a["log"], "hello\n");
    assert_eq!(a["files"], json!([{"name": "out.csv", "type": "text/csv", "size": 8, "pieces": 1}, {"name": "p.png", "type": "image/png", "size": 8, "pieces": 1}]));
    assert_eq!(r.file(a["run"].as_str().unwrap(), "out.csv"), b"a,b\n1,2\n");
    assert!(a["ms"].as_u64().unwrap() > 0 && a["memory_mb"].is_u64(), "{a}");

    let code = "import fs from 'node:fs'\ntype In = number[]\nexport default async (input: In, files: Record<string, string>) => {\n  console.log('hello')\n  return [{ sum: input.reduce((a, b) => a + b, 0), text: fs.readFileSync(files['a.txt'], 'utf8') }, { 'b.bin': new Uint8Array([0, 1]) }]\n}\n";
    let a = r.run(json!({"runtime": "node", "code": code, "input": [1, 2, 3], "files": [{"name": "a.txt", "data": STANDARD.encode("beside")}]}));
    assert_eq!((&a["state"], &a["answer"]), (&json!("done"), &json!({"sum": 6, "text": "beside"})), "{a}");
    assert_eq!(a["log"], "hello\n");
    assert_eq!(r.file(a["run"].as_str().unwrap(), "b.bin"), [0, 1]);
    let all = r.ada("code_runs.list", json!({})).unwrap();
    assert_eq!(all["runs"].as_array().unwrap().len(), 2);
    r.nothing_is_left();
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn it_says_where_the_time_went() {
    let r = rig();
    for a in [r.python("import time\ntime.sleep(0.6)"), r.node("await new Promise(r => setTimeout(r, 600))")] {
        let t = |k: &str| a["times"][k].as_u64().unwrap_or_else(|| panic!("{k}: {a}"));
        assert!((600..1500).contains(&t("run")), "only the code itself: {a}");
        assert!(t("load") > 0 && t("load") < 3000 && t("reply") < 600 && t("wait") < 600, "{a}");
        let all = r.ada("code_runs.list", json!({})).unwrap();
        let one = all["runs"].as_array().unwrap().iter().find(|o| o["run"] == a["run"]).unwrap();
        assert_eq!((&one["times"], &one["memory_mb"], &one["limits"], &one["ms"]), (&a["times"], &a["memory_mb"], &a["limits"], &a["ms"]));
        assert!(one.get("log").is_none() && one.get("answer").is_none(), "a list stays short: {one}");
    }
    // the room says when its code began, and a room is not believed
    let lies = "import json, os\nopen('result.bin', 'w').close()\njson.dump({'none': True, 'began': -5, 'over': 9e15, 'files': []}, open('result.json', 'w'))\nos._exit(0)";
    let a = r.python(lies);
    let sum: u64 = ["load", "run", "reply"].iter().map(|k| a["times"][k].as_u64().unwrap()).sum();
    assert!(a["state"] == "done" && sum < 5000, "{a}");
    // stopped by a limit, it cannot say so any more; what is known is told
    let a = r.run(json!({"runtime": "python", "code": "while True: pass", "limits": {"ms": 700}}));
    assert!(a["limit"] == "time" && a["times"]["run"].as_u64().unwrap() >= 600, "{a}");
    // nothing ran
    let a = r.run(json!({"runtime": "python", "packages": ["nosuchthing"], "code": "print(1)"}));
    assert_eq!((&a["times"]["run"], &a["times"]["reply"]), (&json!(0), &json!(0)), "{a}");
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn it_says_when_each_line_was_printed() {
    let r = rig();
    let python = "import sys, time\nprint('a')\nprint('b')\ntime.sleep(0.4)\nsys.stdout.write('c')\ntime.sleep(0.3)\nsys.stdout.write('c\\n')\ntime.sleep(0.3)\nprint('d')";
    let node = "const w = ms => new Promise(r => setTimeout(r, ms))\nconsole.log('a\\nb')\nawait w(400)\nprocess.stdout.write('c')\nawait w(300)\nprocess.stdout.write('c\\n')\nawait w(300)\nconsole.log('d')";
    for (runtime, code) in [("python", python), ("node", node)] {
        let run = r.ada("code_runs.start", json!({"runtime": runtime, "code": code})).unwrap()["run"].as_str().unwrap().to_string();
        // while it goes on they are there too
        until("its words", || r.look(&run)["log"].as_str().unwrap().starts_with("a\nb\n"));
        let early = r.look(&run);
        assert!(early["state"] == "working" && early["stamps"][0][0] == 0 && early["since"].is_i64(), "{early}");
        let a = r.end(&run);
        assert_eq!(a["log"], "a\nb\ncc\nd\n");
        // the time of a line is that of the last stamp at or before it, counted from when its turn came
        let at = |line: i64| {
            let all = a["stamps"].as_array().unwrap_or_else(|| panic!("no stamps: {a}"));
            all.iter().rfind(|s| s[0].as_i64().unwrap() <= line).unwrap()[1].as_i64().unwrap() - a["since"].as_i64().unwrap()
        };
        let load = a["times"]["load"].as_i64().unwrap();
        assert!(at(0) >= load && at(0) < load + 300 && at(1) - at(0) < 100, "{a}");
        // a line that comes in parts has the time of its first letter
        assert!((390..600).contains(&(at(2) - at(1))) && (590..900).contains(&(at(3) - at(2))), "{a}");
        assert_eq!((&r.kept(&run)["stamps"], &r.kept(&run)["since"]), (&a["stamps"], &a["since"]));
        // who goes on reading gets the stamps of the lines from there on
        let rest = r.ada("code_runs.look", json!({"run": run, "from": 4})).unwrap();
        assert!(rest["log"] == "cc\nd\n" && rest["stamps"][0][0] == 2 && rest["stamps"].as_array().unwrap().len() == 2, "{rest}");
    }
    // a lot of lines: the list of stamps stays short
    let a = r.run(json!({"runtime": "python", "code": "import os\nfor i in range(200000): os.write(1, b'x\\n')"}));
    assert!(a["log"].as_str().unwrap().len() == 400_000 && a["stamps"].as_array().unwrap().len() < 6000, "{} stamps", a["stamps"].as_array().map_or(0, Vec::len));
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn a_script_without_main_answers_with_its_output() {
    let r = rig();
    for a in [r.python("print(6 * 7)\nopen('out/n.txt', 'w').write('x')"), r.node("import fs from 'node:fs'\nconsole.log(6 * 7)\nfs.writeFileSync('out/n.txt', 'x')")] {
        assert_eq!((&a["state"], &a["answer"], &a["files"][0]["name"]), (&json!("done"), &json!("42"), &json!("n.txt")), "{a}");
        assert_eq!(r.kept(a["run"].as_str().unwrap())["log"], "42\n");
    }
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn packages_may_be_named_in_the_code() {
    let r = rig();
    let a = r.run(json!({"runtime": "python", "packages": ["greet"], "code": "# /// script\n# dependencies = [\"helper\"]\n# ///\nimport greet, helper\ndef main(i, f): return [greet.VERSION, helper.VERSION]"}));
    assert_eq!((&a["answer"], &a["versions"]), (&json!(["1.0", "1.5"]), &json!({"greet": "1.0", "helper": "1.5"})), "{a}");
    let a = r.node("// /// script\n// packages = [\"hello\"]\n// ///\nimport hello from 'hello'\nexport default () => hello");
    assert_eq!((&a["answer"], &a["versions"]["hello"]), (&json!("1.0.0"), &json!("1.0.0")), "{a}");
    let a = r.run(json!({"runtime": "python", "packages": ["nosuchthing"], "code": "print(1)"}));
    assert!(a["state"] == "failed" && a["reason"] == "packages.not_found" && a["why"].as_str().unwrap().contains("nosuchthing"), "{a}");
    assert_eq!(r.refused(json!({"runtime": "python", "packages": ["a b; c"], "code": "print(1)"})).0, "code_runs.package");
    assert_eq!(r.refused(json!({"runtime": "python", "code": "# /// script\n# dependencies = x\n# ///"})).0, "code_runs.script");
    assert_eq!(r.refused(json!({"runtime": "cobol", "code": "x"})).0, "code_runs.no_runtime");
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn the_code_is_nowhere_afterwards() {
    let r = rig();
    let good = format!("def main(i, f):\n    x = '{MARK}'\n    return 1");
    let raises = format!("def main(i, f):\n    x = 1; raise ValueError('no') # {MARK}");
    let wrong = format!("def main(i, f):\n    return ) # {MARK}");
    let thread = format!("import threading, warnings, traceback\ndef t():\n    1 / 0 # {MARK}\ndef main(i, f):\n    warnings.warn('w') # {MARK}\n    try: t() # {MARK}\n    except Exception: traceback.print_exc()\n    x = threading.Thread(target=t); x.start(); x.join()\n    return 1");
    let js = format!("export default () => {{\n  null.x // {MARK}\n}}");
    let js_wrong = format!("export default () => {{ return ) // {MARK}\n}}");
    let mut shown = vec![];
    for (runtime, code, line) in [("python", good, 0), ("python", raises, 2), ("python", wrong, 2), ("python", thread, 0), ("node", js, 2), ("node", js_wrong, 1)] {
        let a = r.run(json!({"runtime": runtime, "code": code, "packages": if runtime == "python" { json!(["greet"]) } else { json!([]) }}));
        assert_eq!(a["state"], if line == 0 { "done" } else { "failed" }, "{a}");
        let kept = r.kept(a["run"].as_str().unwrap());
        assert!(!kept.to_string().contains(MARK), "{kept}");
        if line > 0 {
            assert!(kept["why"].as_str().unwrap().ends_with(&format!("Error in line {line}")), "{kept}");
            shown.push(a["why"].as_str().unwrap().contains(MARK));
        }
    }
    // whoever sent it is told the line itself, as long as the program remembers
    assert!(shown[0] && shown[1], "{shown:?}");
    r.nothing_is_left();
    r.core.flush_telemetry(Duration::from_secs(1));
    assert!(r.heard.0.lock().unwrap().len() > 100, "the log was not heard");
    assert!(!r.heard.0.lock().unwrap().contains(MARK));
    let found = Command::new("grep").args(["-rlaF", MARK, "/tmp"]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&found.stdout), "");
    // the search does find what is there
    let run = r.send(json!({"runtime": "python", "code": format!("print('{MARK}')")}));
    r.end(&run);
    let found = Command::new("grep").args(["-rlaF", MARK, "/tmp"]).output().unwrap();
    assert!(String::from_utf8_lossy(&found.stdout).contains("runs.db"));
}

/// Not a test of its own: the program that is killed in the tests below.
#[test]
#[ignore = "needs the container of tests/run.sh"]
fn a_life_that_ends_suddenly() {
    let Ok(socket) = std::env::var("LIFE") else { return };
    let r = life(&socket, json!({"at_once": 1}));
    let slow = |n: u32| json!({"runtime": "python", "code": format!("import time\nprint('begun')\nopen('out/{n}', 'w').close()\ntime.sleep(300)")});
    let (first, second) = (r.send(slow(1)), r.send(slow(2)));
    std::fs::write("/tmp/life.new", format!("{first} {second}")).unwrap();
    std::fs::rename("/tmp/life.new", "/tmp/life").unwrap();
    std::thread::sleep(Duration::from_secs(600));
}
/// Start such a program, kill it at the right moment, and answer its two runs: one had begun, one still waited.
fn killed(socket: &str, when: impl Fn() -> bool) -> (String, String) {
    let me = std::env::current_exe().unwrap();
    let mut child = Command::new(me).args(["--include-ignored", "--exact", "a_life_that_ends_suddenly"]).env("LIFE", socket).spawn().unwrap();
    until("its runs", || std::path::Path::new("/tmp/life").exists());
    until("the moment", when);
    child.kill().unwrap();
    child.wait().unwrap();
    let ids = std::fs::read_to_string("/tmp/life").unwrap();
    let (a, b) = ids.split_once(' ').unwrap();
    (a.into(), b.into())
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn restart_in_the_middle_is_unknown_and_not_repeated() {
    world();
    let (begun, waited) = killed("/tmp/hand.sock", || !rooms().is_empty());
    assert!(!rooms().is_empty());
    let r = life("/tmp/hand.sock", json!({}));
    until("the end", || r.kept(&begun)["reason"] == "restarted" && r.kept(&waited)["reason"] == "restarted");
    let (a, b) = (r.look(&begun), r.look(&waited));
    assert_eq!((&a["state"], &b["state"]), (&json!("unknown"), &json!("failed")), "{a} {b}");
    assert!(b["why"].as_str().unwrap().contains("Nothing ran"), "{b}");
    r.nothing_is_left();
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(rooms(), [""; 0]);
    assert_eq!(r.python("print(1)")["state"], "done");
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn the_record_is_written_before_the_room() {
    world();
    // the start was sent and never arrived: the record already says that it began
    let (begun, _) = killed("/tmp/held.sock", || std::path::Path::new("/tmp/held").exists());
    assert_eq!(rooms(), [""; 0]);
    let r = life("/tmp/hand.sock", json!({}));
    until("the end", || r.kept(&begun)["reason"] == "restarted");
    assert_eq!(r.look(&begun)["state"], "unknown");
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn an_orderly_stop_ends_what_goes_on() {
    let mut r = rig();
    let run = r.send(json!({"runtime": "python", "code": "import time\nprint('a', flush=True)\ntime.sleep(300)"}));
    until("its words", || r.look(&run)["log"] == "a\n");
    let t = Instant::now();
    r.services.take().unwrap().stop();
    assert!(t.elapsed() < Duration::from_secs(9), "{:?}", t.elapsed());
    assert_eq!(rooms(), [""; 0]);
    let r = life("/tmp/hand.sock", json!({}));
    let a = r.look(&run);
    assert_eq!((&a["state"], &a["log"]), (&json!("stopped"), &json!("a\n")), "{a}");
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn another_person_gets_the_same_answer_as_for_a_run_that_does_not_exist() {
    let r = rig();
    let run = r.send(json!({"runtime": "python", "code": "def main(i, f): return 1, {'a.txt': 'x'}"}));
    r.end(&run);
    for (op, more) in [("look", json!({})), ("get", json!({})), ("stop", json!({})), ("remove", json!({})), ("file", json!({"name": "a.txt"}))] {
        let ask = |who: &str, role: &str, run: &str| {
            let mut i = more.clone();
            i["run"] = json!(run);
            let e = r.by(who, role, &format!("code_runs.{op}"), i).unwrap_err();
            (e.category, e.reason, e.message)
        };
        assert_eq!(ask("bob", "member", &run), ask("bob", "member", "nothing"), "{op}");
        assert_eq!(ask("root", "admin", &run), ask("root", "admin", "nothing"), "{op}");
    }
    assert_eq!(r.by("bob", "member", "code_runs.list", json!({})).unwrap()["runs"], json!([]));
    assert_eq!(r.by("eve", "guest", "code_runs.start", json!({"runtime": "python", "code": "1"})).unwrap_err().category, Category::Denied);
    for op in ["work", "note", "lose", "drop"] {
        assert_eq!(r.by("root", "admin", &format!("code_runs.{op}"), if op == "note" { json!({"run": run, "set": {}}) } else { json!({"run": run}) }).unwrap_err().category, Category::Denied, "{op}");
    }
    r.ada("code_runs.remove", json!({"run": run})).unwrap();
    assert_eq!(r.ada("code_runs.look", json!({"run": run})).unwrap_err().category, Category::NotFound);
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn a_file_of_somebody_else_cannot_be_an_input() {
    let r = rig();
    let put = |who: &str| r.by(who, "member", "files.put", json!({"name": "s.txt", "data": STANDARD.encode(who)})).unwrap()["id"].clone();
    let code = "def main(i, files): return open(files['s.txt']).read()";
    let (mine, theirs) = (put("ada"), put("bob"));
    assert_eq!(r.run(json!({"runtime": "python", "code": code, "files": [{"name": "s.txt", "file": mine}]}))["answer"], "ada");
    assert_eq!(r.refused(json!({"runtime": "python", "code": code, "files": [{"name": "s.txt", "file": theirs}]})), r.refused(json!({"runtime": "python", "code": code, "files": [{"name": "s.txt", "file": "nothing"}]})));
    for name in ["../x", "code.py", "input.json", "out", ".."] {
        assert_eq!(r.refused(json!({"runtime": "python", "code": code, "files": [{"name": name, "data": ""}]})).0, "code_runs.file_name", "{name}");
    }
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn an_answer_that_is_not_json_or_too_big_says_so() {
    let r = rig();
    for (runtime, code, reason) in [
        ("python", "def main(i, f): return object()", "not_json"),
        ("python", "def main(i, f): return float('nan')", "not_json"),
        ("python", "def main(i, f): return 'x' * (2 << 20)", "too_big"),
        ("python", "def main(i, f): return 1, {'a': bytes(21 << 20)}", "files"),
        ("python", "import sys\nsys.exit(3)", "ended"),
        ("python", "import os, signal\nos.kill(os.getpid(), signal.SIGKILL)", "ended"),
        ("node", "export default () => 1n", "not_json"),
        ("node", "export default () => 'x'.repeat(2 << 20)", "too_big"),
        ("node", "process.exit(3)", "ended"),
    ] {
        let a = r.run(json!({"runtime": runtime, "code": code}));
        assert_eq!((&a["state"], &a["reason"]), (&json!("failed"), &json!(reason)), "{code}: {a}");
    }
    // what the room writes itself is not believed
    let a = r.python("import json, os\njson.dump({'answer': 1, 'files': [{'name': '../x', 'size': 0}]}, open('result.json', 'w'))\nos._exit(0)");
    assert_eq!((&a["state"], &a["reason"]), (&json!("failed"), &json!("files")), "{a}");
    // a file of several pieces comes back whole
    let a = r.python("def main(i, f): return 1, {'a': bytes(range(256)) * (28 << 10)}");
    assert_eq!(a["files"][0]["pieces"], 3, "{a}");
    let back = r.file(a["run"].as_str().unwrap(), "a");
    assert!(back.len() == 7 << 20 && back.chunks(256).all(|c| c.iter().enumerate().all(|(i, b)| i == *b as usize)));
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn stop_works_while_waiting_fetching_and_running() {
    world();
    let r = life("/tmp/hand.sock", json!({"at_once": 1, "for_one": 1}));
    let sleeps = json!({"runtime": "python", "code": "import time\nprint('a', flush=True)\ntime.sleep(300)"});
    let (running, waiting) = (r.send(sleeps.clone()), r.send(sleeps));
    until("its words", || r.look(&running)["log"] == "a\n");
    let w = r.look(&waiting);
    assert_eq!((&w["state"], &w["place"]), (&json!("waiting"), &json!(1)), "{w}");
    for run in [&waiting, &running] {
        assert_eq!(r.ada("code_runs.remove", json!({"run": run})).unwrap_err().reason.as_deref(), Some("code_runs.working"));
        let t = Instant::now();
        assert_eq!(r.ada("code_runs.stop", json!({"run": run})).unwrap()["state"], "stopped");
        assert!(t.elapsed() < Duration::from_secs(5));
        assert_eq!(r.kept(run)["state"], "stopped");
    }
    r.nothing_is_left();
    let fetching = r.send(json!({"runtime": "python", "packages": ["slow"], "code": "print('ran')"}));
    r.wait(&fetching, "working");
    std::thread::sleep(Duration::from_secs(1));
    let t = Instant::now();
    assert_eq!(r.ada("code_runs.stop", json!({"run": fetching})).unwrap()["state"], "stopped");
    assert!(t.elapsed() < Duration::from_secs(2));
    // the next one does not wait for what still fetches, and the stopped one never starts
    assert_eq!(r.python("print(1)")["state"], "done");
    std::thread::sleep(Duration::from_secs(33));
    let a = r.kept(&fetching);
    assert_eq!((&a["state"], &a["log"]), (&json!("stopped"), &json!("")), "{a}");
    assert_eq!(r.ada("code_runs.stop", json!({"run": fetching})).unwrap()["state"], "stopped");
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn results_go_after_7_days() {
    let r = rig();
    let run = r.send(json!({"runtime": "python", "code": "def main(i, f): return 1, {'a.txt': 'KEPTFORAWHILE'}"}));
    r.end(&run);
    let tidy = || r.by("root", "admin", "code_runs.tidy", json!({})).unwrap()["expired"].clone();
    r.clock.0.store(6 * DAY, Ordering::SeqCst);
    assert_eq!(tidy(), 0);
    assert_eq!(r.file(&run, "a.txt"), b"KEPTFORAWHILE");
    r.clock.0.store(7 * DAY + 60_000, Ordering::SeqCst);
    assert_eq!(tidy(), 1);
    for op in ["look", "get"] {
        assert_eq!(r.ada(&format!("code_runs.{op}"), json!({"run": run})).unwrap_err().category, Category::NotFound);
    }
    assert_eq!(r.ada("code_runs.file", json!({"run": run, "name": "a.txt"})).unwrap_err().category, Category::NotFound);
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn a_limit_above_the_highest_is_invalid_and_names_it() {
    let r = rig();
    for (name, v) in [("memory_mb", 4096), ("ms", 700_000), ("cores", 3), ("disk_mb", 9000), ("processes", 0)] {
        let (reason, says) = r.refused(json!({"runtime": "python", "code": "1", "limits": {name: v}}));
        assert!(reason == "code_runs.limit" && says.contains(name), "{reason} {says}");
    }
    let a = r.run(json!({"runtime": "python", "code": "print('a', flush=True)\nwhile True: pass", "limits": {"ms": 1500}}));
    assert_eq!((&a["state"], &a["limit"], &a["log"]), (&json!("failed"), &json!("time"), &json!("a\n")), "{a}");
    assert!(a["why"].as_str().unwrap().contains("1.5 seconds"), "{a}");
    let a = r.run(json!({"runtime": "python", "code": "x = bytearray(300 << 20)", "limits": {"memory_mb": 100}}));
    assert_eq!((&a["state"], &a["limit"]), (&json!("failed"), &json!("memory")), "{a}");
    r.nothing_is_left();
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn it_reaches_only_what_it_named() {
    let r = rig();
    let code = "import urllib.request\ndef main(i, f):\n    def get(u):\n        try: return urllib.request.urlopen(u, timeout=5).status\n        except Exception as e: return getattr(e, 'code', type(e).__name__)\n    return [get(u) for u in i]";
    let ask = |reach: Value| r.run(json!({"runtime": "python", "code": code, "input": ["http://pypi.test/simple/greet/", "http://other.test/"], "reach": reach}))["answer"].clone();
    let a = ask(json!(["pypi.test"]));
    assert!(a[0] == 200 && a[1] != 200, "{a}");
    assert_ne!(ask(json!([]))[0], 200);
    r.nothing_is_left();
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn a_repeated_order_with_its_key_runs_once_and_keeps_no_code() {
    let r = rig();
    let ada = Identity::new("ada", "ada", &["member"]);
    let i = json!({"runtime": "python", "code": format!("print(1) # {MARK}")});
    let send = || r.core.call_as(&ada, "code_runs.start", i.clone(), Some("the-same-key")).unwrap().output["run"].clone();
    let run = send();
    r.end(run.as_str().unwrap());
    assert_eq!(send(), run);
    assert_eq!(r.ada("code_runs.list", json!({})).unwrap()["runs"].as_array().unwrap().len(), 1);
    r.nothing_is_left();
    let found = Command::new("grep").args(["-rlaF", MARK, "/tmp"]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&found.stdout), "");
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
fn code_can_be_loaded_without_being_called() {
    let r = rig();
    let python = "import urllib.request\nprint('there')\ndef main(input):\n    print('called')\n    return urllib.request.urlopen('http://pypi.test/simple/greet/').status";
    let node = "console.log('there')\nexport default async () => { console.log('called'); return (await fetch('http://pypi.test/simple/greet/')).status }";
    let before = requests();
    for (runtime, code) in [("python", python), ("node", node)] {
        let a = r.kept_code("load", json!({"runtime": runtime, "code": code, "reach": ["pypi.test"]}));
        assert_eq!((&a["state"], &a["log"]), (&json!("done"), &json!("there\n")), "{a}");
        assert!(a.get("answer").is_none() && a["how"] == "load", "{a}");
    }
    // the way out is closed while it is loaded, and it is told what to do
    let python = "import urllib.request\nurllib.request.urlopen('http://pypi.test/simple/greet/', timeout=3)\ndef main(input): return 1";
    let node = "await fetch('http://pypi.test/simple/greet/')\nexport default () => 1";
    for (runtime, code) in [("python", python), ("node", node)] {
        let a = r.kept_code("load", json!({"runtime": runtime, "code": code, "reach": ["pypi.test"]}));
        assert_eq!((&a["state"], &a["reason"]), (&json!("failed"), &json!("outside")), "{a}");
        assert!(a["why"].as_str().unwrap().contains("main"), "{a}");
    }
    assert_eq!(requests(), before, "something went outside");
    for how in ["load", "call"] {
        for (runtime, code, reason) in [("python", "print(1)", "no_main"), ("node", "console.log(1)", "no_main"), ("python", "def main(input: return 1", "error"), ("python", "import nothing_like_it", "error"),
            ("python", "import sys\nsys.exit(0)", "ended"), ("python", "import os\nos._exit(0)", "ended"), ("node", "process.exit(0)", "ended")] {
            let a = r.kept_code(how, json!({"runtime": runtime, "code": code}));
            assert_eq!((&a["state"], &a["reason"]), (&json!("failed"), &json!(reason)), "{how} {code}: {a}");
        }
    }
    // called, it is what a run always was; also when it takes nothing
    for (runtime, code) in [("python", "def main(): return 7"), ("node", "export default () => 7")] {
        assert_eq!(r.kept_code("call", json!({"runtime": runtime, "code": code}))["answer"], 7);
    }
    let a = r.kept_code("call", json!({"code": "import urllib.request\ndef main(i): return urllib.request.urlopen(i).status", "input": "http://pypi.test/simple/greet/", "reach": ["pypi.test"]}));
    assert_eq!(a["answer"], 200, "{a}");
    r.nothing_is_left();
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn a_run_says_what_it_belongs_to_and_who_began_it_hears_the_end() {
    let r = rig();
    let a = r.kept_code("call", json!({"code": "import greet\ndef main(i): return greet.VERSION", "packages": ["greet"], "through": "a key"}));
    let of = json!({"by": "@nuah/lambdas", "id": "l1", "name": "weather", "version": 3});
    assert_eq!((&a["of"], &a["answer"], &a["through"]), (&of, &json!("1.0"), &json!("a key")), "{a}");
    let list = r.ada("code_runs.list", json!({})).unwrap()["runs"][0].clone();
    assert_eq!((&list["of"], &list["how"]), (&of, &json!("call")));
    until("the news", || !r.keeper.0.lock().unwrap().is_empty());
    let told = r.keeper.0.lock().unwrap()[0].clone();
    for (k, v) in [("run", &a["run"]), ("state", &json!("done")), ("of", &of), ("how", &json!("call")), ("list", &a["list"]), ("times", &a["times"]), ("memory_mb", &a["memory_mb"]), ("owner", &json!("ada"))] {
        assert_eq!(&told[k], v, "{k}: {told}");
    }
    assert!(a["list"].as_str().unwrap().len() == 64 && told.get("answer").is_none() && told.get("log").is_none(), "{told}");
    // exactly that list, whatever the code asks for
    let b = r.kept_code("call", json!({"code": "import greet\ndef main(i): return greet.VERSION", "packages": ["greet==7"], "list": a["list"]}));
    assert_eq!((&b["answer"], &b["versions"], &b["list"]), (&json!("1.0"), &a["versions"], &a["list"]), "{b}");
    // a run nobody keeps code for says nothing of that; its end is told too
    let c = r.python("print(1)");
    assert!(c.get("of").is_none() && c.get("how").is_none(), "{c}");
    // nobody can say it for themselves
    let i = json!({"who": "bob", "of": {"id": "l1", "name": "weather", "version": 3}, "how": "call", "runtime": "python", "code": "def main(i): return 1"});
    for role in ["member", "admin"] {
        assert_eq!(r.by("ada", role, "code_runs.begin", i.clone()).unwrap_err().category, Category::Denied);
    }
    assert_eq!(r.by("bob", "member", "code_runs.get", json!({"run": a["run"]})).unwrap_err().category, Category::NotFound);
}
