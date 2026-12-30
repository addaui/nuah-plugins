// SPDX-License-Identifier: Apache-2.0
//! What the gate lets a room do. Names and the outside are stand-ins: nothing here reaches the internet.
use nuah_egress::{public, Config, Gate, Net, Open};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const OUTSIDE: &str = "93.184.215.14";

/// Names as the test says, and every address leads to one server here, which answers `hi` and keeps what it was sent.
struct World {
    names: Mutex<HashMap<String, Vec<Vec<IpAddr>>>>,
    called: Mutex<Vec<SocketAddr>>,
    got: Arc<Mutex<Vec<Vec<u8>>>>,
    server: SocketAddr,
}
impl World {
    fn new() -> Arc<World> {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = server.local_addr().unwrap();
        let got: Arc<Mutex<Vec<Vec<u8>>>> = Default::default();
        let keep = got.clone();
        std::thread::spawn(move || {
            for s in server.incoming() {
                let (mut s, keep) = (s.unwrap(), keep.clone());
                std::thread::spawn(move || {
                    let n = {
                        let mut k = keep.lock().unwrap();
                        k.push(vec![]);
                        k.len() - 1
                    };
                    let mut b = [0; 4096];
                    while let Ok(len @ 1..) = s.read(&mut b) {
                        keep.lock().unwrap()[n].extend(&b[..len]);
                        let _ = s.write_all(b"HTTP/1.1 200 OK\r\nconnection: close\r\n\r\nhi");
                        // a web server says goodbye after a plain request, once its body is here
                        if keep.lock().unwrap()[n].windows(8).any(|w| w == b"HTTP/1.1") {
                            s.set_read_timeout(Some(Duration::from_millis(50))).unwrap();
                        }
                    }
                });
            }
        });
        let w = World { names: Default::default(), called: Default::default(), got, server: at };
        for n in ["api.example.com", "a.example.org", "deep.a.example.org", "example.org", "other.example.com"] {
            w.name(n, &[&[OUTSIDE]]);
        }
        Arc::new(w)
    }
    /// What each look-up answers, one after the other; the last one stays.
    fn name(&self, name: &str, answers: &[&[&str]]) {
        let to = answers.iter().map(|a| a.iter().map(|i| i.parse().unwrap()).collect()).collect();
        self.names.lock().unwrap().insert(name.into(), to);
    }
    fn sent(&self) -> String {
        std::thread::sleep(Duration::from_millis(50));
        String::from_utf8(self.got.lock().unwrap().concat()).unwrap()
    }
    fn called(&self) -> Vec<String> {
        self.called.lock().unwrap().iter().map(|a| a.to_string()).collect()
    }
}
struct Through(Arc<World>);
impl Net for Through {
    fn look_up(&self, host: &str) -> std::io::Result<Vec<IpAddr>> {
        let mut names = self.0.names.lock().unwrap();
        let a = names.get_mut(host).ok_or_else(|| std::io::Error::other("no such name"))?;
        Ok(if a.len() > 1 { a.remove(0) } else { a[0].clone() })
    }
    fn connect(&self, to: SocketAddr) -> std::io::Result<TcpStream> {
        self.0.called.lock().unwrap().push(to);
        TcpStream::connect(self.0.server)
    }
}

fn gate(w: &Arc<World>) -> Gate {
    gate_with(w, |_| {})
}
fn gate_with(w: &Arc<World>, change: impl Fn(&mut Config)) -> Gate {
    let mut c = Config { listen: "127.0.0.1".parse().unwrap(), refuse: vec![], rest: Duration::from_secs(60), ..Config::default() };
    // side by side with the other tests of this file
    static NEXT: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);
    let from = 20000 + 100 * NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    c.ports = from..=from + 99;
    change(&mut c);
    Gate::new(c, Box::new(Through(w.clone())))
}
fn soon() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64 + 60_000
}
fn open(g: &Gate, room: &str, reach: &[&str]) -> SocketAddr {
    g.open(Open { room: room.into(), reach: reach.iter().map(|r| r.to_string()).collect(), until: soon(), ticket: None }).map(|w| SocketAddr::new(w.host, w.port)).unwrap()
}
fn ask(at: SocketAddr, text: &str) -> String {
    let mut s = TcpStream::connect(at).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    s.write_all(text.as_bytes()).unwrap();
    let mut said = vec![];
    let _ = s.read_to_end(&mut said);
    String::from_utf8_lossy(&said).into()
}
fn get(at: SocketAddr, host: &str) -> String {
    ask(at, &format!("GET http://{host}/ HTTP/1.1\r\nHost: {host}\r\n\r\n"))
}
fn tunnel(at: SocketAddr, to: &str) -> (TcpStream, String) {
    let mut s = TcpStream::connect(at).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    s.write_all(format!("CONNECT {to} HTTP/1.1\r\nHost: {to}\r\n\r\n").as_bytes()).unwrap();
    let mut b = [0; 200];
    let n = s.read(&mut b).unwrap_or(0);
    let said = String::from_utf8_lossy(&b[..n]).into();
    (s, said)
}

