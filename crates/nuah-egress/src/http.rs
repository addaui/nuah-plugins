// SPDX-License-Identifier: Apache-2.0
//! Requests and answers taken apart strictly: what two programs could read in two ways is how a second request is hidden.
use std::io::{BufRead, Error, ErrorKind, Read, Result, Write};

const HEAD: u64 = 64 * 1024;

/// The first line and the lines after it: the name in lower case, and the line as it came.
pub(crate) struct Head {
    pub first: String,
    pub lines: Vec<(String, String)>,
}
impl Head {
    pub fn read(from: &mut impl BufRead) -> Option<Head> {
        let mut from = from.take(HEAD);
        let first = line(&mut from)?;
        let mut lines = vec![];
        loop {
            let l = line(&mut from)?;
            if l.is_empty() {
                return Some(Head { first, lines });
            }
            let name = l.split_once(':')?.0.to_ascii_lowercase();
            if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b)) {
                return None;
            }
            lines.push((name, l));
        }
    }
    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> {
        self.lines.iter().filter(move |l| l.0 == name).map(|l| l.1[l.0.len() + 1..].trim())
    }
    /// How long the body is. None when that can be read in two ways.
    pub fn body(&self) -> Option<Body> {
        let (lengths, ways): (Vec<_>, Vec<_>) = (self.all("content-length").collect(), self.all("transfer-encoding").collect());
        match (&lengths[..], &ways[..]) {
            ([], []) => Some(Body::Open),
            ([l], []) if !l.is_empty() && l.bytes().all(|b| b.is_ascii_digit()) => l.parse().ok().map(Body::Length),
            ([], [w]) if w.eq_ignore_ascii_case("chunked") => Some(Body::Chunked),
            _ => None,
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Body {
    /// Nothing is said of it: a request has none, an answer goes on until its end.
    Open,
    Length(u64),
    Chunked,
}
impl Body {
    /// Hand the body on, piece by piece as it comes, without how it was packed.
    pub fn each(self, from: &mut impl BufRead, to: &mut dyn FnMut(&[u8]) -> Result<()>) -> Result<()> {
        match self {
            Body::Open => loop {
                match some(from, u64::MAX, to) {
                    Ok(0) => return Ok(()),
                    // a server that goes without a goodbye
                    Err(e) if e.kind() == ErrorKind::UnexpectedEof => return Ok(()),
                    Err(e) => return Err(e),
                    Ok(_) => {}
                }
            },
            Body::Length(n) => exactly(from, n, to),
            Body::Chunked => loop {
                let l = line(&mut from.take(1024)).ok_or_else(broken)?;
                let size = l.split(';').next().unwrap_or("").trim_end();
                if size.is_empty() || size.len() > 15 || !size.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err(broken());
                }
                let size = u64::from_str_radix(size, 16).map_err(|_| broken())?;
                if size == 0 {
                    let mut rest = from.take(HEAD);
                    while !line(&mut rest).ok_or_else(broken)?.is_empty() {}
                    return Ok(());
                }
                exactly(from, size, to)?;
                if line(&mut from.take(2)).is_none_or(|l| !l.is_empty()) {
                    return Err(broken());
                }
            },
        }
    }
}
fn exactly(from: &mut impl BufRead, mut left: u64, to: &mut dyn FnMut(&[u8]) -> Result<()>) -> Result<()> {
    while left > 0 {
        match some(from, left, to)? {
            0 => return Err(broken()),
            n => left -= n,
        }
    }
    Ok(())
}
fn some(from: &mut impl BufRead, most: u64, to: &mut dyn FnMut(&[u8]) -> Result<()>) -> Result<u64> {
    let got = from.fill_buf()?;
    let n = got.len().min(usize::try_from(most).unwrap_or(usize::MAX));
    if n > 0 {
        to(&got[..n])?;
    }
    from.consume(n);
    Ok(n as u64)
}
pub(crate) fn broken() -> Error {
    Error::new(ErrorKind::InvalidData, "not understood")
}
/// One piece of a chunked body. An empty one ends it.
pub(crate) fn chunk(to: &mut impl Write, bytes: &[u8]) -> Result<()> {
    write!(to, "{:x}\r\n", bytes.len())?;
    to.write_all(bytes)?;
    to.write_all(b"\r\n")
}
fn line(from: &mut impl BufRead) -> Option<String> {
    let mut l = vec![];
    from.read_until(b'\n', &mut l).ok()?;
    let l = String::from_utf8(l).ok()?;
    let l = l.strip_suffix("\r\n")?;
    l.bytes().all(|b| b == b'\t' || (b >= b' ' && b != 127)).then(|| l.to_string())
}
