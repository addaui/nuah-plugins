// SPDX-License-Identifier: Apache-2.0
//! Code that wants the key of a service, and a service that repeats it. Nothing here reaches the internet.
use nuah_egress::{Config, Gate, Lend, LendOne, Lent, Net, Open};
use rcgen::{BasicConstraints, CertificateParams, IsCa, Issuer, KeyPair, KeyUsagePurpose};
use rustls::pki_types::{pem::PemObject, CertificateDer, PrivatePkcs8KeyDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, ServerConfig, ServerConnection, StreamOwned};
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const KEY: &str = "sk/live+8f2a&d4c6=e0b1";
const API: &str = "api.example.com";

fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}
/// What the service says to a request. The request is everything it was sent.
type Says = dyn Fn(&str) -> Vec<Vec<u8>> + Send + Sync;

/// A service with a certificate of the pretend web, for whatever name it was given.
struct Web {
    roots: String,
    at: SocketAddr,
    got: Arc<Mutex<Vec<String>>>,
}
fn web(name: &str, says: Box<Says>) -> Web {
    let mut p = CertificateParams::new(vec![]).unwrap();
    p.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    p.key_usages = vec![KeyUsagePurpose::KeyCertSign];
    let key = KeyPair::generate().unwrap();
    let roots = p.self_signed(&key).unwrap().pem();
    let issuer = Issuer::new(p, key);
    let own = KeyPair::generate().unwrap();
    let cert = CertificateParams::new(vec![name.to_string()]).unwrap().signed_by(&own, &issuer).unwrap();
    let c = ServerConfig::builder_with_provider(provider()).with_safe_default_protocol_versions().unwrap().with_no_client_auth();
    let c = Arc::new(c.with_single_cert(vec![cert.der().clone()], PrivatePkcs8KeyDer::from(own.serialize_der()).into()).unwrap());
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = l.local_addr().unwrap();
    let got: Arc<Mutex<Vec<String>>> = Default::default();
    let (keep, says) = (got.clone(), Arc::new(says));
    std::thread::spawn(move || {
        for s in l.incoming() {
            let (s, c, keep, says) = (s.unwrap(), c.clone(), keep.clone(), says.clone());
            std::thread::spawn(move || {
                s.set_read_timeout(Some(Duration::from_millis(150))).unwrap();
                let mut s = StreamOwned::new(ServerConnection::new(c).unwrap(), s);
                let mut asked = vec![];
                let _ = s.read_to_end(&mut asked);
                if asked.is_empty() {
                    return;
                }
                let asked = String::from_utf8_lossy(&asked).to_string();
                keep.lock().unwrap().push(asked.clone());
                for piece in says(&asked) {
                    if s.write_all(&piece).and_then(|_| s.flush()).is_err() {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
                s.conn.send_close_notify();
                let _ = s.flush();
            });
        }
    });
    Web { roots, at, got }
}
fn answer(body: &str) -> Vec<u8> {
    format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len()).into_bytes()
}
/// Says back everything it was sent.
fn echo() -> Web {
    web(API, Box::new(|asked| vec![answer(asked)]))
}
struct Through(SocketAddr);
impl Net for Through {
    fn look_up(&self, _: &str) -> std::io::Result<Vec<IpAddr>> {
        Ok(vec!["93.184.215.14".parse().unwrap()])
    }
    fn connect(&self, _: SocketAddr) -> std::io::Result<TcpStream> {
        TcpStream::connect(self.0)
    }
}
fn gate(w: &Web) -> Gate {
    static NEXT: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);
    let from = 24000 + 100 * NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let config = Config { listen: "127.0.0.1".parse().unwrap(), ports: from..=from + 99, roots: Some(w.roots.clone()), ..Config::default() };
    Gate::new(config, Box::new(Through(w.at)))
}
fn soon() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64 + 60_000
}
fn lend(g: &Gate, only_read: bool) -> Lent {
    g.lend(Lend { secrets: vec![LendOne { name: "shop".into(), value: KEY.into(), address: API.into(), only_read }], until: soon() }).unwrap()
}
struct Room {
    at: SocketAddr,
    trust: String,
    stand_in: String,
}
fn room(g: &Gate, name: &str, reach: &[&str], only_read: bool) -> Room {
    let lent = lend(g, only_read);
    let w = g.open(Open { room: name.into(), reach: reach.iter().map(|r| r.to_string()).collect(), until: soon(), ticket: Some(lent.ticket) }).unwrap();
    Room { at: SocketAddr::new(w.host, w.port), trust: w.trust.unwrap(), stand_in: lent.stand_ins[0].stand_in.clone() }
}
impl Room {
    /// What came back, or why it did not.
    fn ask(&self, host: &str, text: &str) -> Result<String, String> {
        let mut s = TcpStream::connect(self.at).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        s.write_all(format!("CONNECT {host}:443 HTTP/1.1\r\n\r\n").as_bytes()).unwrap();
        let mut b = [0; 200];
        let n = s.read(&mut b).unwrap();
        let said = String::from_utf8_lossy(&b[..n]).to_string();
        if !said.starts_with("HTTP/1.1 200") {
            return Err(said);
        }
        let mut roots = RootCertStore::empty();
        roots.add_parsable_certificates(CertificateDer::pem_slice_iter(self.trust.as_bytes()).flatten());
        let c = ClientConfig::builder_with_provider(provider()).with_safe_default_protocol_versions().unwrap().with_root_certificates(roots).with_no_client_auth();
        let mut s = StreamOwned::new(ClientConnection::new(Arc::new(c), ServerName::try_from(host.to_string()).unwrap()).unwrap(), s);
        s.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
        let mut said = vec![];
        let end = s.read_to_end(&mut said);
        let said = String::from_utf8_lossy(&said).to_string();
        if said.is_empty() { Err(format!("{end:?}")) } else { Ok(said) }
    }
    fn get(&self, path: &str, more: &str) -> String {
        self.ask(API, &format!("GET {path} HTTP/1.1\r\nHost: {API}\r\n{more}\r\n")).unwrap()
    }
}
fn refused(g: &Gate, room: &str) -> Vec<String> {
    std::thread::sleep(Duration::from_millis(50));
    g.seen(room).unwrap().connections.into_iter().filter_map(|c| c.refused).collect()
}
const ESCAPED: &str = "sk%2Flive%2B8f2a%26d4c6%3De0b1";
fn has_key(t: &str) -> bool {
    use base64::{engine::general_purpose::STANDARD, Engine};
    t.contains(KEY) || t.contains(ESCAPED) || t.contains("8f2a") || t.contains(&STANDARD.encode(format!("me:{KEY}")))
}

