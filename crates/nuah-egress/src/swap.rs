// SPDX-License-Identifier: Apache-2.0
//! Secrets of other services. A room holds a stand-in, made for it alone. At the one address a secret is for, the gate opens the
//! connection, puts the value in the place of the stand-in, and covers the value in what comes back.
use crate::gate::Note;
use crate::http::{chunk, Body, Head};
use crate::orders::{problem, Lend, Lent, Problem, StandIn};
use base64::{engine::general_purpose::STANDARD, Engine};
use rcgen::{BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair, KeyUsagePurpose};
use rustls::pki_types::{pem::PemObject, CertificateDer, PrivatePkcs8KeyDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, ServerConfig, ServerConnection, StreamOwned};
use std::collections::HashMap;
use std::io::{Read, Result, Write};
use std::net::TcpStream;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;

/// Shorter ones could not be covered in an answer without covering half of it.
pub const SHORTEST: usize = 8;
pub const LONGEST: usize = 4096;
const SECRETS: usize = 20;

pub(crate) struct Secret {
    name: String,
    value: String,
    stand_in: String,
    host: String,
    only_read: bool,
}
/// What was lent and waits for its room.
pub(crate) struct Waiting {
    pub secrets: Vec<Secret>,
    pub until: u64,
}
fn random() -> std::result::Result<String, Problem> {
    let mut b = [0u8; 20];
    let provider = rustls::crypto::ring::default_provider();
    provider.secure_random.fill(&mut b).map_err(|_| problem("gate.failed", "No random numbers"))?;
    Ok(b.iter().map(|b| format!("{b:02x}")).collect())
}
/// One name of the public internet. A secret is for no more than that.
pub fn is_address(a: &str) -> bool {
    !a.starts_with('*') && crate::allow::Name::parse(a).is_some()
}
/// Look a loan over, and give its ticket and the stand-ins.
pub(crate) fn lend(l: Lend) -> std::result::Result<(String, Waiting, Lent), Problem> {
    if l.secrets.is_empty() || l.secrets.len() > SECRETS {
        return Err(problem("gate.secret", format!("Between 1 and {SECRETS} secrets")));
    }
    let (mut secrets, mut stand_ins) = (vec![], vec![]);
    for s in l.secrets {
        if !is_address(&s.address) {
            return Err(problem("gate.address", format!("The secret {} needs one address like api.example.com", s.name)));
        }
        if !(SHORTEST..=LONGEST).contains(&s.value.len()) || !s.value.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(problem("gate.secret", format!("The secret {} needs {SHORTEST} to {LONGEST} letters, digits and signs, without spaces", s.name)));
        }
        // one word of plain letters, so that no library writes it in another way
        let stand_in = format!("nuah{}", random()?);
        stand_ins.push(StandIn { name: s.name.clone(), stand_in: stand_in.clone() });
        secrets.push(Secret { name: s.name, value: s.value, stand_in, host: s.address.to_ascii_lowercase(), only_read: s.only_read });
    }
    let ticket = random()?;
    Ok((ticket.clone(), Waiting { secrets, until: l.until }, Lent { ticket, stand_ins }))
}

