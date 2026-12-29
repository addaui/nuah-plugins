// SPDX-License-Identifier: Apache-2.0
//! One request to GitHub at a time. Only two hosts are ever asked, and an answer that sends a request on to another address is an answer
//! and not an instruction: what goes along here opens repositories.

use base64::{engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD}, Engine};
use nuah_kernel::*;
use serde_json::{json, Value};

pub const API: &str = "https://api.github.com";
pub const SITE: &str = "https://github.com";

pub struct Answer {
    pub status: u16,
    pub body: Value,
    /// GitHub asks to wait. It answers 403 for that too, which says nothing against a right.
    pub busy: bool,
}

pub fn unreachable() -> Error {
    Error::reason(Category::Internal, "githubapp.unreachable", "GitHub could not be reached, or did not answer in time")
}
pub fn missing() -> Error {
    Error::reason(Category::NotFound, "githubapp.missing", "GitHub has nothing there that you may see")
}

/// Ask GitHub. An error of the network Adapter is not passed on: it could name what went along.
pub fn ask(cx: &Outbound, method: &str, url: &str, auth: &str, body: Option<(&str, String)>) -> Result<Answer> {
    if ![API, SITE].iter().any(|h| url.strip_prefix(h).is_some_and(|p| p.starts_with('/'))) {
        return Err(Error::internal("another host than GitHub"));
    }
    let seconds = cx.settings()["wait_seconds"].as_u64().unwrap_or(20).max(1);
    let mut req = NetRequest { method: method.into(), max_bytes: 4 << 20, timeout_ms: seconds * 1000, follow: false, ..NetRequest::get(url) }
        .header("Accept", if url.starts_with(API) { "application/vnd.github+json" } else { "application/json" })
        .header("User-Agent", "nuah");
    if url.starts_with(API) {
        req = req.header("X-GitHub-Api-Version", "2022-11-28");
    }
    if !auth.is_empty() {
        req = req.header("Authorization", auth);
    }
    if let Some((kind, words)) = body {
        req = req.header("Content-Type", kind);
        req.body = Some(words.into_bytes());
    }
    let got = cx.net()?.fetch(&req).map_err(|_| unreachable())?;
    let header = |n: &str| got.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(n)).map(|(_, v)| v.as_str());
    let body: Value = serde_json::from_slice(&got.body).unwrap_or(Value::Null);
    let limited = header("retry-after").is_some() || header("x-ratelimit-remaining") == Some("0") || body["message"].as_str().is_some_and(|m| m.to_lowercase().contains("rate limit"));
    let answer = Answer { status: got.status, busy: got.status == 429 || (got.status == 403 && limited), body };
    if got.truncated || got.status >= 500 {
        return Err(unreachable());
    }
    if answer.busy {
        return Err(Error::reason(Category::Internal, "githubapp.busy", "GitHub asks to wait before asking again"));
    }
    Ok(answer)
}

impl Answer {
    pub fn good(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

/// The address of a repository. Only `owner/name` passes: anything else could lead a request that carries a key somewhere else.
pub fn repo_path(repo: &str) -> Result<String> {
    let part = |p: &str| !p.is_empty() && p != "." && p != ".." && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    match repo.split_once('/') {
        Some((a, b)) if part(a) && part(b) => Ok(format!("{API}/repos/{repo}")),
        _ => Err(missing()),
    }
}

/// A part of an address: everything that could mean something in one is encoded.
pub fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

pub fn sha256(s: &str) -> String {
    URL_SAFE_NO_PAD.encode(ring::digest::digest(&ring::digest::SHA256, s.as_bytes()))
}

pub fn basic(client: &str, secret: &str) -> String {
    format!("Basic {}", STANDARD.encode(format!("{client}:{secret}")))
}

fn pair(pem: &str) -> Option<ring::rsa::KeyPair> {
    let body: String = pem.lines().map(str::trim).filter(|l| !l.starts_with("---")).collect();
    let der = STANDARD.decode(body).ok()?;
    // GitHub writes the older form; the newer one is taken too
    ring::rsa::KeyPair::from_der(&der).or_else(|_| ring::rsa::KeyPair::from_pkcs8(&der)).ok()
}

/// Whether a private key is one that can sign.
pub fn signs(pem: &str) -> bool {
    pair(pem).is_some()
}

/// The app's own word that it is the app, good for nine minutes.
pub fn word(client: &str, pem: &str, now: i64) -> Result<String> {
    let broken = || Error::reason(Category::Internal, "githubapp.not_set_up", "The app's key cannot be used: set GitHub up again");
    let key = pair(pem).ok_or_else(broken)?;
    let part = |v: Value| URL_SAFE_NO_PAD.encode(v.to_string());
    let words = format!("{}.{}", part(json!({"alg": "RS256", "typ": "JWT"})), part(json!({"iss": client, "iat": now / 1000 - 60, "exp": now / 1000 + 540})));
    let mut signature = vec![0; key.public().modulus_len()];
    key.sign(&ring::signature::RSA_PKCS1_SHA256, &ring::rand::SystemRandom::new(), words.as_bytes(), &mut signature).map_err(|_| broken())?;
    Ok(format!("Bearer {words}.{}", URL_SAFE_NO_PAD.encode(signature)))
}