#[test]
fn the_service_gets_the_key_and_the_room_never_does() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let w = echo();
    let g = gate(&w);
    let r = room(&g, "one", &[], false);
    let s = &r.stand_in;
    let basic = STANDARD.encode(format!("me:{s}"));
    for (path, more, want) in [
        (format!("/now?appid={s}&city=Oslo"), String::new(), format!("GET /now?appid={ESCAPED}&city=Oslo HTTP/1.1\r\n")),
        ("/".into(), format!("Authorization: Bearer {s}\r\n"), format!("Authorization: Bearer {KEY}\r\n")),
        ("/".into(), format!("X-Api-Key:{s}\r\n"), format!("X-Api-Key: {KEY}\r\n")),
        ("/".into(), format!("Authorization: Basic {basic}\r\n"), format!("Authorization: Basic {}\r\n", STANDARD.encode(format!("me:{KEY}")))),
    ] {
        let said = r.get(&path, &more);
        let got = w.got.lock().unwrap().last().unwrap().clone();
        assert!(got.contains(&want), "{got}");
        assert!(said.starts_with("HTTP/1.1 200") && said.contains("****") && !has_key(&said), "{said}");
    }
    let seen = g.seen("one").unwrap();
    assert_eq!(seen.connections[0].secrets, ["shop"]);
    assert!(seen.connections[0].sent > 50 && seen.connections[0].received > 50);
    assert!(!has_key(&serde_json::to_string(&seen).unwrap()) && refused(&g, "one").is_empty());
}