/// Whom rooms trust besides the web, and whom the gate trusts. Made new at every start, and never written down.
pub(crate) struct Trust {
    issuer: Issuer<'static, KeyPair>,
    pub bundle: String,
    client: Arc<ClientConfig>,
}
type Any = Box<dyn std::error::Error>;
impl Trust {
    /// `roots`: the certificates of the web, as PEM.
    pub fn new(roots: &str) -> std::result::Result<Trust, Any> {
        let mut p = CertificateParams::new(vec![])?;
        p.distinguished_name.push(DnType::CommonName, "nuah-gate, for one start");
        p.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
        p.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
        let key = KeyPair::generate()?;
        let own = p.self_signed(&key)?.pem();
        let mut store = RootCertStore::empty();
        store.add_parsable_certificates(CertificateDer::pem_slice_iter(roots.as_bytes()).flatten());
        if store.is_empty() {
            return Err("no certificates of the web".into());
        }
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let mut client = ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions()?.with_root_certificates(store).with_no_client_auth();
        client.alpn_protocols = vec![b"http/1.1".to_vec()];
        Ok(Trust { issuer: Issuer::new(p, key), bundle: format!("{}\n{own}", roots.trim_end()), client: Arc::new(client) })
    }
    fn face(&self, host: &str) -> std::result::Result<Arc<ServerConfig>, Any> {
        let mut p = CertificateParams::new(vec![host.to_string()])?;
        p.distinguished_name = Default::default();
        p.distinguished_name.push(DnType::CommonName, "nuah-gate");
        p.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        p.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        p.use_authority_key_identifier_extension = true;
        let key = KeyPair::generate()?;
        let cert = p.signed_by(&key, &self.issuer)?;
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let mut c = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()?
            .with_no_client_auth()
            .with_single_cert(vec![cert.der().clone()], PrivatePkcs8KeyDer::from(key.serialize_der()).into())?;
        c.alpn_protocols = vec![b"http/1.1".to_vec()];
        Ok(Arc::new(c))
    }
}

/// The secrets of one room, and the face it sees at each of their addresses.
pub(crate) struct Swap {
    trust: Arc<Trust>,
    secrets: Vec<Secret>,
    faces: HashMap<String, Arc<ServerConfig>>,
}
/// Why a request got no further, and what the room is told.
type No = (&'static str, &'static str);
const NOT_UNDERSTOOD: No = ("not_understood", "This request could not be read. An address with a secret takes plain HTTP/1.1 requests, no WebSocket");
const ONLY_READ: No = ("only_read", "This secret may only read: GET and HEAD without a body");
const BAD_CERTIFICATE: No = ("certificate", "The service could not prove who it is, so nothing was sent");
const NO_ANSWER: No = ("no_answer", "The service did not answer");
const BAD_ANSWER: No = ("not_readable", "The service answered in a way that cannot be looked through for the secret (compressed, or not HTTP/1.1)");

/// What the room sends, of which some is read already.
struct Both<'a, R> {
    from: R,
    to: &'a TcpStream,
}
impl<R: Read> Read for Both<'_, R> {
    fn read(&mut self, b: &mut [u8]) -> Result<usize> {
        self.from.read(b)
    }
}
impl<R> Write for Both<'_, R> {
    fn write(&mut self, b: &[u8]) -> Result<usize> {
        self.to.write(b)
    }
    fn flush(&mut self) -> Result<()> {
        self.to.flush()
    }
}

impl Swap {
    pub fn new(trust: Arc<Trust>, secrets: Vec<Secret>) -> std::result::Result<Swap, Problem> {
        let mut faces = HashMap::new();
        for s in &secrets {
            if !faces.contains_key(&s.host) {
                faces.insert(s.host.clone(), trust.face(&s.host).map_err(|e| problem("gate.failed", e.to_string()))?);
            }
        }
        Ok(Swap { trust, secrets, faces })
    }
    pub fn covers(&self, host: &str) -> bool {
        self.faces.contains_key(host)
    }
    pub fn hosts(&self) -> impl Iterator<Item = &String> {
        self.faces.keys()
    }

