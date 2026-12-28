// SPDX-License-Identifier: Apache-2.0
//! Which names a room may call, and which addresses nobody may.
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// `api.example.com`, or `*.example.org` for every name below it. No number, no path, no port.
#[derive(Debug, Clone, PartialEq)]
pub struct Name {
    name: String,
    below: bool,
}
impl Name {
    pub fn parse(text: &str) -> Option<Name> {
        let (below, name) = match text.strip_prefix("*.") {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        is_name(name).then(|| Name { name: name.to_ascii_lowercase(), below })
    }
    /// `host` is in lower case.
    pub fn covers(&self, host: &str) -> bool {
        if self.below {
            host.strip_suffix(&self.name).is_some_and(|h| h.len() > 1 && h.ends_with('.'))
        } else {
            host == self.name
        }
    }
}

/// A name of the public internet in its plain form: at least two parts, and the last is no number, or it could be read as an address.
fn is_name(n: &str) -> bool {
    let parts: Vec<&str> = n.split('.').collect();
    let part = |p: &&str| (1..=63).contains(&p.len()) && !p.starts_with('-') && !p.ends_with('-') && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    n.len() <= 253 && parts.len() >= 2 && parts.iter().all(part) && parts.last().is_some_and(|l| l.as_bytes()[0].is_ascii_alphabetic())
}

/// Is this an address of the public internet? What is not known to be one is not.
pub fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => public4(a),
        IpAddr::V6(a) => match a.to_ipv4_mapped() {
            Some(a) => public4(a),
            None => public6(a),
        },
    }
}
fn public4(a: Ipv4Addr) -> bool {
    let [w, x, y, _] = a.octets();
    !matches!(
        (w, x, y),
        (0 | 10 | 127, ..)
            | (100, 64..=127, _)
            | (169, 254, _)
            | (172, 16..=31, _)
            | (192, 0, 0 | 2)
            | (192, 88, 99)
            | (192, 168, _)
            | (198, 18 | 19, _)
            | (198, 51, 100)
            | (203, 0, 113)
            | (224.., ..)
    )
}
fn public6(a: Ipv6Addr) -> bool {
    let s = a.segments();
    // what is given out for the internet, without the parts for tunnels (they carry an address of the older kind) and for examples
    s[0] & 0xe000 == 0x2000 && !(s[0] == 0x2001 && s[1] < 0x200) && !(s[0] == 0x2001 && s[1] == 0xdb8) && s[0] != 0x2002 && !(s[0] == 0x3fff && s[1] < 0x1000)
}
