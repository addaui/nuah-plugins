// SPDX-License-Identifier: Apache-2.0
//! The only way out: a web proxy with one port for each room. A room reaches the names it was opened for, on 80 and 443, and nothing that
//! is not public. A name is looked up once and then called by its number, so it cannot change between the check and the call.
use crate::allow::{public, Name};
use crate::http::{Body, Head};
use crate::orders::*;
use crate::swap::{lend, Swap, Trust, Waiting};
use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::ops::RangeInclusive;
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixListener;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The longest order.
const ORDER: u64 = 256 * 1024;
pub(crate) const PATIENCE: Duration = Duration::from_secs(15);
const REACH: usize = 100;
/// Loans whose room did not come yet.
const LOANS: usize = 1000;

/// The outside, so that a test can bring its own.
pub trait Net: Send + Sync {
    fn look_up(&self, host: &str) -> std::io::Result<Vec<IpAddr>>;
    fn connect(&self, to: SocketAddr) -> std::io::Result<TcpStream>;
}
pub struct Internet;
impl Net for Internet {
    fn look_up(&self, host: &str) -> std::io::Result<Vec<IpAddr>> {
        Ok((host, 0).to_socket_addrs()?.map(|a| a.ip()).collect())
    }
    fn connect(&self, to: SocketAddr) -> std::io::Result<TcpStream> {
        TcpStream::connect_timeout(&to, PATIENCE)
    }
}

pub struct Config {
    /// Where rooms find it.
    pub listen: IpAddr,
    pub ports: RangeInclusive<u16>,
    /// Names of the network this server stands in; what they point to is refused although it is public.
    pub refuse: Vec<String>,
    /// How long a port and a room's name rest after they were used.
    pub rest: Duration,
    /// Connections of one room at the same time.
    pub at_once: usize,
    /// Connections of one room that are written down.
    pub kept: usize,
    /// The certificates of the web, as PEM. Without them no secret can be lent.
    pub roots: Option<String>,
}
impl Default for Config {
    fn default() -> Config {
        Config { listen: Ipv4Addr::LOCALHOST.into(), ports: 20000..=59999, refuse: vec![], rest: Duration::from_secs(60), at_once: 64, kept: 1000, roots: None }
    }
}

struct Outside {
    config: Config,
    net: Box<dyn Net>,
    trust: Option<Arc<Trust>>,
}
struct Door {
    port: u16,
    reach: Vec<Name>,
    until: u64,
    listener: TcpListener,
    /// Gone when it closes.
    swap: Mutex<Option<Arc<Swap>>>,
    state: Mutex<State>,
}
#[derive(Default)]
struct State {
    closed: Option<Instant>,
    next: u64,
    /// Both ends of what is open now, to cut them.
    live: HashMap<u64, Vec<TcpStream>>,
    lines: Vec<Line>,
    more: u64,
}
struct Line {
    address: String,
    at: u64,
    note: Arc<Note>,
}
/// What becomes of a connection while it goes on.
#[derive(Default)]
pub(crate) struct Note {
    pub sent: AtomicU64,
    pub received: AtomicU64,
    pub refused: OnceLock<&'static str>,
    pub secrets: OnceLock<Vec<String>>,
}
#[derive(Default)]
struct Doors {
    by_room: BTreeMap<String, Arc<Door>>,
    last: Option<u16>,
    /// By ticket.
    lent: HashMap<String, Waiting>,
}
pub struct Gate {
    outside: Arc<Outside>,
    doors: Arc<Mutex<Doors>>,
}

/// A thread that failed leaves nothing half written here, so its lock is still good.
fn hold<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

impl Gate {
    pub fn new(config: Config, net: Box<dyn Net>) -> Gate {
        let trust = config.roots.as_deref().and_then(|r| Trust::new(r).map_err(|e| eprintln!("nuah-gate: no secrets here: {e}")).ok()).map(Arc::new);
        let gate = Gate { outside: Arc::new(Outside { config, net, trust }), doors: Default::default() };
        let (doors, rest) = (Arc::downgrade(&gate.doors), gate.outside.config.rest);
        std::thread::spawn(move || tidy(doors, rest));
        gate
    }

    /// Keep secrets for one room. What comes back is no secret.
    pub fn lend(&self, l: Lend) -> Result<Lent, Problem> {
        if self.outside.trust.is_none() {
            return Err(problem("gate.no_trust", "This gate has no certificates of the web, so it cannot use secrets"));
        }
        let (ticket, waiting, lent) = lend(l)?;
        let mut doors = hold(&self.doors);
        if doors.lent.len() >= LOANS {
            return Err(problem("gate.full", "Too many secrets wait for a room"));
        }
        doors.lent.insert(ticket, waiting);
        Ok(lent)
    }