    /// One request and its answer. The room was told that its tunnel is there. Says why when it was refused.
    pub fn through(&self, host: &str, from: impl Read, room: &TcpStream, server: &TcpStream, note: &Note) -> std::result::Result<(), &'static str> {
        let face = self.faces.get(host).ok_or("not_understood")?;
        let mut sock = Both { from, to: room };
        let mut face = ServerConnection::new(face.clone()).map_err(|_| "not_understood")?;
        while face.is_handshaking() {
            // it does not take the certificates it was given, or it speaks something else
            face.complete_io(&mut sock).map_err(|_| "not_trusted")?;
        }
        let mut inside = StreamOwned::new(face, sock);
        let done = self.exchange(host, &mut inside, room, server, note);
        if let Err((_, says)) = done {
            let _ = write!(inside, "HTTP/1.1 403 Refused by the gate\r\ncontent-type: text/plain; charset=utf-8\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{says}", says.len());
        }
        inside.conn.send_close_notify();
        let _ = inside.flush();
        if done.is_err() {
            // what still comes would make the system throw the answer away
            let _ = room.shutdown(std::net::Shutdown::Write);
            let _ = room.set_read_timeout(Some(std::time::Duration::from_secs(1)));
            let _ = std::io::copy(&mut room.take(1 << 20), &mut std::io::sink());
        }
        done.map_err(|no| no.0)
    }

    fn exchange<R: Read>(&self, host: &str, inside: &mut StreamOwned<ServerConnection, Both<R>>, room: &TcpStream, server: &TcpStream, note: &Note) -> std::result::Result<(), No> {
        let head = Head::read(inside).ok_or(NOT_UNDERSTOOD)?;
        let _ = room.set_read_timeout(None);
        let (text, body, mut cover, used) = self.request(host, &head)?;
        let _ = note.secrets.set(used);

        let name = ServerName::try_from(host.to_string()).map_err(|_| NOT_UNDERSTOOD)?;
        let mut out = ClientConnection::new(self.trust.client.clone(), name).map_err(|_| NO_ANSWER)?;
        let _ = server.set_read_timeout(Some(crate::gate::PATIENCE));
        let mut sock = server;
        while out.is_handshaking() {
            out.complete_io(&mut sock).map_err(|e| match e.get_ref().and_then(|e| e.downcast_ref()) {
                Some(rustls::Error::InvalidCertificate(_)) => BAD_CERTIFICATE,
                _ => NO_ANSWER,
            })?;
        }
        let _ = server.set_read_timeout(None);
        let mut out = StreamOwned::new(out, server);
        out.write_all(text.as_bytes()).map_err(|_| NO_ANSWER)?;
        note.sent.fetch_add(text.len() as u64, Relaxed);
        if head.all("expect").any(|e| e.eq_ignore_ascii_case("100-continue")) {
            inside.write_all(b"HTTP/1.1 100 Continue\r\n\r\n").map_err(|_| NOT_UNDERSTOOD)?;
        }
        let mut gone = false;
        if body != Body::Open {
            let read = body.each(inside, &mut |b| {
                let sent = if body == Body::Chunked { chunk(&mut out, b) } else { out.write_all(b) };
                // it may have answered before it heard all of it
                gone = sent.is_err();
                note.sent.fetch_add(b.len() as u64, Relaxed);
                sent
            });
            if read.is_err() && !gone {
                return Err(NOT_UNDERSTOOD);
            }
            if body == Body::Chunked && !gone {
                let _ = chunk(&mut out, b"");
            }
        }
        let _ = out.flush();

        let answer = loop {
            let a = Head::read(&mut out).ok_or(NO_ANSWER)?;
            match status(&a).ok_or(BAD_ANSWER)? {
                101 => return Err(BAD_ANSWER),
                100..=199 => {}
                s => break (s, a),
            }
        };
        let (status, a) = answer;
        let without = head.first.starts_with("HEAD ") || matches!(status, 204 | 304);
        let mut body = a.body().ok_or(BAD_ANSWER)?;
        if !without && a.all("content-encoding").any(|e| !e.eq_ignore_ascii_case("identity")) {
            return Err(BAD_ANSWER);
        }
        let mut text = format!("{}\r\n", self.uncover(&a.first, &cover));
        for (name, line) in &a.lines {
            if !matches!(name.as_str(), "connection" | "keep-alive" | "transfer-encoding" | "trailer" | "upgrade" | "alt-svc") {
                text += &self.uncover(line, &cover);
                text += "\r\n";
            }
        }
        if body == Body::Chunked {
            text += "transfer-encoding: chunked\r\n";
        }
        text += "connection: close\r\n\r\n";
        if without {
            body = Body::Length(0);
        }
        // from here on the answer has begun: what goes wrong now cuts it off
        let broke = |_| ("cut", "");
        inside.write_all(text.as_bytes()).map_err(broke)?;
        note.received.fetch_add(text.len() as u64, Relaxed);
        let mut give = |b: &[u8]| {
            note.received.fetch_add(b.len() as u64, Relaxed);
            match (b.is_empty(), body) {
                (true, _) => Ok(()),
                (_, Body::Chunked) => chunk(inside, b),
                _ => inside.write_all(b),
            }
        };
        body.each(&mut out, &mut |b| give(&cover.push(b))).map_err(broke)?;
        give(&cover.rest()).map_err(broke)?;
        if body == Body::Chunked {
            chunk(inside, b"").map_err(broke)?;
        }
        Ok(())
    }

    /// The request as the service gets it, how long its body is, what must not come back, and the names of the secrets in it.
    fn request(&self, host: &str, head: &Head) -> std::result::Result<(String, Body, Cover, Vec<String>), No> {
        let [verb, target, "HTTP/1.1"] = head.first.split(' ').collect::<Vec<_>>()[..] else { return Err(NOT_UNDERSTOOD) };
        // only a path: a whole address in here could lead a shared front door to somebody else
        if !verb.bytes().all(|b| b.is_ascii_uppercase()) || verb.is_empty() || !target.starts_with('/') || head.all("upgrade").next().is_some() {
            return Err(NOT_UNDERSTOOD);
        }
        let body = head.body().ok_or(NOT_UNDERSTOOD)?;
        let here: Vec<&Secret> = self.secrets.iter().filter(|s| s.host == host).collect();
        let mut used = vec![];
        // known here even when this request has none: the service may remember
        let mut cover = Cover::default();
        here.iter().for_each(|s| cover.add_all(&s.value));
        let mut put = |text: &str, how: &dyn Fn(&str) -> String| {
            here.iter().fold(text.to_string(), |t, s| {
                if !t.contains(&s.stand_in) {
                    return t;
                }
                if !used.contains(&s.name) {
                    used.push(s.name.clone());
                }
                t.replace(&s.stand_in, &how(&s.value))
            })
        };
        let target = put(target, &escaped);
        let mut text = format!("{verb} {target} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nAccept-Encoding: identity\r\n");
        let mut overrides = false;
        for (name, line) in &head.lines {
            match name.as_str() {
                // a piece of an answer could hold a piece of a secret
                "range" | "if-range" | "accept-encoding" | "connection" | "keep-alive" | "te" | "trailer" | "host" | "expect" | "forwarded" | "x-real-ip" => continue,
                n if n.starts_with("proxy-") || n.starts_with("x-forwarded") || n.starts_with("x-original") || n.starts_with("x-rewrite") => continue,
                "x-http-method" | "x-http-method-override" | "x-method-override" => overrides = true,
                _ => {}
            }
            let (title, value) = line.split_at(name.len() + 1);
            let value = value.trim();
            let basic = value.get(..6).filter(|b| name == "authorization" && b.eq_ignore_ascii_case("basic ")).map(|_| value[6..].trim());
            let plain = basic.and_then(|b| STANDARD.decode(b).ok()).and_then(|b| String::from_utf8(b).ok());
            let value = match plain {
                // a name and a password go packed together
                Some(p) => {
                    let new = put(&p, &str::to_string);
                    let packed = STANDARD.encode(&new);
                    if new != p {
                        cover.add(packed.clone());
                    }
                    format!("Basic {packed}")
                }
                None => put(value, &str::to_string),
            };
            text += &format!("{title} {value}\r\n");
        }
        text += "\r\n";
        let reads = matches!(verb, "GET" | "HEAD") && matches!(body, Body::Open | Body::Length(0)) && !overrides;
        if !reads && (here.iter().all(|s| s.only_read) || here.iter().any(|s| s.only_read && used.contains(&s.name))) {
            return Err(ONLY_READ);
        }
        Ok((text, body, cover, used))
    }

    /// A line of an answer. A stand-in takes the place of a secret there, so that an address to go on with still works.
    fn uncover(&self, line: &str, cover: &Cover) -> String {
        let t = self.secrets.iter().fold(line.to_string(), |t, s| forms(&s.value).iter().fold(t, |t, f| t.replace(f, &s.stand_in)));
        cover.values.iter().fold(t, |t, v| t.replace(v, &"*".repeat(v.len())))
    }
}
fn status(a: &Head) -> Option<u16> {
    let rest = a.first.strip_prefix("HTTP/1.1 ").or(a.first.strip_prefix("HTTP/1.0 "))?;
    let s = rest.get(..3).filter(|s| s.bytes().all(|b| b.is_ascii_digit()) && matches!(rest.as_bytes().get(3), None | Some(b' ')))?;
    s.parse().ok().filter(|s| *s >= 100)
}
/// As a part of an address.
fn escaped(v: &str) -> String {
    v.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
/// The ways a service writes a value back, the longest first: as it is, in an address, in JSON, in a web page.
fn forms(v: &str) -> Vec<String> {
    let json = v.replace('\\', "\\\\").replace('"', "\\\"");
    let page = v.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let page = [page.replace('"', "&quot;").replace('\'', "&#39;"), page.replace('"', "&#34;").replace('\'', "&#x27;"), page];
    let mut all = vec![v.to_string(), escaped(v), escaped(v).replace('%', "%25"), json.replace('/', "\\/"), json];
    let lower: String = v.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02x}") }).collect();
    all.push(lower);
    all.extend(page);
    all.sort_by_key(|f| std::cmp::Reverse(f.len()));
    all.dedup();
    all
}

