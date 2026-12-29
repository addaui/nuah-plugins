// SPDX-License-Identifier: Apache-2.0
//! Real rooms, asked for over a real socket. Runs in a container: `tests/run.sh`.
mod common;
use common::*;
use nuah_wall_light::{orders::*, Config, Hand};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

fn config(rooms: &str) -> Config {
    Config {
        rooms: rooms.into(),
        store: format!("{rooms}-store").into(),
        program: PROGRAM.into(),
        shows: shows(),
        files_mb: 1,
        results_mb: 1,
        log_mb: 1,
        reserve_mb: 0,
    }
}
fn listen(name: &str, c: Config, wall: Box<dyn nuah_wall::Wall>) -> PathBuf {
    let socket = PathBuf::from(format!("/tmp/{name}.sock"));
    let hand = Arc::new(Hand::new(c, wall).unwrap());
    let l = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    std::thread::spawn(move || hand.serve(l));
    socket
}
const ROOMS: &str = "/tmp/rooms";
/// One for all tests here: two would give out the same user numbers.
fn talk() -> Talk {
    static ONE: OnceLock<PathBuf> = OnceLock::new();
    let socket = ONE.get_or_init(|| listen("hand", config(ROOMS), Box::new(nuah_wall::Light)));
    Talk::to(socket)
}
fn folder(room: &str) -> Option<PathBuf> {
    let list = std::fs::read_dir(ROOMS)
        .unwrap()
        .flatten()
        .map(|f| f.path());
    let mut list = list.filter(|p| p.to_string_lossy().ends_with(&format!("-{room}")));
    list.next()
}
fn limit(s: &State) -> Option<&str> {
    s.ended.as_ref().unwrap().limit.as_deref()
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn runs_and_answers() {
    let mut t = talk();
    let mut s = python(
        "answers",
        "import json,sys; print('working on', open('in.txt').read(), flush=True); print('é', file=sys.stderr)
import os; os.mkdir('out'); open('out/chart.png','wb').write(b'\\x89PNG'); json.dump({'months':12}, open('answer.json','w'))",
    );
    s.files = vec![File {
        name: "in.txt".into(),
        size: 5,
    }];
    s.results = ["answer.json", "out/chart.png", "nothing"]
        .map(String::from)
        .to_vec();
    assert_eq!(t.start(s, &[b"sales"]).unwrap().state, "working");
    let end = t.end("answers");
    assert_eq!(end.log, "working on sales\né\n");
    let e = end.ended.unwrap();
    assert_eq!((e.code, e.limit), (Some(0), None));
    assert!(e.memory_mb > 0);
    let (files, refused) = t.collect("answers").unwrap();
    assert_eq!(
        files[0],
        ("answer.json".into(), b"{\"months\": 12}".to_vec())
    );
    assert_eq!(files[1], ("out/chart.png".into(), b"\x89PNG".to_vec()));
    assert_eq!(refused[0].code, "room.missing");
    t.remove("answers").unwrap();
    assert!(folder("answers").is_none());
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn starts_nothing_when_the_proof_fails() {
    struct Hole;
    impl nuah_wall::Wall for Hole {
        fn start(&self, s: &nuah_wall::Spec) -> Result<nuah_wall::Inside, String> {
            // a way out that nobody allowed
            let mut s = s.clone();
            s.shows.push("/tmp".into());
            nuah_wall::Light.start(&s)
        }
    }
    talk(); // its proof uses the same two rooms, so it goes first
    let socket = listen("hole", config("/tmp/hole"), Box::new(Hole));
    let mut t = Talk::to(&socket);
    let p: Proven = t.ask(&Order::Prove, &[]).unwrap();
    assert!(!p.holds && p.strength == "shared kernel");
    let e = t
        .start(python("a", "open('/tmp/ran','w')"), &[])
        .unwrap_err();
    assert_eq!(e.code, "wall.not_proven");
    assert!(e.says.contains("a neighbour's folder"), "{}", e.says);
    assert!(t.rooms().is_empty() && folders(Path::new("/tmp/hole")) == 0);
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn a_result_that_is_not_a_plain_file_is_refused_and_not_read() {
    std::fs::create_dir_all("/tmp/secret").unwrap();
    std::fs::write("/tmp/secret/key", "SECRET").unwrap();
    let mut t = talk();
    let mut s = python(
        "links",
        "import os
os.symlink('/tmp/secret/key','soft'); os.symlink('/tmp/secret','folder'); os.symlink('good','inner')
open('good','w').write('fine'); open('two','w').write('x'); os.link('two','hard')
os.mkfifo('pipe'); os.mkdir('dir'); open('big','wb').write(b'x'*(1<<20)+b'x')",
    );
    let bad = [
        "soft",
        "folder/key",
        "inner",
        "hard",
        "pipe",
        "dir",
        "good/x",
    ];
    s.results = bad
        .iter()
        .chain(&["big", "good"])
        .map(|n| n.to_string())
        .collect();
    t.start(s, &[]).unwrap();
    let end = t.end("links");
    assert_eq!(end.ended.unwrap().code, Some(0), "{}", end.log);
    let (files, refused) = t.collect("links").unwrap();
    assert_eq!(files, [("good".to_string(), b"fine".to_vec())]);
    for n in bad {
        let is = refused.iter().find(|r| r.name == n).unwrap();
        assert_eq!(is.code, "room.not_a_file", "{n}");
    }
    assert_eq!(
        refused.iter().find(|r| r.name == "big").unwrap().code,
        "room.too_big"
    );
    t.remove("links").unwrap();
    assert_eq!(
        std::fs::read_to_string("/tmp/secret/key").unwrap(),
        "SECRET"
    );
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn children_are_gone_before_the_answer() {
    let mut t = talk();
    let code = "import os,time
if os.fork()==0:
    os.setsid()
    while True: open('alive','w').write(str(time.time())); time.sleep(.01)
time.sleep(.2); print('done')";
    t.start(python("children", code), &[]).unwrap();
    assert_eq!(t.end("children").log, "done\n");
    let uid = folder("children").unwrap();
    let uid: u32 = uid.file_name().unwrap().to_str().unwrap()[..5]
        .parse()
        .unwrap();
    use std::os::unix::fs::MetadataExt;
    // a dead program can stay in the list for a moment, as `Z` or `X`, until someone has read how it ended: it runs nothing any more
    let left = std::fs::read_dir("/proc").unwrap().flatten();
    let left = left.filter(|p| p.metadata().is_ok_and(|m| m.uid() == uid));
    let state = |p: std::fs::DirEntry| {
        let stat = std::fs::read_to_string(p.path().join("stat")).ok()?;
        stat.rsplit(") ").next()?.chars().next()
    };
    let left: Vec<char> = left.filter_map(state).collect();
    assert!(left.iter().all(|s| "ZX".contains(*s)), "{left:?}");
    t.remove("children").unwrap();
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn disk_is_counted() {
    for (room, code) in [
        // many files, each of an allowed size
        ("disk-many", "import time
for n in range(400): open(str(n),'wb').write(b'x'*(1<<20)); time.sleep(.005)
time.sleep(9)"),
        // one file above the limit
        ("disk-one", "f=open('a','wb')
while True: f.write(b'x'*(1<<20))"),
        // files without a name
        ("disk-deleted", "import os,time
k=[]
for n in range(400):
    f=open('a','wb'); os.unlink('a'); f.write(b'x'*(1<<20)); f.flush(); k.append(f); time.sleep(.005)
time.sleep(9)"),
        // a folder nobody may look into; and one that ends its counter first, where the kernel lets it
        ("disk-hidden", "import os,time; os.mkdir('a',0o700); os.chmod('a',0); time.sleep(9)"),
        ("disk-blind",
            "import os,time; time.sleep(.3); os.kill(-1,9)
for n in range(400): open(str(n),'wb').write(b'x'*(1<<20)); time.sleep(.005)
time.sleep(9)",
        ),
    ] {
        let mut t = talk();
        let began = Instant::now();
        t.start(python(room, code), &[]).unwrap();
        let end = t.end(room);
        assert_eq!(limit(&end), Some("disk"), "{room}: {end:?}");
        assert!(began.elapsed() < Duration::from_secs(8), "{room}");
        t.remove(room).unwrap();
    }
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn a_room_that_could_take_the_reserve_does_not_start() {
    let mut s = python("greedy", "1");
    s.limits.disk_mb = 1 << 30;
    assert_eq!(talk().start(s, &[]).unwrap_err().code, "room.no_disk");
    assert!(folder("greedy").is_none());
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn endless_output_is_cut_and_said() {
    let mut t = talk();
    let code = "import sys\nfor n in range(3000): sys.stdout.write('x'*1023+'\\n')\nopen('end','w').write('ok')";
    let mut s = python("loud", code);
    s.results = vec!["end".into()];
    t.start(s, &[]).unwrap();
    let end = t.end("loud");
    assert!(end.cut && end.log.len() == 1 << 20);
    // it went on to its end
    assert_eq!(t.collect("loud").unwrap().0[0].1, b"ok");
    t.remove("loud").unwrap();
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn time_memory_and_processes_end_it_and_say_so() {
    let mut t = talk();
    let mut s = python("time", "print('begun',flush=True)\nwhile True: pass");
    s.limits.ms = 400;
    t.start(s, &[]).unwrap();
    let end = t.end("time");
    assert_eq!((limit(&end), end.log.as_str()), (Some("time"), "begun\n"));
    assert!(end.ended.unwrap().ms < 1000);

    t.start(python("memory", "x=bytearray(400<<20)"), &[])
        .unwrap();
    assert_eq!(limit(&t.end("memory")), Some("memory"));

    let bomb = "import os,time\nwhile True:\n  if os.fork()==0: time.sleep(9)";
    t.start(python("bomb", bomb), &[]).unwrap();
    assert_eq!(limit(&t.end("bomb")), Some("processes"));

    // an ordinary mistake is not blamed on a limit
    t.start(python("mistake", "1/0"), &[]).unwrap();
    let end = t.end("mistake");
    assert_eq!(limit(&end), None);
    assert!(end.log.contains("ZeroDivisionError") && end.ended.unwrap().code == Some(1));
    for r in ["time", "memory", "bomb", "mistake"] {
        t.remove(r).unwrap();
    }
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn a_room_is_used_once() {
    let mut t = talk();
    t.start(python("once", "1"), &[]).unwrap();
    t.end("once");
    let e = t.start(python("once", "2"), &[]).unwrap_err();
    assert_eq!(e.code, "room.exists");
    // its user number is taken as long as its folder is there
    let first = folder("once").unwrap();
    t.start(python("twice", "1"), &[]).unwrap();
    let second = folder("twice").unwrap();
    let uid = |p: &Path| p.file_name().unwrap().to_str().unwrap()[..5].to_string();
    assert_ne!(uid(&first), uid(&second));
    t.remove("once").unwrap();
    t.remove("twice").unwrap();
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn stop_ends_it_and_says_what_it_found() {
    let mut t = talk();
    t.start(
        python("stopped", "print('begun',flush=True)\nwhile True: pass"),
        &[],
    )
    .unwrap();
    let working = Order::Collect {
        room: "stopped".into(),
    };
    assert_eq!(
        t.ask::<Collected>(&working, &[]).unwrap_err().code,
        "room.working"
    );
    let stop = |r: &str| Order::Stop { room: r.into() };
    let s: State = t.ask(&stop("stopped"), &[]).unwrap();
    assert_eq!((s.state.as_str(), limit(&s)), ("stopped", None));
    t.start(python("over", "1"), &[]).unwrap();
    t.end("over");
    let s: State = t.ask(&stop("over"), &[]).unwrap();
    assert_eq!(s.state, "ended"); // it had ended already
    assert_eq!(
        t.ask::<State>(&stop("none"), &[]).unwrap_err().code,
        "room.missing"
    );
    t.remove("stopped").unwrap();
    t.remove("over").unwrap();
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn wrong_orders_do_nothing() {
    let before = talk().rooms().len();
    for bad in ["../up", "A", "", "a b"] {
        assert_eq!(
            talk().start(python(bad, "1"), &[]).unwrap_err().code,
            "hand.invalid"
        );
    }
    for bad in ["../a", "/a", "a/b", "tmp", "."] {
        let mut s = python("wrong", "1");
        s.files = vec![File {
            name: bad.into(),
            size: 1,
        }];
        assert_eq!(
            talk().start(s, &[b"x"]).unwrap_err().code,
            "hand.invalid",
            "{bad}"
        );
    }
    let mut s = python("wrong", "1");
    s.files = vec![
        File {
            name: "a".into(),
            size: u64::MAX,
        },
        File {
            name: "b".into(),
            size: 9,
        },
    ];
    assert_eq!(talk().start(s, &[]).unwrap_err().code, "hand.invalid");
    let mut s = python("wrong", "1");
    s.limits.memory_mb = 0;
    assert_eq!(talk().start(s, &[]).unwrap_err().code, "hand.invalid");
    let mut s = python("wrong", "1");
    s.command = vec!["/no/such/program".into()];
    assert_eq!(talk().start(s, &[]).unwrap_err().code, "wall.failed");
    assert!(talk()
        .raw("{\"order\":\"open_door\"}")
        .contains("hand.invalid"));
    assert!(folder("wrong").is_none());
    assert!(talk().rooms().iter().all(|r| r.room != "wrong") && before < 100);
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn a_room_knows_its_way_out_and_nothing_else() {
    let mut s = python("env", "import os; print(sorted(os.environ)); print(os.environ['https_proxy'], os.environ['TMPDIR'])");
    s.way_out = Some(WayOut {
        host: "10.0.0.2".parse().unwrap(),
        port: 40001,
    });
    let mut t = talk();
    t.start(s, &[]).unwrap();
    let log = t.end("env").log;
    assert!(log.contains("['HOME', 'HTTPS_PROXY', 'HTTP_PROXY', 'LANG', 'NODE_USE_ENV_PROXY', 'PATH', 'TMPDIR', 'http_proxy', 'https_proxy']"), "{log}");
    assert!(log.contains("http://10.0.0.2:40001 "), "{log}");
    t.remove("env").unwrap();
}
