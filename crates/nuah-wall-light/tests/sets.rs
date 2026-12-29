// SPDX-License-Identifier: Apache-2.0
//! Package sets: made by one room, sealed by *hand*, only read by others. Runs in a container: `tests/run.sh`.
mod common;
use common::*;
use nuah_wall_light::{orders::*, Config, Hand};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

const STORE: &str = "/tmp/hand/store";
fn config(at: &str) -> Config {
    Config {
        rooms: format!("{at}/rooms").into(),
        store: format!("{at}/store").into(),
        program: PROGRAM.into(),
        shows: shows(),
        files_mb: 1,
        results_mb: 1,
        log_mb: 1,
        reserve_mb: 0,
    }
}
fn talk() -> Talk {
    static ONE: OnceLock<PathBuf> = OnceLock::new();
    let socket = ONE.get_or_init(|| {
        // what an earlier life was taking away when it ended
        std::fs::create_dir_all("/tmp/hand/store/.going-old/packages").unwrap();
        let socket = PathBuf::from("/tmp/hand.sock");
        let hand = Arc::new(Hand::new(config("/tmp/hand"), Box::new(nuah_wall::Light)).unwrap());
        let l = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        std::thread::spawn(move || hand.serve(l));
        socket
    });
    Talk::to(socket)
}
fn seal(t: &mut Talk, room: &str, folder: &str, set: &str) -> Said<Sealed> {
    t.ask(
        &Order::Seal {
            room: room.into(),
            folder: folder.into(),
            set: set.into(),
        },
        &[],
    )
}
fn sets(t: &mut Talk) -> Vec<String> {
    t.ask::<Sets>(&Order::Sets, &[]).unwrap().sets
}
fn forget(t: &mut Talk, set: &str) -> Said<()> {
    t.ask(&Order::Forget { set: set.into() }, &[])
}
/// A room that makes `packages/greet.py`, and whatever `more` does beside it.
fn made(t: &mut Talk, room: &str, more: &str) {
    let code = format!("import os\nos.mkdir('packages'); open('packages/greet.py','w').write('WORD=\"hello\"')\n{more}");
    t.start(python(room, &code), &[]).unwrap();
    let end = t.end(room);
    assert_eq!(end.ended.unwrap().code, Some(0), "{}", end.log);
}
fn with(set: &str, room: &str, code: &str) -> Start {
    Start {
        packages: Some(set.into()),
        ..python(room, code)
    }
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn what_one_room_made_others_can_use() {
    let mut t = talk();
    made(&mut t, "maker", "os.mkdir('packages/sub'); os.chmod('packages/sub', 0o777); open('packages/sub/run','w').write('x'); os.chmod('packages/sub/run', 0o755); os.chmod('packages/greet.py', 0)");
    assert_eq!(seal(&mut t, "maker", "packages", "one").unwrap().size_mb, 1);
    t.remove("maker").unwrap();
    assert!(sets(&mut t).contains(&"one".to_string()));
    for (file, mode) in [
        ("one", 0o755),
        ("one/packages", 0o755),
        ("one/packages/sub", 0o755),
        ("one/packages/sub/run", 0o755),
        ("one/packages/greet.py", 0o644),
    ] {
        let m = Path::new(STORE).join(file).metadata().unwrap();
        assert_eq!(
            (m.uid(), m.gid(), m.permissions().mode() & 0o7777),
            (0, 0, mode),
            "{file}"
        );
    }
    t.start(
        with(
            "one",
            "user",
            "import sys; sys.path.insert(0,'packages'); import greet; print(greet.WORD)",
        ),
        &[],
    )
    .unwrap();
    assert_eq!(t.end("user").log, "hello\n");
    // only the set it was given
    t.start(python("other", &format!("import os\ntry: os.listdir('{STORE}/one'); print('open')\nexcept PermissionError: print('closed')")), &[]).unwrap();
    assert_eq!(t.end("other").log, "closed\n");
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn a_set_cannot_be_written_from_a_run() {
    let mut t = talk();
    made(&mut t, "w-maker", "");
    seal(&mut t, "w-maker", "packages", "still").unwrap();
    let code = "import os
for name, do in {'change': lambda: open('packages/greet.py','a'), 'add': lambda: open('packages/new','w'), 'remove': lambda: os.remove('packages/greet.py'),
  'mode': lambda: os.chmod('packages/greet.py',0o777), 'link': lambda: os.link('packages/greet.py','mine'), 'time': lambda: os.utime('packages/greet.py')}.items():
    try: do(); print(name,'WORKED')
    except OSError: pass
print('end')";
    t.start(with("still", "writer", code), &[]).unwrap();
    assert_eq!(t.end("writer").log, "end\n");
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn a_half_fetched_set_is_never_used() {
    let mut t = talk();
    // still fetching
    let slow = "import os,time; os.mkdir('packages'); open('packages/a','w').write('x'); print('there', flush=True); time.sleep(15)";
    t.start(python("half", slow), &[]).unwrap();
    while !t
        .ask::<State>(
            &Order::Follow {
                room: "half".into(),
                from: 0,
                wait_ms: 1000,
            },
            &[],
        )
        .unwrap()
        .log
        .contains("there")
    {}
    assert_eq!(
        seal(&mut t, "half", "packages", "half").unwrap_err().code,
        "room.working"
    );
    // stopped in the middle, or failed
    t.ask::<State>(
        &Order::Stop {
            room: "half".into(),
        },
        &[],
    )
    .unwrap();
    assert_eq!(
        seal(&mut t, "half", "packages", "half").unwrap_err().code,
        "room.failed"
    );
    t.start(
        python("bad", "import os,sys; os.mkdir('packages'); sys.exit(3)"),
        &[],
    )
    .unwrap();
    t.end("bad");
    assert_eq!(
        seal(&mut t, "bad", "packages", "half").unwrap_err().code,
        "room.failed"
    );
    assert!(!sets(&mut t).contains(&"half".to_string()));
    assert_eq!(
        t.start(with("half", "none", "1"), &[]).unwrap_err().code,
        "set.missing"
    );
    assert!(t.rooms().iter().all(|r| r.room != "none"));
    // nor does one that another life was taking away come back
    assert!(!Path::new(STORE).join(".going-old").exists());
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn only_plain_files_become_a_set() {
    let mut t = talk();
    for (room, more) in [
        ("owner", "os.chmod('packages/greet.py', 0o4755)"),
        ("hard", "os.link('packages/greet.py','packages/two')"),
        ("pipe", "os.mkfifo('packages/p')"),
        (
            "sock",
            "import socket; socket.socketpair(); os.mkfifo('packages/greet')",
        ),
    ] {
        made(&mut t, room, more);
        assert_eq!(
            seal(&mut t, room, "packages", room).unwrap_err().code,
            "set.not_clean",
            "{room}"
        );
        assert!(!sets(&mut t).contains(&room.to_string()));
    }
    // a link is kept as a link: nothing behind it is read, changed or given away
    std::fs::write("/tmp/secret", "s").unwrap();
    std::fs::set_permissions("/tmp/secret", std::fs::Permissions::from_mode(0o600)).unwrap();
    made(
        &mut t,
        "link",
        "os.symlink('/tmp/secret','packages/s'); os.symlink('/tmp','packages/d')",
    );
    seal(&mut t, "link", "packages", "link").unwrap();
    assert_eq!(
        Path::new("/tmp/secret")
            .metadata()
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    t.start(with("link", "l-user", "for p in ['s','d/secret']:\n  try: print(open('packages/'+p).read())\n  except PermissionError: print('closed')"), &[]).unwrap();
    assert_eq!(t.end("l-user").log, "closed\nclosed\n");
    // the folder itself may be a link, or no folder
    t.start(
        python(
            "itself",
            "import os; os.symlink('/etc','packages'); open('file','w')",
        ),
        &[],
    )
    .unwrap();
    t.end("itself");
    for (folder, code) in [
        ("packages", "set.not_clean"),
        ("file", "set.not_clean"),
        ("nothing", "set.nothing"),
        ("../itself", "hand.invalid"),
        ("a/b", "hand.invalid"),
        ("tmp", "hand.invalid"),
    ] {
        assert_eq!(
            seal(&mut t, "itself", folder, "itself").unwrap_err().code,
            code,
            "{folder}"
        );
    }
    for name in ["", "../x", ".going-x", "A", "a/b", "-"] {
        let e = seal(&mut t, "itself", "packages", name).unwrap_err().code;
        assert!(e == "hand.invalid" || name == "-", "{name}: {e}");
    }
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn two_that_make_the_same_set_agree_and_a_set_in_use_stays() {
    let mut t = talk();
    made(&mut t, "first", "");
    made(&mut t, "second", "open('packages/late','w').write('x')");
    seal(&mut t, "first", "packages", "same").unwrap();
    seal(&mut t, "second", "packages", "same").unwrap();
    assert!(
        !Path::new(STORE).join("same/packages/late").exists(),
        "the first one stays"
    );
    t.start(with("same", "reader", "import time; time.sleep(20)"), &[])
        .unwrap();
    assert_eq!(forget(&mut t, "same").unwrap_err().code, "set.in_use");
    t.remove("reader").unwrap();
    forget(&mut t, "same").unwrap();
    forget(&mut t, "same").unwrap(); // twice is harmless
    assert!(!sets(&mut t).contains(&"same".to_string()));
    // the name of a file handed in may not be the one of the packages
    made(&mut t, "third", "");
    seal(&mut t, "third", "packages", "third").unwrap();
    let mut s = with("third", "clash", "1");
    s.files = vec![File {
        name: "packages".into(),
        size: 1,
    }];
    assert_eq!(t.start(s, &[b"x"]).unwrap_err().code, "hand.invalid");
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn the_store_must_be_on_the_disk_of_the_rooms() {
    let mut c = config("/tmp/elsewhere");
    c.store = "/dev/shm/store".into();
    let e = Hand::new(c, Box::new(nuah_wall::Light)).err().unwrap();
    assert!(e.contains("same disk"), "{e}");
}
