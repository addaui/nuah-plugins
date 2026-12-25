// SPDX-License-Identifier: Apache-2.0
//! One request to GitHub at a time: which address may be asked, what a refusal means, and when a token ends.

use nuah_kernel::*;
use serde_json::{json, Value};

const API: &str = "https://api.github.com";
/// A list with long texts in it is large; what is cut off cannot be read, so it is refused and said.
const MAX_ANSWER: usize = 4 << 20;
/// GitHub cuts the list of a commit's files itself, at about this size.
pub const MAX_TREE: usize = 8 << 20;

pub struct Answer {
    pub status: u16,
    pub body: Value,
    headers: Vec<(String, String)>,
    whole: bool,
    pub now: Millis,
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
}

pub fn unreachable() -> Error {
    Error::reason(Category::Internal, "github.unreachable", "GitHub could not be reached, or did not answer in time")
}
pub fn too_large() -> Error {
    Error::reason(Category::Invalid, "github.too_large", "That is too large to read here")
}
fn refused(what: &str) -> Error {
    Error::reason(Category::Invalid, "github.refused", what)
}

/// Days since 1970-01-01 of a date (Howard Hinnant's algorithm).
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// A moment as GitHub writes it, in milliseconds: `2026-12-31T23:59:59Z`, `2026-12-31 23:59:59 UTC` or `2026-12-31 23:59:59 +0300`.
pub fn moment(v: &str) -> Option<i64> {
    let v = v.trim();
    let (date, rest) = v.split_once(['T', ' '])?;
    let numbers = |s: &str, by: char| s.split(by).map(|n| n.parse::<i64>().ok()).collect::<Option<Vec<_>>>().filter(|n| n.len() == 3);
    let (d, t) = (numbers(date, '-')?, numbers(rest.get(..8)?, ':')?);
    let ahead = match rest.get(8..)?.trim() {
        "Z" | "UTC" | "" => 0,
        zone => {
            let sign = if zone.starts_with('-') { -1 } else { 1 };
            let n: i64 = zone.strip_prefix(['+', '-']).filter(|z| z.len() == 4)?.parse().ok()?;
            sign * (n / 100 * 3600 + n % 100 * 60)
        }
    };
    if !(1..=12).contains(&d[1]) || !(1..=31).contains(&d[2]) || !(0..24).contains(&t[0]) || !(0..60).contains(&t[1]) || !(0..=60).contains(&t[2]) {
        return None;
    }
    Some((days(d[0], d[1], d[2]) * 86_400 + t[0] * 3600 + t[1] * 60 + t[2] - ahead) * 1000)
}

/// A part of an address: everything that could mean something in one is encoded.
pub fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The address of a repository. Only `owner/name` passes: anything else could lead a request that carries a token somewhere else.
pub fn repo_path(repo: &str) -> Result<String> {
    let part = |p: &str| !p.is_empty() && p != "." && p != ".." && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    match repo.split_once('/') {
        Some((a, b)) if part(a) && part(b) => Ok(format!("/repos/{repo}")),
        _ => Err(refused("That is not a repository: owner/name")),
    }
}

/// The whole name of a commit: a branch or a short name can come to mean another one.
pub fn commit_name(commit: &str) -> Result<&str> {
    match [40, 64].contains(&commit.len()) && commit.bytes().all(|b| b.is_ascii_hexdigit()) {
        true => Ok(commit),
        false => Err(refused("That is not a commit: its whole name")),
    }
}

/// A file's place inside a repository: plain names, and no step up or sideways.
pub fn file_path(path: &str) -> Result<String> {
    let path = path.trim_matches('/');
    if path.is_empty() {
        return Ok(String::new());
    }
    if path.split('/').any(|p| p.is_empty() || p == "." || p == ".." || p.contains('\\')) {
        return Err(refused("That is not a file in a repository"));
    }
    Ok(path.split('/').map(enc).collect::<Vec<_>>().join("/"))
}

/// Ask GitHub for `path` with this token. An error of the network Adapter is not passed on: it could name the address.
pub fn ask(cx: &Outbound, token: &str, path: &str) -> Result<Answer> {
    ask_up_to(cx, token, path, MAX_ANSWER)
}