    pub fn open(&self, o: Open) -> Result<WayOut, Problem> {
        if o.room.is_empty() || o.room.len() > 64 || !o.room.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            return Err(problem("gate.name", "A room is named with letters, digits and -, at most 64"));
        }
        if o.reach.len() > REACH {
            return Err(problem("gate.address", format!("At most {REACH} addresses can be named")));
        }
        let name = |r: &String| Name::parse(r).ok_or_else(|| problem("gate.address", format!("“{r}” is not an address like api.example.com or *.example.org")));
        let mut reach = o.reach.iter().map(name).collect::<Result<Vec<_>, _>>()?;
        let c = &self.outside.config;
        let mut doors = hold(&self.doors);
        doors.forget(c.rest);
        if doors.by_room.contains_key(&o.room) {
            return Err(problem("gate.exists", "This room had its way out already"));
        }
        let mut swap = None;
        if let Some(t) = &o.ticket {
            let lent = doors.lent.remove(t).filter(|w| w.until > now());
            let (lent, trust) = lent.zip(self.outside.trust.clone()).ok_or_else(|| problem("gate.ticket", "The secrets for this room are not here any more"))?;
            let s = Swap::new(trust, lent.secrets)?;
            reach.extend(s.hosts().filter_map(|h| Name::parse(h)));
            swap = Some(Arc::new(s));
        }
        let trust = swap.as_ref().and(self.outside.trust.as_ref()).map(|t| t.bundle.clone());
        let (from, to) = (*c.ports.start() as u32, *c.ports.end() as u32);
        let count = to - from + 1;
        let start = doors.last.map_or(0, |l| l as u32 - from + 1);
        let free = (0..count).map(|n| (from + (start + n) % count) as u16).find_map(|p| {
            // what rests is still in the list
            let taken = doors.by_room.values().any(|d| d.port == p);
            (!taken).then(|| TcpListener::bind((c.listen, p)).ok()).flatten().map(|l| (p, l))
        });
        let (port, listener) = free.ok_or_else(|| problem("gate.full", "No port is free"))?;
        doors.last = Some(port);
        let door = Arc::new(Door { port, reach, until: o.until, listener, swap: Mutex::new(swap), state: Default::default() });
        doors.by_room.insert(o.room, door.clone());
        let outside = self.outside.clone();
        std::thread::spawn(move || door.attend(&outside));
        Ok(WayOut { host: c.listen, port, trust })
    }

    pub fn close(&self, room: &str) {
        let door = hold(&self.doors).by_room.get(room).cloned();
        if let Some(d) = door {
            d.close();
        }
    }

    pub fn seen(&self, room: &str) -> Result<Seen, Problem> {
        let door = hold(&self.doors).by_room.get(room).cloned().ok_or_else(|| problem("gate.unknown", "No such room"))?;
        let s = hold(&door.state);
        let show = |l: &Line| Connection {
            address: l.address.clone(),
            at: l.at,
            sent: l.note.sent.load(Relaxed),
            received: l.note.received.load(Relaxed),
            secrets: l.note.secrets.get().cloned().unwrap_or_default(),
            refused: l.note.refused.get().map(|r| r.to_string()),
        };
        Ok(Seen { connections: s.lines.iter().map(show).collect(), more: s.more })
    }

    /// Take orders until the socket fails.
    pub fn serve(self: Arc<Self>, orders: UnixListener) {
        for s in orders.incoming().flatten() {
            let me = self.clone();
            std::thread::spawn(move || {
                let _ = s.set_read_timeout(Some(PATIENCE));
                let mut line = String::new();
                if BufReader::new((&s).take(ORDER)).read_line(&mut line).is_err() {
                    return;
                }
                let said = match serde_json::from_str(&line) {
                    Ok(o) => me.obey(o),
                    // never the words of the order: a secret may be in it
                    Err(e) => Answer::Problem(problem("gate.order", format!("The order is not understood at letter {}", e.column()))),
                };
                let mut text = serde_json::to_vec(&said).expect("an answer is JSON");
                text.push(b'\n');
                let _ = (&s).write_all(&text);
            });
        }
    }
    fn obey(&self, o: Order) -> Answer<serde_json::Value> {
        let json = |v| serde_json::to_value(v).expect("an answer is JSON");
        let done = match o {
            Order::Lend(l) => self.lend(l).map(|l| serde_json::to_value(l).expect("an answer is JSON")),
            Order::Open(o) => self.open(o).map(|w| serde_json::to_value(w).expect("an answer is JSON")),
            Order::Close { room } => {
                self.close(&room);
                Ok(serde_json::json!({}))
            }
            Order::Seen { room } => self.seen(&room).map(json),
        };
        match done {
            Ok(v) => Answer::Done(v),
            Err(p) => Answer::Problem(p),
        }
    }
}
impl Drop for Gate {
    fn drop(&mut self) {
        for d in hold(&self.doors).by_room.values() {
            d.close();
        }
    }
}
impl Doors {
    fn forget(&mut self, rest: Duration) {
        self.by_room.retain(|_, d| hold(&d.state).closed.is_none_or(|c| c.elapsed() < rest));
    }
}
/// Close what is over, forget what has rested. Ends with the gate.
fn tidy(doors: Weak<Mutex<Doors>>, rest: Duration) {
    while let Some(d) = doors.upgrade() {
        let mut d = hold(&d);
        let now = now();
        d.by_room.values().filter(|d| d.until <= now).for_each(|d| d.close());
        d.lent.retain(|_, w| w.until > now);
        d.forget(rest);
        drop(d);
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// What a request asks for, read once and written new.
struct Asked {
    host: String,
    port: u16,
    /// For a plain request: what goes on, and how many bytes of body follow. None for a tunnel.
    plain: Option<(Vec<u8>, u64)>,
}

impl Door {
    fn close(&self) {
        *hold(&self.swap) = None;
        let mut s = hold(&self.state);
        if s.closed.is_none() {
            s.closed = Some(Instant::now());
            // SAFETY: the listener is ours and open. This wakes the thread that waits on it.
            unsafe { libc::shutdown(self.listener.as_raw_fd(), libc::SHUT_RDWR) };
        }
        for c in s.live.drain().flat_map(|(_, both)| both) {
            let _ = c.shutdown(Shutdown::Both);
        }
    }

    fn attend(self: Arc<Self>, outside: &Arc<Outside>) {
        loop {
            let came = self.listener.accept();
            if hold(&self.state).closed.is_some() {
                return;
            }
            let Ok((client, _)) = came else {
                // out of file numbers, for example: it passes
                std::thread::sleep(Duration::from_millis(20));
                continue;
            };
            let Some(id) = self.enter(&client, outside.config.at_once) else {
                self.write(outside, "?".into(), Some("too_many"));
                refuse(&client);
                continue;
            };
            let (me, outside) = (self.clone(), outside.clone());
            std::thread::spawn(move || {
                me.through(id, client, &outside);
                hold(&me.state).live.remove(&id);
            });
        }
    }
    fn enter(&self, client: &TcpStream, at_once: usize) -> Option<u64> {
        let copy = client.try_clone().ok()?;
        let mut s = hold(&self.state);
        if s.closed.is_some() || s.live.len() >= at_once {
            return None;
        }
        s.next += 1;
        let id = s.next;
        s.live.insert(id, vec![copy]);
        Some(id)
    }
    fn write(&self, outside: &Outside, address: String, refused: Option<&'static str>) -> Arc<Note> {
        let note = Arc::new(Note { refused: refused.map(OnceLock::from).unwrap_or_default(), ..Default::default() });
        let mut s = hold(&self.state);
        if s.lines.len() < outside.config.kept {
            s.lines.push(Line { address, at: now(), note: note.clone() });
        } else {
            s.more += 1;
        }
        note
    }

    fn through(&self, id: u64, client: TcpStream, outside: &Outside) {
        let _ = client.set_read_timeout(Some(PATIENCE));
        let mut from = BufReader::new(&client);
        let Some(asked) = read(&mut from) else {
            self.write(outside, "?".into(), Some("not_understood"));
            return refuse(&client);
        };
        let address = format!("{}:{}", asked.host, asked.port);
        let swap = hold(&self.swap).clone().filter(|s| s.covers(&asked.host));
        let port = if swap.is_some() && (asked.port != 443 || asked.plain.is_some()) { Err("port") } else { Ok(()) };
        let server = port.and_then(|_| self.allowed(&asked, outside)).and_then(|to| outside.net.connect(to).map_err(|_| "no_answer"));
        let server = match server {
            Ok(s) => s,
            Err(why) => {
                self.write(outside, address, Some(why));
                return refuse(&client);
            }
        };
        let note = self.write(outside, address, None);
        let Ok(copy) = server.try_clone() else { return };
        match hold(&self.state).live.get_mut(&id) {
            Some(both) => both.push(copy),
            // closed in the meantime
            None => return,
        }
        if let Some(swap) = swap {
            if (&client).write_all(b"HTTP/1.1 200 OK\r\n\r\n").is_ok() {
                if let Err(why) = swap.through(&asked.host, &mut from, &client, &server, &note) {
                    let _ = note.refused.set(why);
                }
            }
            let _ = client.shutdown(Shutdown::Both);
            let _ = server.shutdown(Shutdown::Both);
            return;
        }
        let _ = client.set_read_timeout(None);
        let (sent, received) = (&note.sent, &note.received);
        let length = match &asked.plain {
            None => {
                if (&client).write_all(b"HTTP/1.1 200 OK\r\n\r\n").is_err() {
                    return;
                }
                u64::MAX
            }
            Some((head, length)) => {
                if (&server).write_all(head).is_err() {
                    return;
                }
                sent.fetch_add(head.len() as u64, Relaxed);
                *length
            }
        };
        std::thread::scope(|s| {
            let up = &server;
            s.spawn(move || {
                pass(&mut from.take(length), up, sent);
                // a plain server may take an end for a goodbye, so only a tunnel is told
                if length == u64::MAX {
                    let _ = up.shutdown(Shutdown::Write);
                }
            });
            pass(&mut &server, &client, received);
            // the server is done, so nothing more is wanted from the room
            let _ = client.shutdown(Shutdown::Both);
            let _ = server.shutdown(Shutdown::Both);
        });
    }

    /// One address to call, or why not.
    fn allowed(&self, asked: &Asked, outside: &Outside) -> Result<SocketAddr, &'static str> {
        if !matches!(asked.port, 80 | 443) {
            return Err("port");
        }
        if !self.reach.iter().any(|n| n.covers(&asked.host)) {
            return Err("not_named");
        }
        let found = outside.net.look_up(&asked.host).map_err(|_| "not_found")?;
        let mut home = vec![];
        for h in &outside.config.refuse {
            // not known where home is: then this may be it
            home.extend(outside.net.look_up(h).map_err(|_| "not_public")?);
        }
        if found.iter().any(|ip| !public(*ip) || home.contains(ip)) {
            return Err("not_public");
        }
        // A home often has a whole block of the newer addresses, and nobody can tell which: only the older kind is called.
        let ip = found.into_iter().find(IpAddr::is_ipv4).ok_or("not_found")?;
        Ok(SocketAddr::new(ip, asked.port))
    }
}

fn refuse(mut client: &TcpStream) {
    let _ = client.write_all(b"HTTP/1.1 403 Refused by the gate\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
    let _ = client.shutdown(Shutdown::Write);
}
fn pass(from: &mut dyn Read, mut to: &TcpStream, count: &AtomicU64) {
    let mut b = [0; 32 * 1024];
    while let Ok(n @ 1..) = from.read(&mut b) {
        if to.write_all(&b[..n]).is_err() {
            break;
        }
        count.fetch_add(n as u64, Relaxed);
    }
}

fn read(from: &mut impl BufRead) -> Option<Asked> {
    let asked = Head::read(from)?;
    let [verb, target, version] = asked.first.split(' ').collect::<Vec<_>>()[..] else { return None };
    if !verb.bytes().all(|b| b.is_ascii_uppercase()) || !matches!(version, "HTTP/1.1" | "HTTP/1.0") {
        return None;
    }
    if verb == "CONNECT" {
        let (host, port) = target.rsplit_once(':')?;
        return Some(Asked { host: host_of(host)?, port: port_of(port), plain: None });
    }
    let rest = target.get(..7).filter(|s| s.eq_ignore_ascii_case("http://")).map(|_| &target[7..])?;
    let at = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (place, path) = rest.split_at(at);
    let (host, port) = place.split_once(':').unwrap_or((place, "80"));
    let slash = if path.starts_with('/') { "" } else { "/" };
    let mut head = format!("{verb} {slash}{path} HTTP/1.1\r\nHost: {place}\r\nConnection: close\r\n");
    let length = match asked.body()? {
        Body::Open => 0,
        Body::Length(n) => n,
        Body::Chunked => return None,
    };
    for (name, l) in &asked.lines {
        match name.as_str() {
            "connection" | "keep-alive" | "upgrade" | "te" | "trailer" | "host" | "forwarded" | "x-real-ip" => continue,
            n if n.starts_with("proxy-") || n.starts_with("x-forwarded") => continue,
            _ => {}
        }
        head += l;
        head += "\r\n";
    }
    head += "\r\n";
    Some(Asked { host: host_of(host)?, port: port_of(port), plain: Some((head.into_bytes(), length)) })
}
fn host_of(h: &str) -> Option<String> {
    ((1..=253).contains(&h.len()) && h.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')).then(|| h.to_ascii_lowercase())
}
/// 0, which is refused, for what is no port.
fn port_of(p: &str) -> u16 {
    p.bytes().all(|b| b.is_ascii_digit()).then(|| p.parse().ok()).flatten().unwrap_or(0)
}