#[test]
fn a_named_address_is_reached_both_ways() {
    let w = World::new();
    let g = gate(&w);
    let at = open(&g, "one", &["api.example.com"]);
    assert!(get(at, "api.example.com").ends_with("hi"));
    let (mut s, said) = tunnel(at, "API.example.com:443");
    assert!(said.starts_with("HTTP/1.1 200"), "{said}");
    s.write_all(b"secret words").unwrap();
    let mut b = [0; 200];
    assert!(s.read(&mut b).unwrap() > 0);
    assert!(w.sent().contains("secret words"));
    assert_eq!(w.called(), [format!("{OUTSIDE}:80"), format!("{OUTSIDE}:443")]);
}

#[test]
fn an_address_not_named_is_refused() {
    let w = World::new();
    let g = gate(&w);
    let at = open(&g, "one", &["api.example.com"]);
    for to in ["other.example.com", "example.com", "xapi.example.com", "api.example.com.evil.org", OUTSIDE, "api.example.com@other.example.com"] {
        assert!(get(at, to).starts_with("HTTP/1.1 403"), "{to}");
        assert!(tunnel(at, &format!("{to}:443")).1.starts_with("HTTP/1.1 403"), "{to}");
    }
    // nobody asked for a way anywhere
    let none = open(&g, "two", &[]);
    assert!(get(none, "api.example.com").starts_with("HTTP/1.1 403"));
    assert!(w.called().is_empty());
}

#[test]
fn star_covers_names_below_and_not_the_name_itself() {
    let w = World::new();
    let g = gate(&w);
    let at = open(&g, "one", &["*.example.org"]);
    assert!(get(at, "a.example.org").ends_with("hi"));
    assert!(get(at, "deep.a.example.org").ends_with("hi"));
    assert!(get(at, "example.org").starts_with("HTTP/1.1 403"));
}

#[test]
fn private_local_and_cloud_addresses_are_refused() {
    let inside = [
        "0.0.0.0", "10.0.12.1", "172.16.0.1", "172.31.255.1", "192.168.1.1", "127.0.0.1", "169.254.169.254", "100.64.0.1", "100.127.0.1", "192.0.0.8",
        "198.18.0.1", "224.0.0.1", "255.255.255.255", "::1", "::", "::ffff:192.168.1.1", "::ffff:127.0.0.1", "::127.0.0.1", "fe80::1", "fd00::1", "ff02::1",
        "64:ff9b::a00:1", "2002:c0a8:0101::1", "2001::1",
    ];
    for i in inside {
        assert!(!public(i.parse().unwrap()), "{i}");
    }
    for i in [OUTSIDE, "1.1.1.1", "172.32.0.1", "100.128.0.1", "::ffff:1.1.1.1", "2606:4700::1111"] {
        assert!(public(i.parse().unwrap()), "{i}");
    }
    let w = World::new();
    let g = gate(&w);
    let at = open(&g, "one", &["api.example.com"]);
    for i in inside {
        w.name("api.example.com", &[&[i]]);
        assert!(get(at, "api.example.com").starts_with("HTTP/1.1 403"), "{i}");
        // one bad answer among good ones is enough
        w.name("api.example.com", &[&[OUTSIDE, i]]);
        assert!(tunnel(at, "api.example.com:443").1.starts_with("HTTP/1.1 403"), "{i}");
    }
    assert!(w.called().is_empty());
}

#[test]
fn the_home_public_address_is_refused() {
    let w = World::new();
    w.name("home.example.net", &[&["8.8.4.4"]]);
    w.name("api.example.com", &[&["8.8.4.4"]]);
    let g = gate_with(&w, |c| c.refuse = vec!["home.example.net".into()]);
    let at = open(&g, "one", &["api.example.com", "a.example.org"]);
    assert!(get(at, "api.example.com").starts_with("HTTP/1.1 403"));
    assert!(get(at, "a.example.org").ends_with("hi"));
    // not known where home is: nothing goes out
    w.names.lock().unwrap().remove("home.example.net");
    assert!(get(at, "a.example.org").starts_with("HTTP/1.1 403"));
}