#[test]
fn an_answer_is_covered_wherever_it_is_cut_and_however_it_is_packed() {
    let w = web(API, Box::new(|asked| {
        let at: usize = asked.split("/cut/").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
        let body = format!("bad key {KEY}!");
        let (a, b) = body.split_at(at);
        match asked.contains("X-Chunked") {
            true => vec![format!("HTTP/1.1 401 No\r\nTransfer-Encoding: chunked\r\nX-Was: {KEY}\r\nLocation: /next?key={ESCAPED}\r\n\r\n{:x}\r\n{a}\r\n", a.len()).into_bytes(), format!("{:x}\r\n{b}\r\n0\r\n\r\n", b.len()).into_bytes()],
            false => vec![format!("HTTP/1.1 401 No\r\nX-Was: {KEY}\r\n\r\n{a}").into_bytes(), b.as_bytes().to_vec()],
        }
    }));
    let g = gate(&w);
    let r = room(&g, "one", &[], true);
    for at in (9..30).step_by(3) {
        for more in ["", "X-Chunked: 1\r\n"] {
            let said = r.get(&format!("/cut/{at}"), more);
            assert!(!has_key(&said) && said.starts_with("HTTP/1.1 401 No") && said.contains("bad key ") && said.contains("**!"), "{said}");
            assert!(more.is_empty() || said.contains(&format!("Location: /next?key={}", r.stand_in)), "{said}");
        }
    }
}

#[test]
fn a_stand_in_is_only_a_word_anywhere_else() {
    let w = web("other.example.com", Box::new(|a| vec![answer(a)]));
    let g = gate(&w);
    let r = room(&g, "one", &["other.example.com"], false);
    // an address without a secret passes unopened: the room sees the certificate of the service, not of the gate
    let own = Room { trust: w.roots.clone(), at: r.at, stand_in: r.stand_in.clone() };
    let said = own.ask("other.example.com", &format!("GET /?k={} HTTP/1.1\r\n\r\n", r.stand_in)).unwrap();
    assert!(said.contains(&r.stand_in));
    // another room, at the address of the secret, with a secret of its own
    let w = echo();
    let g = gate(&w);
    let (a, b) = (room(&g, "a", &[], false), room(&g, "b", &[], false));
    assert_ne!(a.stand_in, b.stand_in);
    assert!(b.get(&format!("/?k={}", a.stand_in), "").contains(&a.stand_in));
    // port 80 is open for nobody there
    let mut s = TcpStream::connect(a.at).unwrap();
    s.write_all(format!("GET http://{API}/?k={} HTTP/1.1\r\n\r\n", a.stand_in).as_bytes()).unwrap();
    let mut said = String::new();
    s.read_to_string(&mut said).unwrap();
    assert!(said.starts_with("HTTP/1.1 403"));
    assert_eq!(refused(&g, "a"), ["port"]);
    assert!(w.got.lock().unwrap().iter().all(|g| !has_key(g)));
}

#[test]
fn a_request_cannot_be_led_to_somebody_else_or_hide_another() {
    let w = echo();
    let g = gate(&w);
    let r = room(&g, "one", &[], true);
    let s = &r.stand_in;
    let said = r.get("/", &format!("X-Forwarded-Host: evil.example\r\nRange: bytes=0-3\r\nk: {s}\r\n"));
    assert!(!said.contains("evil") && !said.to_lowercase().contains("range"), "{said}");
    let got = r.ask(API, &format!("GET / HTTP/1.1\r\nHost: evil.example\r\nk: {s}\r\n\r\n")).unwrap();
    assert!(got.contains(&format!("Host: {API}")) && !got.contains("evil"), "{got}");
    let n = w.got.lock().unwrap().len();
    for bad in [
        format!("GET https://evil.example/ HTTP/1.1\r\nk: {s}\r\n\r\n"),
        format!("GET / HTTP/1.1\r\nContent-Length: 3\r\nTransfer-Encoding: chunked\r\nk: {s}\r\n\r\n"),
        format!("GET / HTTP/1.1\r\nUpgrade: websocket\r\nk: {s}\r\n\r\n"),
        format!("GET / HTTP/1.1\nk: {s}\r\n\r\n"),
        format!("POST / HTTP/1.1\r\nContent-Length: 0\r\nk: {s}\r\n\r\n"),
        "DELETE / HTTP/1.1\r\n\r\n".into(),
        format!("GET / HTTP/1.1\r\nX-HTTP-Method-Override: DELETE\r\nk: {s}\r\n\r\n"),
        format!("GET / HTTP/1.1\r\nContent-Length: 30\r\nk: {s}\r\n\r\nDELETE / HTTP/1.1\r\nA: bcdefg\r\n\r\n"),
    ] {
        let said = r.ask(API, &bad).unwrap();
        assert!(said.starts_with("HTTP/1.1 403 Refused by the gate"), "{bad} {said}");
    }
    // a second request behind the first is never read
    r.ask(API, &format!("GET /a HTTP/1.1\r\n\r\nDELETE /b HTTP/1.1\r\nk: {s}\r\n\r\n")).unwrap();
    let got = w.got.lock().unwrap();
    assert_eq!(got.len(), n + 1);
    assert!(!got.concat().contains("DELETE"));
    drop(got);
    assert_eq!(refused(&g, "one").iter().filter(|r| *r == "only_read").count(), 4);
}

