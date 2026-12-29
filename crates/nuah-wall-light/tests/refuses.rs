// SPDX-License-Identifier: Apache-2.0
//! A *hand* that must not work. A container of its own and one test at a time, because a new *hand* ends every room it finds.
mod common;
use common::*;
use nuah_wall_light::{orders::*, Config, Hand};
use std::path::Path;
use std::sync::{Arc, Mutex};

static ALONE: Mutex<()> = Mutex::new(());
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
    let _alone = ALONE.lock().unwrap();
    let socket = Path::new("/tmp/hole.sock");
    let hand = Arc::new(Hand::new(config("/tmp/hole"), Box::new(Hole)).unwrap());
    let l = std::os::unix::net::UnixListener::bind(socket).unwrap();
    std::thread::spawn(move || hand.serve(l));
    let mut t = Talk::to(socket);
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
fn the_store_must_be_on_the_disk_of_the_rooms() {
    let _alone = ALONE.lock().unwrap();
    let mut c = config("/tmp/elsewhere");
    c.store = "/dev/shm/store".into();
    let e = Hand::new(c, Box::new(nuah_wall::Light)).err().unwrap();
    assert!(e.contains("same disk"), "{e}");
}