pub fn ask_up_to(cx: &Outbound, token: &str, path: &str, max_bytes: usize) -> Result<Answer> {
    let seconds = cx.settings()["wait_seconds"].as_u64().unwrap_or(20).max(1);
    // a renamed repository is found by a redirect: the token goes along at GitHub itself, and nowhere else
    let req = NetRequest { max_bytes, timeout_ms: seconds * 1000, ..NetRequest::get(&format!("{API}{path}")) }
        .header("Authorization", &format!("Bearer {token}"))
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("User-Agent", "nuah");
    let got = cx.net()?.fetch(&req).map_err(|_| unreachable())?;
    // what another host answered after a redirect is not GitHub's word
    if !got.url.strip_prefix(API).is_some_and(|p| p.starts_with('/')) {
        return Err(refused("GitHub sent the request to another place"));
    }
    let body = serde_json::from_slice(&got.body).unwrap_or(Value::Null);
    Ok(Answer { status: got.status, body, headers: got.headers, whole: !got.truncated, now: cx.now() })
}

impl Answer {
    pub fn good(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// When the token that asked ends, if GitHub says.
    pub fn expires(&self) -> Option<i64> {
        header(&self.headers, "github-authentication-token-expiration").and_then(moment)
    }

    /// Whether GitHub has another page. The address it names for it is not used.
    pub fn more(&self) -> bool {
        header(&self.headers, "link").is_some_and(|l| l.contains("rel=\"next\""))
    }

    /// The body, when it is one that can be used.
    pub fn read(self) -> Result<Value> {
        match () {
            _ if !self.whole => Err(too_large()),
            _ if self.body.is_null() => Err(unreachable()),
            _ => Ok(self.body),
        }
    }

    /// Seconds to wait, when GitHub asks for it. It answers 403 for that too, which says nothing against the token.
    pub fn busy(&self) -> Option<i64> {
        let number = |n: &str| header(&self.headers, n).and_then(|v| v.parse::<i64>().ok());
        let said = self.body["message"].as_str().unwrap_or("").to_lowercase().contains("rate limit");
        let limited = self.status == 429 || (self.status == 403 && (said || number("x-ratelimit-remaining") == Some(0) || number("retry-after").is_some()));
        limited.then(|| number("retry-after").or_else(|| number("x-ratelimit-reset").map(|at| at - self.now / 1000)).unwrap_or(60).clamp(1, 86_400))
    }

    /// What a refusal means. GitHub's own words are not passed on.
    pub fn failure(&self) -> Error {
        if let Some(seconds) = self.busy() {
            return Error::reason(Category::Internal, "github.busy", "GitHub asks to wait before asking again").with_params(json!({"wait_seconds": seconds}));
        }
        match self.status {
            401 => Error::reason(Category::Denied, "github.needs_key", "GitHub no longer accepts that token: connect GitHub again"),
            403 if self.body["errors"][0]["code"] == "too_large" => too_large(),
            403 => Error::reason(Category::Denied, "github.no_access", "That token may not read this at GitHub"),
            404 | 410 | 451 => Error::reason(Category::NotFound, "github.missing", "GitHub has nothing there that this token may see"),
            500.. => unreachable(),
            _ => refused("GitHub refused the request"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_is_read_in_each_way_github_writes_it() {
        assert_eq!(moment("2026-12-31 23:59:59 UTC"), Some(1_798_761_599_000));
        assert_eq!(moment("2026-12-31T23:59:59Z"), Some(1_798_761_599_000));
        assert_eq!(moment("2027-01-01 02:59:59 +0300"), Some(1_798_761_599_000));
        assert_eq!(moment("2026-12-31 18:29:59 -0530"), Some(1_798_761_599_000));
        assert_eq!(moment("1970-01-01 00:00:00 UTC"), Some(0));
        for bad in ["", "soon", "2026-13-01 00:00:00 UTC", "2026-12-31", "2026-12-31 24:00:00 UTC", "2026-12-31 10:00:00 noon", "2026-12-31 1é:00:00"] {
            assert_eq!(moment(bad), None, "{bad}");
        }
    }

    #[test]
    fn what_a_person_names_is_encoded() {
        assert_eq!(enc("a b/c"), "a%20b%2Fc");
        assert_eq!(file_path("/docs/read me.md").unwrap(), "docs/read%20me.md");
        assert_eq!(file_path("a?ref=x#y").unwrap(), "a%3Fref%3Dx%23y");
        assert_eq!(file_path("%2e%2e/user").unwrap(), "%252e%252e/user");
        assert_eq!(repo_path("acme/kit").unwrap(), "/repos/acme/kit");
    }
}