#[test]
fn a_name_that_changes_between_look_up_and_call_is_not_reached() {
    let w = World::new();
    w.name("api.example.com", &[&[OUTSIDE], &["127.0.0.1"]]);
    let g = gate(&w);
    let at = open(&g, "one", &["api.example.com"]);
    assert!(get(at, "api.example.com").ends_with("hi"));
    assert_eq!(w.called(), [format!("{OUTSIDE}:80")]);
    assert!(get(at, "api.example.com").starts_with("HTTP/1.1 403"));
    assert_eq!(w.called().len(), 1);
}

#[test]
fn only_80_and_443() {
    let w = World::new();
    let g = gate(&w);
    let at = open(&g, "one", &["api.example.com"]);
    for p in ["22", "5432", "0", "8080", "65536", "443x", "-1", ""] {
        assert!(tunnel(at, &format!("api.example.com:{p}")).1.starts_with("HTTP/1.1 403"), "{p}");
    }
    assert!(get(at, "api.example.com:8080").starts_with("HTTP/1.1 403"));
    assert!(w.called().is_empty());
}

#[test]
fn one_request_per_plain_connection() {
    let w = World::new();
    let g = gate(&w);
    let at = open(&g, "one", &["api.example.com"]);
    let two = "POST http://api.example.com/a?b=1 HTTP/1.1\r\nHost: other.example.com\r\nConnection: keep-alive\r\nProxy-Authorization: x\r\nX-Forwarded-For: 1.2.3.4\r\nContent-Length: 2\r\n\r\nokGET /second HTTP/1.1\r\nHost: other.example.com\r\n\r\n";
    assert!(ask(at, two).contains("200"));
    let sent = w.sent();
    assert!(sent.starts_with("POST /a?b=1 HTTP/1.1\r\n"), "{sent}");
    assert!(sent.contains("Host: api.example.com\r\n") && sent.contains("Connection: close\r\n") && sent.ends_with("\r\n\r\nok"), "{sent}");
    for no in ["second", "other.example.com", "keep-alive", "Proxy-", "Forwarded"] {
        assert!(!sent.contains(no), "{no} in {sent}");
    }
    // two readings of one request are how a second one is hidden
    for bad in [
        "Transfer-Encoding: chunked\r\n",
        "Content-Length: 1\r\nContent-Length: 2\r\n",
        "Content-Length: +1\r\n",
        "A: b\r\n folded\r\n",
        "A: b\nHost: other.example.com\r\n",
        "No colon\r\n",
        "Host : x\r\n",
    ] {
        let said = ask(at, &format!("POST http://api.example.com/ HTTP/1.1\r\n{bad}\r\n"));
        assert!(said.starts_with("HTTP/1.1 403"), "{bad:?}: {said}");
    }
}

#[test]
fn a_closed_port_answers_nobody() {
    let w = World::new();
    let g = gate(&w);
    let at = open(&g, "one", &["api.example.com"]);
    let (mut s, _) = tunnel(at, "api.example.com:443");
    g.close("one");
    g.close("one"); // twice is harmless, and so is one nobody knows
    g.close("nobody");
    assert!(TcpStream::connect(at).is_err());
    // what was open is cut
    let from = Instant::now();
    let mut b = [0; 10];
    assert!(matches!(s.read(&mut b), Ok(0) | Err(_)) && from.elapsed() < Duration::from_secs(2));
    // and it closes by itself
    let u = soon() - 60_000 + 300;
    let at = g.open(Open { room: "two".into(), reach: vec![], until: u, ticket: None }).unwrap();
    std::thread::sleep(Duration::from_millis(1600));
    assert!(TcpStream::connect((at.host, at.port)).is_err());
}

