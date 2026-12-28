// SPDX-License-Identifier: Apache-2.0
//! How much disk a room holds. *hand* may not look into a folder of somebody else, so a small program with the room's own user number
//! counts. It is not trusted with more: it says a number, and when it says nothing, or that it cannot see, the room ends.
use std::collections::HashSet;
use std::io::{ErrorKind, Read, Result as Io, Write};
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const WORD: &str = "__count";
const ONCE: &str = "once";
const EVERY: Duration = Duration::from_millis(250);
/// More files than this are not counted but refused: counting them would cost more than the run.
const MOST_FILES: usize = 200_000;
/// So long it may say nothing.
const SILENCE: Duration = Duration::from_secs(5);

pub struct Counter {
    child: Child,
    said: std::process::ChildStdout,
    last: Instant,
    blind: u32,
    most_mb: u64,
    /// The same count, once.
    again: Command,
}
fn command(program: &Path, home: &Path, uid: u32) -> Command {
    let mut c = Command::new(program);
    c.args([WORD.as_ref(), home.as_os_str()])
        .env_clear()
        .uid(uid)
        .gid(uid)
        .current_dir("/")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped());
    c
}
impl Counter {
    pub fn start(program: &Path, home: &Path, uid: u32, most_mb: u64) -> Io<Counter> {
        let mut child = command(program, home, uid).spawn()?;
        let mut again = command(program, home, uid);
        again.arg(ONCE);
        let said = child.stdout.take().expect("piped above");
        use std::os::fd::AsRawFd;
        // SAFETY: a flag on a file that is ours
        unsafe { libc::fcntl(said.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) };
        Ok(Counter {
            child,
            said,
            last: Instant::now(),
            blind: 0,
            most_mb,
            again,
        })
    }
    /// Whether the room was full when it ended. Only when nobody is left in it: a fast program is over before the next count, and one
    /// file is stopped by the kernel at exactly the limit.
    pub fn full(&mut self) -> bool {
        let out = self.again.output().map(|o| o.stdout).unwrap_or_default();
        let kb = String::from_utf8_lossy(&out).trim().parse::<u64>();
        kb.is_ok_and(|kb| kb >= self.most_mb << 10)
    }
    /// Whether the room is over its limit, or cannot be counted.
    pub fn over(&mut self) -> bool {
        let mut b = [0; 4096];
        match self.said.read(&mut b) {
            Ok(0) => return true, // somebody ended it
            Ok(n) => {
                self.last = Instant::now();
                for line in String::from_utf8_lossy(&b[..n]).lines() {
                    match line.parse::<u64>() {
                        Ok(kb) if kb > self.most_mb << 10 => return true,
                        Ok(_) => self.blind = 0,
                        Err(_) => self.blind += 1,
                    }
                }
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => {}
            Err(_) => return true,
        }
        // once may be a folder that was just being made
        self.blind > 1 || self.last.elapsed() > SILENCE
    }
}
impl Drop for Counter {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Call this early in `main` of the program given to [`Counter::start`].
pub fn count_if_asked() {
    let mut words = std::env::args_os().skip(1);
    if words.next().is_none_or(|w| w != WORD) {
        return;
    }
    let home = PathBuf::from(words.next().unwrap_or_default());
    let once = words.next().is_some_and(|w| w == ONCE);
    loop {
        let line = kilobytes(&home).map_or("?".into(), |kb| kb.to_string());
        // nobody listens any more: *hand* is gone
        if writeln!(std::io::stdout(), "{line}").is_err() || once {
            std::process::exit(0);
        }
        std::thread::sleep(EVERY);
    }
}

/// `None` when something cannot be seen.
fn kilobytes(home: &Path) -> Option<u64> {
    let mut seen = HashSet::new();
    let mut blocks = 0;
    let mut files = 0;
    let gone = |e: &std::io::Error| e.kind() == ErrorKind::NotFound;
    let mut folders = vec![home.to_path_buf()];
    let disk = home.symlink_metadata().ok()?.dev();
    while let Some(folder) = folders.pop() {
        let list = match std::fs::read_dir(&folder) {
            Ok(l) => l,
            Err(e) if gone(&e) => continue,
            Err(_) => return None,
        };
        for entry in list {
            let entry = entry.ok()?;
            files += 1;
            if files > MOST_FILES {
                return None;
            }
            match entry.metadata() {
                Ok(m) => {
                    if m.nlink() < 2 || m.is_dir() || seen.insert(m.ino()) {
                        blocks += m.blocks();
                    }
                    if m.is_dir() {
                        folders.push(entry.path());
                    }
                }
                Err(e) if gone(&e) => {}
                Err(_) => return None,
            }
        }
    }
    // a file that was deleted while it is open has no name any more and still takes its place
    let me = std::process::id().to_string();
    let uid = std::fs::metadata("/proc/self").ok()?.uid();
    for p in std::fs::read_dir("/proc").ok()?.flatten() {
        let name = p.file_name();
        let number = name.as_encoded_bytes().first()?.is_ascii_digit();
        if !number || name == *me || p.metadata().map_or(true, |m| m.uid() != uid) {
            continue;
        }
        let list = match std::fs::read_dir(p.path().join("fd")) {
            Ok(l) => l,
            Err(e) if e.kind() == ErrorKind::PermissionDenied => return None,
            Err(_) => continue,
        };
        for file in list.flatten() {
            let Ok(m) = std::fs::metadata(file.path()) else {
                continue;
            };
            if m.is_file() && m.nlink() == 0 && m.dev() == disk && seen.insert(m.ino()) {
                blocks += m.blocks();
            }
        }
    }
    Some(blocks / 2)
}
