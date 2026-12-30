// SPDX-License-Identifier: Apache-2.0
//! A service with a certificate, which wants a key and says everything back that it was sent.
use rcgen::{BasicConstraints, CertificateParams, IsCa, Issuer, KeyPair, KeyUsagePurpose};
use rustls::pki_types::PrivatePkcs8KeyDer;
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use std::io::{BufRead, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

pub const AT: &str = "127.0.0.1:9443";
pub const KEY: &str = "shop-live-5b1e77c0aa42d9f3";
static GOT: Mutex<Vec<String>> = Mutex::new(vec![]);

/// The requests that came, whole.
pub fn got() -> Vec<String> {
    GOT.lock().unwrap().clone()
}
/// Opens it, and gives the certificates of its web.
pub fn open() -> String {
    let mut p = CertificateParams::new(vec![]).unwrap();
    p.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    p.key_usages = vec![KeyUsagePurpose::KeyCertSign];
    let key = KeyPair::generate().unwrap();
    let roots = p.self_signed(&key).unwrap().pem();
    let own = KeyPair::generate().unwrap();
    let cert = CertificateParams::new(vec!["api.shop.test".into()]).unwrap().signed_by(&own, &Issuer::new(p, key)).unwrap();
    let c = ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().unwrap().with_no_client_auth();
    let c = Arc::new(c.with_single_cert(vec![cert.der().clone()], PrivatePkcs8KeyDer::from(own.serialize_der()).into()).unwrap());
    let l = TcpListener::bind(AT).unwrap();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let c = c.clone();
            std::thread::spawn(move || {
                let mut s = StreamOwned::new(ServerConnection::new(c).unwrap(), s);
                let mut asked = String::new();
                while !asked.ends_with("\r\n\r\n") {
                    if s.read_line(&mut asked).unwrap_or(0) == 0 {
                        return;
                    }
                }
                GOT.lock().unwrap().push(asked.clone());
                let status = if asked.contains("/bad") { "401 No such key" } else { "200 OK" };
                let _ = write!(s, "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{asked}", asked.len());
                s.conn.send_close_notify();
                let _ = s.flush();
            });
        }
    });
    roots
}
