// SPDX-License-Identifier: Apache-2.0
//! The orders and the list of rooms. A room's folder is its record: it is made before the room starts and goes last, so after a crash
//! the folders say what there was. Its name begins with the user number, which is free again only when the folder is gone.
use crate::collect::{is_plain, result};
use crate::disk::Counter;
use crate::orders::*;
use crate::room::Room;
use crate::store::{is_set, Store};
use nuah_wall::{clear, gaps, prove, strength, sweep, Spec, Wall};
use serde::Serialize;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Result as Io, Write};
use std::os::unix::fs::{chown, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

const UIDS: std::ops::Range<u32> = 70_000..80_000;
const LONGEST_LINE: u64 = 1 << 20;
const LONGEST_WAIT: Duration = Duration::from_secs(50);

#[derive(Debug, Clone)]
pub struct Config {
    /// Where rooms are made. Everybody may pass through it, only root writes to it.
    pub rooms: PathBuf,
    /// Where package sets are kept, on the same disk.
    pub store: PathBuf,
    /// `nuah-hand` itself: started again to try to break out, and to count disk.
    pub program: PathBuf,
    pub shows: Vec<PathBuf>,
    /// Files handed in, all together.
    pub files_mb: u64,
    /// Files handed back, all together.
    pub results_mb: u64,
    pub log_mb: u64,
    /// Disk that no room can take: a room starts only if all of them could fill up and this would still be free.
    pub reserve_mb: u64,
}

enum Life {
    Building,
    Here(Arc<Room>),
    /// An earlier life of this program started it.
    Lost,
}
struct Kept {
    life: Life,
    uid: u32,
    disk_mb: u64,
    results: Vec<String>,
    packages: Option<String>,
}

pub struct Hand {
    config: Config,
    wall: Box<dyn Wall>,
    proven: Proven,
    rooms: Mutex<HashMap<String, Kept>>,
    store: Store,
}

impl Hand {
    /// Ends what an earlier life left running, and lets the wall prove itself.
    pub fn new(config: Config, wall: Box<dyn Wall>) -> Result<Hand, String> {
        sweep()?;
        let say = |e: std::io::Error| format!("{}: {e}", config.rooms.display());
        std::fs::create_dir_all(&config.rooms).map_err(say)?;
        std::fs::set_permissions(&config.rooms, std::fs::Permissions::from_mode(0o711))
            .map_err(say)?;
        let mut rooms = HashMap::new();
        for f in std::fs::read_dir(&config.rooms).map_err(say)? {
            let name = f.map_err(say)?.file_name();
            let Some((uid, room)) = name.to_str().and_then(|n| n.split_once('-')) else {
                continue;
            };
            if let Ok(uid) = uid.parse() {
                let lost = Kept {
                    life: Life::Lost,
                    uid,
                    disk_mb: 0,
                    results: vec![],
                    packages: None,
                };
                rooms.insert(room.to_string(), lost);
            }
        }
        let at = config.store.display();
        let store = Store::open(&config.store, &config.rooms).map_err(|e| format!("{at}: {e}"))?;
        let p = prove(&*wall, &config.program, &config.rooms);
        let proven = Proven {
            holds: p.holds,
            tried: p.tried,
            kernel: p.kernel,
            strength: strength().into(),
            gaps: gaps().iter().map(|g| g.to_string()).collect(),
        };
        Ok(Hand {
            config,
            wall,
            proven,
            rooms: Mutex::new(rooms),
            store,
        })
    }
    pub fn proven(&self) -> &Proven {
        &self.proven
    }

    /// Answers for ever, each caller in a thread of its own.
    pub fn serve(self: Arc<Self>, socket: UnixListener) {
        for caller in socket.incoming().flatten() {
            let me = self.clone();
            std::thread::spawn(move || me.talk(caller));
        }
    }

    fn talk(&self, caller: UnixStream) -> Io<()> {
        let mut to = caller.try_clone()?;
        let mut from = BufReader::new(caller);
        loop {
            let mut line = vec![];
            let n = from
                .by_ref()
                .take(LONGEST_LINE)
                .read_until(b'\n', &mut line)?;
            if n == 0 {
                return Ok(());
            }
            if line.last() != Some(&b'\n') {
                say::<()>(
                    &mut to,
                    Err(problem("hand.invalid", "The order is too long.")),
                )?;
                return Ok(());
            }
            let order = match serde_json::from_slice::<Order>(&line) {
                Ok(o) => o,
                Err(e) => {
                    // how many bytes would follow is not known now, so the talk ends here
                    let e = problem("hand.invalid", format!("The order is not understood: {e}"));
                    say::<()>(&mut to, Err(e))?;
                    return Ok(());
                }
            };
            match order {
                Order::Prove => say(&mut to, Ok(&self.proven))?,
                Order::Rooms => say(&mut to, Ok(self.list()))?,
                Order::Start(s) => {
                    let sizes = s.files.iter().try_fold(0u64, |a, f| a.checked_add(f.size));
                    if sizes.is_none_or(|s| s > self.config.files_mb << 20) {
                        let most = self.config.files_mb;
                        let e = format!("The files are larger than {most} MB together.");
                        say::<()>(&mut to, Err(problem("hand.invalid", e)))?;
                        return Ok(());
                    }
                    let mut files = vec![];
                    for f in &s.files {
                        let mut b = vec![0; f.size as usize];
                        from.read_exact(&mut b)?;
                        files.push(b);
                    }
                    say(&mut to, self.start(s, files))?
                }
                Order::Follow {
                    room,
                    from,
                    wait_ms,
                } => {
                    let wait = Duration::from_millis(wait_ms).min(LONGEST_WAIT);
                    say(&mut to, self.room(&room).map(|r| r.follow(from, wait)))?
                }
                Order::Stop { room } => {
                    let r = self.room(&room).map(|r| {
                        r.stop();
                        r.follow(u64::MAX, Duration::ZERO)
                    });
                    say(&mut to, r)?
                }
                Order::Collect { room } => self.collect(&room, &mut to)?,
                Order::Remove { room } => say(&mut to, self.remove(&room))?,
                Order::Seal { room, folder, set } => say(&mut to, self.seal(&room, &folder, &set))?,
                Order::Sets => say(&mut to, self.store.list().map_err(Problem::from))?,
                Order::Forget { set } => say(&mut to, self.forget(&set))?,
            }
        }
    }

    fn rooms(&self) -> MutexGuard<'_, HashMap<String, Kept>> {
        self.rooms.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn folder(&self, uid: u32, room: &str) -> PathBuf {
        self.config.rooms.join(format!("{uid}-{room}"))
    }
    fn room(&self, name: &str) -> Result<Arc<Room>, Problem> {
        match self.rooms().get(name).map(|k| &k.life) {
            None => Err(problem("room.missing", "There is no such room.")),
            Some(Life::Building) => Err(problem("room.building", "The room is being built.")),
            Some(Life::Lost) => Err(problem(
                "room.lost",
                "The room was started before this program began again. It does not run any more.",
            )),
            Some(Life::Here(r)) => Ok(r.clone()),
        }
    }
    fn list(&self) -> Rooms {
        let mut rooms: Vec<RoomLine> = self
            .rooms()
            .iter()
            .map(|(name, k)| RoomLine {
                room: name.clone(),
                state: match &k.life {
                    Life::Building => "building",
                    Life::Here(r) => r.state(),
                    Life::Lost => "lost",
                }
                .into(),
            })
            .collect();
        rooms.sort_by(|a, b| a.room.cmp(&b.room));
        Rooms { rooms }
    }

    fn start(&self, s: Start, files: Vec<Vec<u8>>) -> Result<State, Problem> {
        if !self.proven.holds {
            let broken = self.proven.tried.iter().filter(|(_, held)| !held);
            let broken: Vec<_> = broken.map(|(n, _)| n.as_str()).collect();
            let says = format!("The wall does not hold here: {}.", broken.join(", "));
            return Err(problem("wall.not_proven", says));
        }
        check(&s)?;
        let l = &s.limits;
        let uid = {
            // the folder is made while the list is held, so that two rooms never get one name or one number
            let mut rooms = self.rooms();
            if rooms.contains_key(&s.room) {
                let says = "A room of this name exists. Each name is used once.";
                return Err(problem("room.exists", says));
            }
            // while the list is held nobody takes the set away, and afterwards the list says that it is used
            if let Some(set) = &s.packages {
                self.store.find(set)?;
            }
            let promised: u64 = rooms.values().map(|k| k.disk_mb).sum();
            if free_mb(&self.config.rooms)? < self.config.reserve_mb + promised + l.disk_mb {
                let says = "There is not enough free disk for another room.";
                return Err(problem("room.no_disk", says));
            }
            let mut uids = UIDS;
            let uid = uids.find(|u| rooms.values().all(|k| k.uid != *u));
            let uid = uid.ok_or_else(|| problem("hand.full", "No user number is free."))?;
            std::fs::create_dir(self.folder(uid, &s.room))?;
            let kept = Kept {
                life: Life::Building,
                uid,
                disk_mb: l.disk_mb,
                results: s.results.clone(),
                packages: s.packages.clone(),
            };
            rooms.insert(s.room.clone(), kept);
            uid
        };
        match self.build(&s, uid, files) {
            Ok(room) => {
                let now = room.follow(0, Duration::ZERO);
                if let Some(k) = self.rooms().get_mut(&s.room) {
                    k.life = Life::Here(room);
                }
                Ok(now)
            }
            Err(e) => {
                // what could not be started leaves nothing. If even that fails, it stays in the list
                if clear(&self.folder(uid, &s.room)).is_ok() {
                    self.rooms().remove(&s.room);
                }
                Err(e)
            }
        }
    }

    fn build(&self, s: &Start, uid: u32, files: Vec<Vec<u8>>) -> Result<Arc<Room>, Problem> {
        let home = self.folder(uid, &s.room);
        std::fs::set_permissions(&home, std::fs::Permissions::from_mode(0o700))?;
        let give = |at: &PathBuf| chown(at, Some(uid), Some(uid));
        let tmp = home.join("tmp");
        std::fs::create_dir(&tmp)?;
        give(&tmp)?;
        let mut shows = self.config.shows.clone();
        if let Some(set) = &s.packages {
            let (at, folders) = self.store.find(set)?;
            for f in folders {
                if s.files.iter().any(|given| given.name == f) {
                    let says = format!("“{f}” is the name of the packages here.");
                    return Err(problem("hand.invalid", says));
                }
                std::os::unix::fs::symlink(at.join(&f), home.join(&f))?;
            }
            shows.push(at);
        }
        for (f, bytes) in s.files.iter().zip(files) {
            let at = home.join(&f.name);
            std::fs::write(&at, bytes)?;
            give(&at)?;
        }
        give(&home)?; // last: from here on root may not enter it

        let l = &s.limits;
        let limits = nuah_wall::Limits {
            cores: l.cores,
            memory_mb: l.memory_mb,
            ms: l.ms,
            disk_mb: l.disk_mb,
            processes: l.processes,
        };
        let spec = Spec {
            uid,
            shows,
            command: s.command.clone(),
            env: environment(s, &home.display().to_string()),
            way_out: s.way_out.map(|w| w.port),
            limits: limits.clone(),
            home: home.clone(),
        };
        let counter = Counter::start(&self.config.program, &home, uid, l.disk_mb)?;
        let inside = self
            .wall
            .start(&spec)
            .map_err(|e| problem("wall.failed", e))?;
        let log = (self.config.log_mb << 20) as usize;
        Ok(Arc::new(Room::watch(inside, limits, counter, log)?))
    }

    fn collect(&self, name: &str, to: &mut UnixStream) -> Io<()> {
        match self.room(name) {
            Ok(r) if r.state() != "working" => {}
            Ok(_) => {
                let e = problem("room.working", "The room still runs.");
                return say::<()>(to, Err(e));
            }
            Err(e) => return say::<()>(to, Err(e)),
        }
        let (home, names) = match self.rooms().get(name) {
            Some(k) => (self.folder(k.uid, name), k.results.clone()),
            None => return say::<()>(to, Err(problem("room.missing", "There is no such room."))),
        };
        let mut left = self.config.results_mb << 20;
        let mut all = Collected {
            files: vec![],
            refused: vec![],
        };
        let mut open = vec![];
        for n in names {
            match result(&home, &n, left) {
                Ok((file, m)) => {
                    left -= m.len();
                    all.files.push(File {
                        name: n,
                        size: m.len(),
                    });
                    open.push(file);
                }
                Err(code) => all.refused.push(Refused {
                    name: n,
                    code: code.into(),
                }),
            }
        }
        let sizes: Vec<u64> = all.files.iter().map(|f| f.size).collect();
        say(to, Ok(all))?;
        for (file, size) in open.into_iter().zip(sizes) {
            if std::io::copy(&mut file.take(size), to)? != size {
                return Err(std::io::Error::other("a result became shorter"));
            }
        }
        Ok(())
    }

    fn seal(&self, name: &str, folder: &str, set: &str) -> Result<Sealed, Problem> {
        if !is_set(set) || !is_plain(folder) || folder.contains('/') || folder == "tmp" {
            let says =
                "A set is named with lower-case letters, digits and “-”, and made of one folder.";
            return Err(problem("hand.invalid", says));
        }
        let now = self.room(name)?.follow(u64::MAX, Duration::ZERO);
        match now.ended {
            None => return Err(problem("room.working", "The room still runs.")),
            Some(e) if e.code == Some(0) && now.state == "ended" => {}
            Some(_) => return Err(problem("room.failed", "The room did not end well.")),
        }
        let uid = self.rooms().get(name).map(|k| k.uid);
        let uid = uid.ok_or_else(|| problem("room.missing", "There is no such room."))?;
        self.store.seal(&self.folder(uid, name), folder, set)
    }
    fn forget(&self, set: &str) -> Result<(), Problem> {
        // held to the end, so that no room begins to use it meanwhile
        let rooms = self.rooms();
        if rooms.values().any(|k| k.packages.as_deref() == Some(set)) {
            return Err(problem("set.in_use", "A room uses this set."));
        }
        if is_set(set) {
            self.store.forget(set)?;
        }
        Ok(())
    }

    fn remove(&self, name: &str) -> Result<(), Problem> {
        match self.room(name) {
            Ok(r) => r.stop(),
            Err(e) if e.code == "room.building" => return Err(e),
            Err(_) => {}
        }
        let Some(uid) = self.rooms().get(name).map(|k| k.uid) else {
            return Ok(());
        };
        clear(&self.folder(uid, name))?;
        self.rooms().remove(name);
        Ok(())
    }
}

fn say<T: Serialize>(to: &mut UnixStream, r: Result<T, Problem>) -> Io<()> {
    let a = match r {
        Ok(d) => Answer::Done(d),
        Err(p) => Answer::Problem(p),
    };
    let mut line = serde_json::to_vec(&a)?;
    line.push(b'\n');
    to.write_all(&line)
}

fn free_mb(at: &std::path::Path) -> Io<u64> {
    use std::os::unix::ffi::OsStrExt;
    let at = std::ffi::CString::new(at.as_os_str().as_bytes())?;
    // SAFETY: plain numbers, filled in by the call
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(at.as_ptr(), &mut s) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok((s.f_bavail * s.f_frsize) >> 20)
}

fn check(s: &Start) -> Result<(), Problem> {
    let no = |says: String| Err(problem("hand.invalid", says));
    let letters = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    if s.room.is_empty() || s.room.len() > 64 || !s.room.chars().all(letters) {
        return no("A room is named with lower-case letters, digits and “-”, at most 64.".into());
    }
    for f in &s.files {
        if !is_plain(&f.name) || f.name.contains('/') || f.name == "tmp" {
            return no(format!("“{}” cannot be the name of a file here.", f.name));
        }
    }
    if let Some(n) = s.results.iter().find(|n| !is_plain(n)) {
        return no(format!("“{n}” cannot be the name of a result."));
    }
    if s.results.len() > 100 {
        return no("At most 100 results.".into());
    }
    let l = &s.limits;
    if !(l.cores > 0.0 && l.cores <= 1024.0)
        || [l.memory_mb, l.ms, l.disk_mb, l.processes].contains(&0)
        || l.memory_mb.max(l.disk_mb) > 1 << 30
    {
        return no("Each limit is more than nothing. There is no “unlimited”.".into());
    }
    Ok(())
}

/// Built from nothing. What the caller adds comes last.
fn environment(s: &Start, home: &str) -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> = [
        ("PATH", "/usr/local/bin:/usr/bin:/bin".to_string()),
        ("HOME", home.into()),
        ("TMPDIR", format!("{home}/tmp")),
        ("LANG", "C.UTF-8".into()),
    ]
    .map(|(k, v)| (k.to_string(), v))
    .to_vec();
    if let Some(w) = s.way_out {
        let proxy = format!("http://{}", std::net::SocketAddr::new(w.host, w.port));
        for k in ["http_proxy", "https_proxy", "HTTP_PROXY", "HTTPS_PROXY"] {
            env.push((k.into(), proxy.clone()));
        }
        env.push(("NODE_USE_ENV_PROXY".into(), "1".into()));
    }
    // `~/` is the room's own folder: only here it is known where that is
    env.extend(s.env.iter().map(|(k, v)| (k.clone(), v.strip_prefix("~/").map_or(v.clone(), |rest| format!("{home}/{rest}")))));
    env
}
