// SPDX-License-Identifier: Apache-2.0
//! *hand* itself is ended in the middle. A container of its own, because a new *hand* ends every room it finds.
mod common;
use common::*;
use nuah_wall_light::orders::*;
use std::path::Path;
use std::process::{Child, Command};

fn hand() -> Child {
    let mut c = Command::new(PROGRAM);
    c.env("NUAH_HAND_SOCKET", "/tmp/crash.sock")
        .env("NUAH_HAND_ROOMS", "/tmp/crash")
        .env("NUAH_HAND_STORE", "/tmp/crash-store")
        .env("NUAH_HAND_RESERVE_MB", "0");
    c.spawn().unwrap()
}

#[test]
#[ignore = "needs the container of tests/run.sh"]
fn after_a_crash_rooms_are_listed_and_do_not_run() {
    let socket = Path::new("/tmp/crash.sock");
    let mut first = hand();
    let mut t = Talk::to(socket);
    let code = "import time\nprint('begun',flush=True)\ntime.sleep(60)";
    t.start(python("left", code), &[]).unwrap();
    first.kill().unwrap();
    first.wait().unwrap();

    let mut second = hand();
    // the old socket is still there until the new one takes its place
    let line = loop {
        if let Ok(s) = std::os::unix::net::UnixStream::connect(socket) {
            drop(s);
            break Talk::to(socket).rooms();
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    assert_eq!(line.len(), 1);
    assert_eq!(
        (line[0].room.as_str(), line[0].state.as_str()),
        ("left", "lost")
    );
    let mut t = Talk::to(socket);
    let follow = Order::Follow {
        room: "left".into(),
        from: 0,
        wait_ms: 0,
    };
    assert_eq!(t.ask::<State>(&follow, &[]).unwrap_err().code, "room.lost");
    use std::os::unix::fs::MetadataExt;
    std::thread::sleep(std::time::Duration::from_millis(300)); // the counter notices by itself
    let left = std::fs::read_dir("/proc").unwrap().flatten();
    let left = left.filter(|p| {
        p.metadata()
            .is_ok_and(|m| (70_000..80_000).contains(&m.uid()))
    });
    assert_eq!(left.count(), 0);
    t.remove("left").unwrap();
    t.remove("left").unwrap();
    assert!(t.rooms().is_empty() && folders(Path::new("/tmp/crash")) == 0);
    second.kill().unwrap();
    second.wait().unwrap();
}
