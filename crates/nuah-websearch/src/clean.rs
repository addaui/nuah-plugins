// SPDX-License-Identifier: Apache-2.0
//! What may leave (a question without a secret in it) and what may come in (plain words and web addresses).
use crate::text;
use serde_json::{json, Value};

pub const TITLE: usize = 200;
pub const SNIPPET: usize = 400;
const ADDRESS: usize = 2000;

/// Whether a question looks like it holds a key, a password or a token. Only shapes that are certainly secrets are refused, so an ordinary
/// question is never stopped. It cannot know every secret.
pub fn looks_like_secret(q: &str) -> bool {
    let lower = q.to_ascii_lowercase();
    if lower.contains("-----begin") && lower.contains("private key") {
        return true;
    }
    if ["password=", "passwd=", "secret=", "api_key=", "apikey=", "api-key=", "access_token=", "auth_token=", "token="].iter().any(|k| lower.contains(k)) {
        return true;
    }
    // a key may stand right behind a name or a quote: key:sk-..., KEY="sk-..."
    let words: Vec<&str> = q.split(|c: char| !c.is_ascii_alphanumeric() && !"_-+/.".contains(c)).map(|w| w.trim_matches('.')).filter(|w| !w.is_empty()).collect();
    let starts = |p: &str, least: usize| words.iter().any(|w| w.len() >= least && w.to_ascii_lowercase().starts_with(p));
    let known = [("sk-", 8), ("sk_", 8), ("ghp_", 12), ("gho_", 12), ("ghu_", 12), ("github_pat_", 20), ("xoxb-", 12), ("xoxp-", 12), ("akia", 16), ("aiza", 20), ("tvly-", 12)];
    if known.iter().any(|(p, least)| starts(p, *least)) {
        return true;
    }
    // a signed token: three parts, the first always begins like this
    if words.iter().any(|w| w.starts_with("eyJ") && w.split('.').count() == 3) {
        return true;
    }
    if words.windows(2).any(|w| w[0].eq_ignore_ascii_case("bearer") && w[1].len() >= 20) {
        return true;
    }
    // a long run of letters and digits: a key rather than a word
    words.iter().any(|w| {
        let has = |f: fn(char) -> bool| w.chars().any(f);
        (32..=512).contains(&w.len()) && !w.contains('.') && has(|c| c.is_ascii_digit())
            && (has(|c| c.is_ascii_uppercase()) || w.contains(['_', '-', '/', '+']) || w.chars().all(|c| c.is_ascii_hexdigit()))
    })
}

fn decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let known = rest.find(';').filter(|e| *e <= 8).and_then(|e| {
            let c = match &rest[..e] {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                n => {
                    let n = n.strip_prefix('#')?;
                    char::from_u32(match n.strip_prefix(['x', 'X']) {
                        Some(h) => u32::from_str_radix(h, 16).ok()?,
                        None => n.parse().ok()?,
                    })?
                }
            };
            Some((c, e))
        });
        match known {
            Some((c, e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            None => out.push('&'),
        }
    }
    out.push_str(rest);
    out
}

/// Words without markup: tags are taken out, white space is folded, and characters that hide or turn text are dropped. Nothing in the
/// answer can start a tag.
pub fn plain(s: &str, most: usize) -> String {
    let s = decode(s);
    let opens = |c: char| c.is_ascii_alphabetic() || "/!?".contains(c);
    let turns = |c: char| matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}');
    let mut out = String::new();
    let mut rest = s.as_str();
    while let Some(c) = rest.chars().next() {
        let after = &rest[c.len_utf8()..];
        if c == '<' && after.starts_with(opens) {
            // one that never ends loses its bracket only
            rest = after.find('>').map_or(after, |e| &after[e + 1..]);
            continue;
        }
        rest = after;
        if turns(c) || (c.is_control() && !c.is_whitespace()) {
            continue;
        }
        // taking a tag out must not make a new one of what stood around it
        while opens(c) && out.ends_with('<') {
            out.pop();
        }
        out.push(c);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(most).collect()
}

/// The pages of a provider's answer: web addresses only, each once, at most `limit`.
pub fn items(found: &[Value], limit: usize) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    for f in found {
        if out.len() == limit {
            break;
        }
        // read by the rules browsers use, so what is checked is what would be opened
        let Ok(u) = url::Url::parse(text(f, "url").trim()) else { continue };
        let named = !u.username().is_empty() || u.password().is_some();
        if !matches!(u.scheme(), "http" | "https") || named || u.as_str().len() > ADDRESS || out.iter().any(|o| o["url"] == u.as_str()) {
            continue;
        }
        let title = Some(plain(text(f, "title"), TITLE)).filter(|t| !t.is_empty()).unwrap_or_else(|| u.host_str().unwrap_or("").to_string());
        out.push(json!({"title": title, "url": u.as_str(), "snippet": plain(text(f, "snippet"), SNIPPET)}));
    }
    out
}