/// Puts `*` over every value in a stream of bytes, wherever it was cut. The length stays the same.
#[derive(Default)]
struct Cover {
    values: Vec<String>,
    held: Vec<u8>,
    hidden: Vec<bool>,
}
impl Cover {
    fn add(&mut self, v: String) {
        if !self.values.contains(&v) {
            self.values.push(v);
        }
    }
    fn add_all(&mut self, value: &str) {
        forms(value).into_iter().for_each(|f| self.add(f));
    }
    /// What is certain now. The beginning of a value waits for the rest.
    fn push(&mut self, more: &[u8]) -> Vec<u8> {
        self.held.extend(more);
        self.hidden.resize(self.held.len(), false);
        let mut wait = self.held.len();
        for v in self.values.iter().map(|v| v.as_bytes()) {
            for at in (0..self.held.len()).filter(|at| self.held[*at] == v[0]) {
                let rest = &self.held[at..];
                if rest.starts_with(v) {
                    self.hidden[at..at + v.len()].fill(true);
                } else if rest.len() < v.len() && v.starts_with(rest) {
                    wait = wait.min(at);
                    break;
                }
            }
        }
        self.give(wait)
    }
    fn rest(&mut self) -> Vec<u8> {
        self.give(self.held.len())
    }
    fn give(&mut self, n: usize) -> Vec<u8> {
        self.held.drain(..n).zip(self.hidden.drain(..n)).map(|(b, h)| if h { b'*' } else { b }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_value_is_covered_wherever_it_is_cut() {
        let text = b"a key sk/live+abcabcd and sk/live+abcabcabcd, sk%2Flive%2Babcabcd and sk\\/live+abcabcd, sk/live+abcabc";
        let want = format!("a key {} and sk/live+abcabcabcd, {} and {}, sk/live+abcabc", "*".repeat(15), "*".repeat(19), "*".repeat(16));
        for a in 0..=text.len() {
            for b in a..=text.len() {
                let mut c = Cover::default();
                c.add_all("sk/live+abcabcd");
                let mut got = c.push(&text[..a]);
                got.extend(c.push(&text[a..b]));
                got.extend(c.push(&text[b..]));
                got.extend(c.rest());
                assert_eq!(got.len(), text.len());
                assert_eq!(String::from_utf8(got).unwrap(), want, "{a} {b}");
            }
        }
    }
}