#[test]
fn a_port_is_not_given_again_within_a_minute() {
    let w = World::new();
    let g = gate_with(&w, |c| c.ports = 59990..=59991);
    let (a, b) = (open(&g, "a", &[]), open(&g, "b", &[]));
    assert_ne!(a, b);
    g.close("a");
    let full = g.open(Open { room: "c".into(), reach: vec![], until: soon(), ticket: None }).unwrap_err();
    assert_eq!(full.code, "gate.full");
    // a name is not used twice either
    assert_eq!(g.open(Open { room: "b".into(), reach: vec![], until: soon(), ticket: None }).unwrap_err().code, "gate.exists");
    let g = gate_with(&w, |c| (c.ports, c.rest) = (59992..=59992, Duration::from_millis(200)));
    open(&g, "a", &[]);
    g.close("a");
    std::thread::sleep(Duration::from_millis(300));
    open(&g, "c", &[]);
}

#[test]
fn nothing_of_the_content_is_kept() {
    let w = World::new();
    let g = gate(&w);
    let at = open(&g, "one", &["api.example.com"]);
    ask(at, "POST http://api.example.com/PATH-MARK?q=QUERY-MARK HTTP/1.1\r\nX-Key: HEAD-MARK\r\nContent-Length: 9\r\n\r\nBODY-MARK");
    get(at, "other.example.com");
    get(at, "MARK\u{1}<b>");
    let (mut s, _) = tunnel(at, "api.example.com:443");
    s.write_all(b"BODY-MARK").unwrap();
    s.read_exact(&mut [0; 10]).unwrap();
    drop(s);
    std::thread::sleep(Duration::from_millis(100));
    let seen = g.seen("one").unwrap();
    let text = serde_json::to_string(&seen).unwrap();
    assert!(!text.contains("MARK"), "{text}");
    let c = &seen.connections;
    assert_eq!(c.len(), 4, "{text}");
    assert_eq!((c[0].address.as_str(), &c[0].refused), ("api.example.com:80", &None));
    assert!(c[0].sent > 9 && c[0].received > 2 && c[0].at > 0, "{text}");
    assert_eq!((c[1].address.as_str(), c[1].refused.as_deref()), ("other.example.com:80", Some("not_named")));
    assert_eq!((c[2].address.as_str(), c[2].refused.as_deref()), ("?", Some("not_understood")));
    assert_eq!(c[3].sent, 9);
    // still there after closing, for whoever asks at the end; nothing about a room nobody opened
    g.close("one");
    assert_eq!(g.seen("one").unwrap().connections.len(), 4);
    assert_eq!(g.seen("two").unwrap_err().code, "gate.unknown");
}

#[test]
fn reach_with_an_ip_address_or_a_path_is_invalid() {
    let w = World::new();
    let g = gate(&w);
    for bad in [
        "1.2.3.4", "3232235777", "0x7f.1", "[::1]", "::1", "example.com/path", "https://example.com", "example.com:443", "localhost", "*", "*.", "*.com",
        "a.*.com", "*example.com", "", ".example.com", "example.com.", "exa mple.com", "-a.example.com", "bücher.example", "a..b.com", "user@example.com",
    ] {
        let e = g.open(Open { room: "one".into(), reach: vec![bad.into()], until: soon(), ticket: None }).unwrap_err();
        assert_eq!(e.code, "gate.address", "{bad}");
        assert!(bad.is_empty() || e.says.contains(bad), "{}", e.says);
    }
    let many: Vec<String> = (0..101).map(|n| format!("a{n}.example.com")).collect();
    assert_eq!(g.open(Open { room: "one".into(), reach: many, until: soon(), ticket: None }).unwrap_err().code, "gate.address");
}

#[test]
fn one_room_cannot_use_it_up() {
    let w = World::new();
    let g = gate_with(&w, |c| (c.at_once, c.kept) = (3, 5));
    let at = open(&g, "one", &["api.example.com"]);
    let open_ones: Vec<_> = (0..3).map(|_| tunnel(at, "api.example.com:443")).collect();
    assert!(open_ones.iter().all(|t| t.1.contains("200")));
    assert!(!tunnel(at, "api.example.com:443").1.contains("200"));
    // another room does not notice
    assert!(get(open(&g, "two", &["api.example.com"]), "api.example.com").ends_with("hi"));
    drop(open_ones);
    std::thread::sleep(Duration::from_millis(100));
    for _ in 0..6 {
        get(at, "other.example.com");
    }
    let s = g.seen("one").unwrap();
    assert_eq!((s.connections.len(), s.more), (5, 4 + 6 - 5));
    // a head without end is not read for ever
    let long = format!("GET http://api.example.com/ HTTP/1.1\r\nA: {}\r\n\r\n", "x".repeat(70_000));
    assert!(!ask(at, &long).contains("200"));
}