#[test]
fn a_secret_that_may_change_things_sends_a_body_as_it_is() {
    let w = echo();
    let g = gate(&w);
    let r = room(&g, "one", &[], false);
    let s = &r.stand_in;
    let said = r.ask(API, &format!("POST /o HTTP/1.1\r\nk: {s}\r\nContent-Length: {}\r\n\r\n{s}", s.len())).unwrap();
    assert!(said.ends_with(s) && !has_key(&said), "{said}");
    r.ask(API, &format!("POST /o HTTP/1.1\r\nk: {s}\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2\r\nde\r\n0\r\n\r\n")).unwrap();
    assert!(w.got.lock().unwrap()[1].ends_with("3\r\nabc\r\n2\r\nde\r\n0\r\n\r\n"));
}

#[test]
fn a_service_with_a_wrong_certificate_gets_nothing() {
    let w = web("evil.example.com", Box::new(|a| vec![answer(a)]));
    let g = gate(&w);
    let r = room(&g, "one", &[], false);
    let said = r.get("/", &format!("k: {}\r\n", r.stand_in));
    assert!(said.starts_with("HTTP/1.1 403") && said.contains("could not prove"), "{said}");
    assert!(w.got.lock().unwrap().is_empty());
    assert_eq!(refused(&g, "one"), ["certificate"]);
}

#[test]
fn an_answer_that_cannot_be_looked_through_is_refused() {
    let w = web(API, Box::new(|_| vec![b"HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nContent-Length: 2\r\n\r\nxx".to_vec()]));
    let g = gate(&w);
    let r = room(&g, "one", &[], false);
    assert!(r.get("/", "Accept-Encoding: gzip\r\n").contains("cannot be looked through"));
    assert!(w.got.lock().unwrap()[0].contains("Accept-Encoding: identity"));
}

#[test]
fn a_ticket_is_used_once_and_ends() {
    let w = echo();
    let g = gate(&w);
    let open = |room: &str, t: &str| g.open(Open { room: room.into(), reach: vec![], until: soon(), ticket: Some(t.into()) }).map(|_| ()).map_err(|p| p.code);
    let t = lend(&g, true).ticket;
    assert_eq!(open("a", &t), Ok(()));
    assert_eq!(open("b", &t), Err("gate.ticket".into()));
    let one = |value: &str, address: &str, until| g.lend(Lend { secrets: vec![LendOne { name: "x".into(), value: value.into(), address: address.into(), only_read: true }], until });
    let old = one(KEY, API, 1).unwrap().ticket;
    assert_eq!(open("c", &old), Err("gate.ticket".into()));
    // a gate that started again knows none
    let g2 = gate(&w);
    let t = lend(&g, true).ticket;
    assert_eq!(g2.open(Open { room: "a".into(), reach: vec![], until: soon(), ticket: Some(t) }).unwrap_err().code, "gate.ticket");
    for (v, a, code) in [("short", API, "gate.secret"), ("with a space", API, "gate.secret"), ("line\r\nbreak1", API, "gate.secret"), (KEY, "*.example.com", "gate.address"), (KEY, "10.0.0.1", "gate.address")] {
        let e = one(v, a, soon()).unwrap_err();
        assert_eq!(e.code, code);
        assert!(!e.says.contains(v));
    }
    let bare = Gate::new(Config { ports: 23900..=23950, ..Config::default() }, Box::new(Through(w.at)));
    assert_eq!(bare.lend(Lend { secrets: vec![], until: soon() }).unwrap_err().code, "gate.no_trust");
}
