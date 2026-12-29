// SPDX-License-Identifier: Apache-2.0
//! One room, from its start to its end. One thread reads what it prints, one watches its limits and ends it.
use crate::disk::Counter;
use crate::orders::{Ended, State};
use nuah_wall::{hit, peak_mb, stop, Inside, Limit, Limits};
use std::io::{Read, Result as Io};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::ExitStatusExt;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Default)]
struct Now {
    log: Vec<u8>,
    stamps: Stamps,
    cut: bool,
    asked_to_stop: bool,
    ended: Option<Ended>,
}
/// When lines came. Many of them share one stamp, so that the list stays short whatever a program prints.
#[derive(Default)]
struct Stamps {
    /// Where the line begins in the log, which one it is, and when it came.
    all: Vec<(usize, u64, i64)>,
    lines: u64,
    in_line: bool,
}
impl Stamps {
    /// From this many on, one for each tenth of a second.
    const MANY: usize = 4000;
    fn add(&mut self, at: usize, new: &[u8], now: i64) {
        let ends = |b: &&u8| **b == b'\n';
        // where the first line of these begins, if one does
        let first = if self.in_line { new.iter().position(|b| *b == b'\n').map(|i| i + 1) } else { Some(0) };
        if let Some(i) = first.filter(|i| *i < new.len()) {
            let least = if self.all.len() < Self::MANY { 1 } else { 100 };
            if self.all.last().is_none_or(|l| now - l.2 >= least) {
                self.all.push((at + i, self.lines + u64::from(self.in_line), now));
            }
        }
        self.lines += new.iter().filter(ends).count() as u64;
        if let Some(last) = new.last() {
            self.in_line = *last != b'\n';
        }
    }
    fn between(&self, from: usize, to: usize) -> Vec<(u64, i64)> {
        self.all.iter().filter(|s| (from..to).contains(&s.0)).map(|s| (s.1, s.2)).collect()
    }
}
#[derive(Default)]
struct Shared {
    now: Mutex<Now>,
    changed: Condvar,
}
impl Shared {
    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub struct Room(Arc<Shared>);
impl Room {
    pub fn watch(inside: Inside, limits: Limits, counter: Counter, log_bytes: usize) -> Io<Room> {
        let shared = Arc::new(Shared::default());
        let ends = ends_with(&inside)?;
        let theirs = shared.clone();
        std::thread::spawn(move || run(inside, limits, counter, log_bytes, ends, &theirs));
        Ok(Room(shared))
    }

    /// Waits for something new after `from`, or for the end.
    pub fn follow(&self, from: u64, wait: Duration) -> State {
        let until = Instant::now() + wait;
        let mut now = self.0.now();
        let from = from as usize;
        while now.ended.is_none() && now.log.len() <= from {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            let woken = self.0.changed.wait_timeout(now, left);
            now = woken.unwrap_or_else(|e| e.into_inner()).0;
        }
        let mut new = &now.log[from.min(now.log.len())..];
        // a letter of which only the first half has come waits for the other half
        if let Err(e) = std::str::from_utf8(new) {
            if e.error_len().is_none() && now.ended.is_none() {
                new = &new[..e.valid_up_to()];
            }
        }
        let next = from.min(now.log.len()) + new.len();
        State {
            state: name(&now).into(),
            log: String::from_utf8_lossy(new).into_owned(),
            next: next as u64,
            stamps: now.stamps.between(from, next),
            cut: now.cut,
            ended: now.ended.clone(),
        }
    }
    pub fn state(&self) -> &'static str {
        name(&self.0.now())
    }
    /// Back when nobody is left in the room.
    pub fn stop(&self) {
        let mut now = self.0.now();
        if now.ended.is_none() {
            now.asked_to_stop = true;
            self.0.changed.notify_all();
        }
        while now.ended.is_none() {
            now = self.0.changed.wait(now).unwrap_or_else(|e| e.into_inner());
        }
    }
}
fn name(now: &Now) -> &'static str {
    match (&now.ended, now.asked_to_stop) {
        (None, _) => "working",
        (Some(_), true) => "stopped",
        (Some(_), false) => "ended",
    }
}

/// Something to wait on that says when the first program of the room ends.
fn ends_with(inside: &Inside) -> Io<OwnedFd> {
    // SAFETY: the number is a new file that is ours, or an error
    unsafe {
        let fd = libc::syscall(libc::SYS_pidfd_open, inside.child.id(), 0);
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(OwnedFd::from_raw_fd(fd as i32))
    }
}

fn run(
    mut inside: Inside,
    limits: Limits,
    mut counter: Counter,
    log_bytes: usize,
    ends: OwnedFd,
    shared: &Arc<Shared>,
) {
    let began = Instant::now();
    let output = inside.output.try_clone();
    let theirs = shared.clone();
    let reader = std::thread::spawn(move || {
        if let Ok(o) = output {
            read(o, log_bytes, &theirs)
        }
    });

    let time = Duration::from_millis(limits.ms);
    let mut limit = loop {
        let mut p = libc::pollfd {
            fd: ends.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: one entry, and it lives through the call
        if unsafe { libc::poll(&mut p, 1, 20) } > 0 {
            break None;
        }
        if shared.now().asked_to_stop {
            break None;
        }
        if began.elapsed() >= time {
            break Some(Limit::Time);
        }
        if counter.over() {
            break Some(Limit::Disk);
        }
    };
    let ms = began.elapsed().as_millis() as u64;
    let kernel = hit(&inside);
    let memory_mb = peak_mb(&inside).unwrap_or(0);
    // before anybody hears of the end, nobody is left. A room that does not end is never said to have ended
    while let Err(e) = stop(&mut inside) {
        eprintln!("nuah-hand: a room does not end: {e}");
        std::thread::sleep(Duration::from_secs(1));
    }
    let status = inside.child.wait().ok();
    let _ = reader.join();
    let code = status.and_then(|s| s.code());
    if limit.is_none() && code != Some(0) && !shared.now().asked_to_stop {
        // it ended by itself and not well: did it run into something?
        let too_big = status.and_then(|s| s.signal()) == Some(libc::SIGXFSZ);
        limit = kernel.or((too_big || counter.full()).then_some(Limit::Disk));
    }
    drop(counter);
    let mut now = shared.now();
    now.ended = Some(Ended {
        code,
        limit: limit.map(|l| {
            match l {
                Limit::Time => "time",
                Limit::Memory => "memory",
                Limit::Disk => "disk",
                Limit::Processes => "processes",
            }
            .into()
        }),
        ms,
        memory_mb,
    });
    shared.changed.notify_all();
}

/// Keeps the first part and reads the rest away, so that a program that prints a lot is not held up by it.
fn read(mut from: std::io::PipeReader, most: usize, shared: &Shared) {
    let mut b = [0; 16 << 10];
    while let Ok(n @ 1..) = from.read(&mut b) {
        let came = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_millis() as i64);
        let mut now = shared.now();
        let (at, room) = (now.log.len(), most - now.log.len());
        let kept = &b[..n.min(room)];
        now.stamps.add(at, kept, came);
        now.log.extend_from_slice(kept);
        now.cut |= n > room;
        shared.changed.notify_all();
    }
}
