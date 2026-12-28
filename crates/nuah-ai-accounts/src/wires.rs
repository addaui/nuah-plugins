// SPDX-License-Identifier: Apache-2.0
//! The formats services speak, as a library: what is sent, and how the answer reads, whole or as it is written. A vendor names one of them.
//! Nothing here knows of accounts, people or permissions, and whatever comes back has the key taken out of it before anybody sees it.
//!
//! A question is `{model, messages, max?, tools?, thinking?, cache?}` in this plugin's own words; each format turns it into its service's.
use base64::Engine;
use nuah_kernel::*;
use serde_json::{json, Map, Value};
use std::time::{Duration, Instant};

pub mod anthropic;
pub mod gemini;
pub mod openai;

const LISTED: usize = 2000;
/// Of an answer that is read whole, and of one that is streamed: there every word comes in a wrapping of its own.
const MOST_WHOLE: usize = 8 << 20;
const MOST_STREAMED: usize = 64 << 20;
const MOST_SENT: usize = 40 << 20;
/// A long answer is written word by word, and the network knows only one limit for all of it.
const PATIENCE: u64 = 120_000;
const PATIENCE_STREAMED: u64 = 600_000;
/// The most a declared call may ask for: a few large pictures in base64, and the time it takes to make them.
pub const MOST_CALLED: usize = 72 << 20;
pub const PATIENCE_CALLED: u64 = 300_000;
/// Whoever follows hears of news this often, and is asked this often whether to go on when there is none.
const PACE: Duration = Duration::from_millis(100);
const ASK_AGAIN: Duration = Duration::from_secs(1);
/// How much of a tool call's input is shown while it is written.
const HEAD: usize = 2000;
/// Thinking that goes back to its model: more than this is not a turn's.
const MOST_PARTS: usize = 256;
const MOST_STATE: usize = 1 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wire {
    /// The chat format most services and model servers share.
    OpenAi,
    /// Anthropic's Messages.
    Anthropic,
    /// Google's generateContent.
    Gemini,
}

pub const NAMES: [&str; 3] = ["openai", "anthropic", "gemini"];

impl Wire {
    pub fn named(name: &str) -> Option<Wire> {
        match name {
            "openai" => Some(Wire::OpenAi),
            "anthropic" => Some(Wire::Anthropic),
            "gemini" => Some(Wire::Gemini),
            _ => None,
        }
    }
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn list<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v[k].as_array().map_or(&[], |a| a.as_slice())
}

/// One service, as one account reaches it.
pub struct Line<'a> {
    pub net: &'a dyn Net,
    pub wire: Wire,
    pub address: &'a str,
    pub key: Option<&'a str>,
    /// Whether the person may read what the service says of a refusal: it may name the organisation behind the key.
    pub tell: bool,
    /// What the vendor's description says of its ways: `key_in`, `max_as`, `cache_marks`, `charges`, `charge_path`, `session_header`.
    pub ways: &'a Value,
}

/// A name a service gave, short enough to keep.
fn named(v: &Value) -> Option<String> {
    v.as_str().filter(|n| !n.is_empty()).map(|n| n.chars().take(200).collect())
}

/// Hears the answer while it is written, and says whether to go on.
pub type Follower<'a> = &'a mut dyn FnMut(Value) -> bool;

fn refusal(category: Category, reason: &str, message: impl Into<String>, outcome: &str) -> Error {
    Error::new(category, reason, message).with_reason(reason).with_params(json!({"outcome": outcome}))
}

fn unreadable() -> Error {
    refusal(Category::Internal, "aiaccounts.bad_answer", "The service answered something that is not in the format this account speaks", "unknown")
}

pub(super) fn no_answer(asked: bool) -> Error {
    match asked {
        true => refusal(Category::Internal, "aiaccounts.no_answer", "The service did not answer. Whether it did the work, and charged for it, is not known", "unknown"),
        false => refusal(Category::Internal, "aiaccounts.no_answer", "The service did not answer", "no"),
    }
}

/// Scheme, host and port, each in its one spelling.
pub fn origin(url: &str) -> String {
    let (scheme, rest) = url.split_once("://").unwrap_or(("", url));
    let scheme = scheme.to_lowercase();
    let host = rest.split(['/', '?', '#']).next().unwrap_or("").to_lowercase();
    let host = host.strip_suffix(if scheme == "https" { ":443" } else { ":80" }).unwrap_or(&host);
    let (name, port) = host.rsplit_once(':').filter(|(_, p)| p.bytes().all(|b| b.is_ascii_digit())).unwrap_or((host, ""));
    format!("{scheme}://{}{}{port}", name.trim_end_matches('.'), if port.is_empty() { "" } else { ":" })
}

/// Whether an address is that place or lies in it. A name that only begins or ends the same is another place.
pub fn within(address: &str, place: &str) -> bool {
    let path = |u: &str| -> Vec<String> {
        let rest = u.split_once("://").map_or(u, |(_, r)| r);
        rest.split('/').skip(1).filter(|s| !s.is_empty()).map(str::to_lowercase).collect()
    };
    origin(address) == origin(place) && path(address).starts_with(&path(place))
}

/// Takes the key out of what a service wrote. A key that comes in two pieces is held back until it is whole.
struct Hush<'a> {
    key: Option<&'a str>,
    held: String,
}

impl<'a> Hush<'a> {
    fn new(key: Option<&'a str>) -> Self {
        Hush { key: key.filter(|k| !k.is_empty()), held: String::new() }
    }
    fn say(&mut self, piece: &str) -> String {
        self.held.push_str(piece);
        let Some(key) = self.key else { return std::mem::take(&mut self.held) };
        self.held = self.held.replace(key, "[secret]");
        let start = key.char_indices().skip(1).map(|(n, _)| n).filter(|n| self.held.ends_with(&key[..*n])).max().unwrap_or(0);
        let rest = self.held.split_off(self.held.len() - start);
        std::mem::replace(&mut self.held, rest)
    }
    fn rest(&mut self) -> String {
        std::mem::take(&mut self.held)
    }
}

fn hushed(v: &mut Value, key: &str) {
    match v {
        Value::String(s) if s.contains(key) => *s = s.replace(key, "[secret]"),
        Value::Array(a) => a.iter_mut().for_each(|v| hushed(v, key)),
        Value::Object(o) => {
            if o.keys().any(|k| k.contains(key)) {
                *o = std::mem::take(o).into_iter().map(|(k, v)| (k.replace(key, "[secret]"), v)).collect();
            }
            o.values_mut().for_each(|v| hushed(v, key));
        }
        _ => {}
    }
}

/// Why an answer ended, in the service's word.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum End {
    Done,
    /// At the most tokens it may have, or that fit the model.
    Limit,
    /// The service held the rest back.
    Filter,
}

/// What was used; what the service did not say is not known, which is not nothing.
#[derive(Debug, Default, Clone, Copy)]
pub struct Used {
    /// All that was read, what came from or went into a cache included.
    pub input: Option<u64>,
    pub output: Option<u64>,
    pub cached: Option<u64>,
    pub cache_write: Option<u64>,
}

#[derive(Debug, Default)]
pub struct Call {
    /// The service's number for it, for the pieces that follow.
    at: u64,
    id: String,
    name: String,
    input: String,
}

/// An answer, whole or as far as it has come. Each format fills it piece by piece.
#[derive(Debug, Default)]
pub struct Answer {
    text: String,
    /// The text nobody was told of yet.
    news: String,
    calls: Vec<Call>,
    /// The turn as the service gave it, by its own numbers, to go back unchanged when the model thought.
    parts: Vec<(u64, Value)>,
    used: Used,
    charged: Option<f64>,
    /// The service's own name for this work.
    id: Option<String>,
    /// Who gave the answer, when the service passes questions on to others.
    provider: Option<String>,
    /// What it would have cost outside the plan, in dollars.
    list_cost: Option<f64>,
    end: Option<End>,
    /// The kind and the words of an error the service sent instead of the rest.
    error: Option<(String, String)>,
    /// How many calls the conversation already holds, so that a name given here is new.
    before: usize,
}

impl Answer {
    fn write(&mut self, t: &str) {
        self.text.push_str(t);
        self.news.push_str(t);
    }
    fn silent(&self) -> bool {
        self.text.is_empty() && self.calls.is_empty()
    }
    fn take(&mut self, wire: Wire, v: &Value) {
        match wire {
            Wire::OpenAi => openai::take(self, v),
            Wire::Anthropic => anthropic::take(self, v),
            Wire::Gemini => gemini::take(self, v),
        }
    }
    fn thought(&self) -> bool {
        self.parts.iter().any(|(_, p)| p["thought"] == true || p.get("thoughtSignature").is_some() || ["thinking", "redacted_thinking"].contains(&text(p, "type")))
    }
    /// What the model tells of its thinking, for a person to read.
    fn thoughts(&self) -> String {
        let said = self.parts.iter().filter_map(|(_, p)| if p["thought"] == true { p["text"].as_str() } else { p["thinking"].as_str() });
        said.map(str::trim).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n")
    }
    fn told(self, wire: Wire, model: &str, cut: Option<&str>) -> Value {
        let mut out = json!({"text": self.text, "usage": {}});
        for (k, n) in [("input", self.used.input), ("output", self.used.output), ("cached", self.used.cached.filter(|n| *n > 0)), ("cache_write", self.used.cache_write.filter(|n| *n > 0))] {
            if let Some(n) = n {
                out["usage"][k] = json!(n);
            }
        }
        let thoughts = self.thoughts();
        if !thoughts.is_empty() {
            out["thoughts"] = json!(thoughts);
        }
        if !self.calls.is_empty() {
            out["tool_calls"] = self.calls.iter().map(|c| {
                let input: Option<Value> = if c.input.trim().is_empty() { Some(json!({})) } else { serde_json::from_str(&c.input).ok().filter(Value::is_object) };
                let whole = input.is_some() && cut.is_none() && !c.name.is_empty();
                let mut v = json!({"id": c.id, "name": c.name, "arguments": input.unwrap_or(json!({}))});
                // no input at all and one that has not come yet look the same
                if !whole {
                    v["invalid"] = json!(true);
                }
                v
            }).collect();
        }
        if cut.is_none() && self.thought() {
            let mut parts: Vec<Value> = self.parts.into_iter().map(|(_, p)| p).collect();
            for p in parts.iter_mut().filter(|p| p["type"] == "tool_use") {
                p["input"] = out["tool_calls"].as_array().into_iter().flatten().find(|c| c["id"] == p["id"]).map_or(json!({}), |c| c["arguments"].clone());
            }
            out["state"] = json!({"wire": NAMES[wire as usize], "model": model, "parts": parts});
        }
        if let Some(c) = self.charged {
            out["charged"] = json!(c);
        }
        if let Some(id) = self.id {
            out["request"] = json!(id);
        }
        if let Some(p) = self.provider {
            out["provider"] = json!(p);
        }
        if let Some(c) = self.list_cost {
            out["list_cost"] = json!({"amount": c, "currency": "USD"});
        }
        if let Some(why) = cut {
            out["cut"] = json!(true);
            if why != "limit" {
                out["cut_by"] = json!(why);
            }
        }
        out
    }
}

/// The thinking a message carries, when it may go back: only to the model it is of, in its format, whole, and with the same calls beside it.
fn state<'a>(m: &'a Value, wire: Wire, model: &str, called: fn(&Value) -> Option<&Value>, name: &str) -> Option<&'a [Value]> {
    let s = &m["state"];
    let parts = list(s, "parts");
    let same = parts.iter().filter_map(called).eq(list(m, "tool_calls").iter().map(|c| &c[name]));
    let small = || serde_json::to_vec(parts).is_ok_and(|b| b.len() <= MOST_STATE);
    (s["wire"] == NAMES[wire as usize] && s["model"] == model && !parts.is_empty() && parts.len() <= MOST_PARTS && same && small()).then_some(parts)
}

fn only(v: &Value, keys: &[&str]) -> Value {
    Value::Object(keys.iter().filter_map(|k| v.get(*k).map(|x| (k.to_string(), x.clone()))).collect::<Map<_, _>>())
}

/// The pieces of a message: words, and pictures with `mime` and `data`.
fn pieces(content: &Value) -> Vec<Value> {
    match content {
        Value::String(s) if !s.is_empty() => vec![json!({"type": "text", "text": s})],
        Value::Array(a) => a.iter().filter(|p| p["type"] != "text" || !text(p, "text").is_empty()).cloned().collect(),
        _ => vec![],
    }
}

/// Add to the last turn when it is of the same side: two formats want the sides to take turns.
fn turn(turns: &mut Vec<(&'static str, Vec<Value>)>, side: &'static str, blocks: Vec<Value>) {
    match turns.last_mut() {
        _ if blocks.is_empty() => {}
        Some((s, there)) if *s == side => there.extend(blocks),
        _ => turns.push((side, blocks)),
    }
}

/// What the instructions say, as one text.
fn system(q: &Value) -> String {
    list(q, "messages").iter().filter(|m| m["role"] == "system").map(|m| text(m, "content")).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n")
}

/// Where the part ends that will be sent again as it is, and whether the end of the question is worth keeping too: it is when nobody says
/// what lasts, and while the model uses tools, for then the next question of the same work begins with all of this one.
pub(crate) fn lasting(messages: &[Value]) -> (Option<usize>, bool) {
    let at = messages.iter().rposition(|m| m["lasting"] == true);
    (at, at.is_none_or(|n| messages[n..].iter().any(|m| m["role"] == "assistant")))
}

/// How hard to think, as `(way, level)`.
fn thinking(q: &Value) -> Option<(&str, &str)> {
    q["thinking"].as_str()?.split_once(':')
}

/// What the schema of a question cannot say. Nothing is sent, and nothing counted, for one that no service would take.
pub fn check(q: &Value) -> Result<()> {
    for (n, m) in list(q, "messages").iter().enumerate() {
        let bad = |why: &str| Err(Error::invalid(&format!("messages[{n}]"), why));
        let (role, content) = (text(m, "role"), &m["content"]);
        if content.is_array() && role != "user" {
            return bad("has pieces, and only a user's message may");
        }
        for p in content.as_array().into_iter().flatten() {
            if p["type"] == "text" && !p["text"].is_string() {
                return bad("has a text without words");
            }
            if p["type"] == "image" && (text(p, "data").is_empty() || !p["mime"].is_string() || !text(p, "data").bytes().all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))) {
                return bad("has a picture that is not `mime` and `data` in base64");
            }
        }
        if role == "tool" && text(m, "tool_call_id").is_empty() {
            return bad("does not say which call it answers");
        }
        if role != "assistant" && (m.get("tool_calls").is_some() || m.get("state").is_some()) {
            return bad("holds what only an assistant says");
        }
        if role != "tool" && pieces(content).is_empty() && list(m, "tool_calls").is_empty() {
            return bad("is empty");
        }
    }
    Ok(())
}

/// What was read, told as tokens, when the service was left before it said: about four letters each, and a picture like a page.
fn guess_input(q: &Value) -> u64 {
    fn letters(v: &Value) -> u64 {
        match v {
            Value::String(s) => s.chars().count() as u64,
            Value::Array(a) => a.iter().map(letters).sum(),
            Value::Object(o) if o.get("type").is_some_and(|t| t == "image") && o.contains_key("data") => 6000,
            Value::Object(o) => o.iter().map(|(k, v)| k.len() as u64 + letters(v)).sum(),
            _ => 1,
        }
    }
    (letters(&q["messages"]) + letters(&q["tools"])).div_ceil(4)
}

/// The most tokens a question and its answer can come to: `(read, written)`. A token is at least one byte, so the bytes are more than enough;
/// a service adds a little around each message and more for tools. None where nobody can tell: a picture, or an answer without an end, of a
/// model whose size is not known.
pub fn most_tokens(wire: Wire, q: &Value, context: Option<u64>) -> Option<(u64, u64)> {
    fn bytes(v: &Value, pictures: &mut u64) -> u64 {
        match v {
            Value::String(s) => s.len() as u64,
            Value::Array(a) => a.iter().map(|v| bytes(v, pictures) + 8).sum(),
            Value::Object(o) if o.get("type").is_some_and(|t| t == "image") && o.contains_key("data") => {
                *pictures += 1;
                0
            }
            Value::Object(o) => o.iter().map(|(k, v)| k.len() as u64 + 8 + bytes(v, pictures)).sum(),
            other => other.to_string().len() as u64,
        }
    }
    let mut pictures = 0;
    let sent = bytes(&q["messages"], &mut pictures) + bytes(&q["tools"], &mut pictures) + 64 * list(q, "messages").len() as u64 + 1000;
    let read = match context {
        Some(c) if pictures > 0 => c,
        Some(c) => sent.min(c),
        None if pictures > 0 => return None,
        None => sent,
    };
    let asked = q["max"].as_u64().or((wire == Wire::Anthropic).then(|| anthropic::most(q)));
    let written = match (asked, context) {
        (Some(n), Some(c)) => n.min(c),
        (n, c) => n.or(c)?,
    };
    Some((read, written))
}

/// The events of a stream as they come, one JSON for each; a line that has not ended waits.
#[derive(Default)]
struct Lines(Vec<u8>);
impl Lines {
    fn feed(&mut self, chunk: &[u8]) -> Vec<String> {
        self.0.extend_from_slice(chunk);
        let Some(last) = self.0.iter().rposition(|b| *b == b'\n') else { return vec![] };
        let rest = self.0.split_off(last + 1);
        let whole = std::mem::replace(&mut self.0, rest);
        String::from_utf8_lossy(&whole).lines().filter_map(|l| l.trim().strip_prefix("data:")).map(|d| d.trim().to_string()).filter(|d| !d.is_empty()).collect()
    }
}

/// What a follower was told of the call that is being written.
#[derive(Default)]
struct Written(usize, String, usize);
impl Written {
    fn news(&mut self, calls: &[Call]) -> Option<Value> {
        let c = calls.last().filter(|c| !c.name.is_empty())?;
        let size = c.input.len();
        let same = self.0 == calls.len() && self.1 == c.name;
        // the start names what the call is about; after that only its growth is news
        if same && (size == self.2 || (self.2 >= HEAD && size < self.2 + (self.2 / 5).max(HEAD))) {
            return None;
        }
        *self = Written(calls.len(), c.name.clone(), size);
        Some(json!({"name": c.name, "input": c.input.chars().take(HEAD).collect::<String>(), "bytes": size}))
    }
}

impl Line<'_> {
    fn request(&self, path: &str, body: Option<&Value>) -> NetRequest {
        let mut req = NetRequest::get(&format!("{}/{path}", self.base()));
        if let Some(b) = body {
            req.method = "POST".into();
            req.body = Some(b.to_string().into_bytes());
            req = req.header("content-type", "application/json");
            // a redirect is an answer: the words stay at the address they were meant for
            req.follow = false;
        }
        if self.wire == Wire::Anthropic {
            req = req.header("anthropic-version", anthropic::VERSION);
        }
        if let Some(k) = self.key {
            req = match self.ways["key_in"].as_str().unwrap_or(if self.wire == Wire::Gemini { "x-goog-api-key" } else { "authorization" }) {
                "authorization" => req.header("authorization", &format!("Bearer {k}")),
                own => req.header(own, k),
            };
        }
        req.timeout_ms = if body.is_some() { PATIENCE } else { 30_000 };
        req.max_bytes = MOST_WHOLE;
        req
    }

    /// Where the paths start. Services that speak Anthropic's format write their address with and without its `/v1`.
    fn base(&self) -> String {
        let a = self.address.trim_end_matches('/');
        if self.wire == Wire::Anthropic && !a.ends_with("/v1") { format!("{a}/v1") } else { a.to_string() }
    }

    /// What the chat format calls the end of an answer here. OpenAI's own newer models know only the new name; others that speak the format
    /// often know only the old one.
    fn max_as(&self) -> &str {
        self.ways["max_as"].as_str().unwrap_or(if origin(self.address) == "https://api.openai.com" { "max_completion_tokens" } else { "max_tokens" })
    }

    fn hush(&self, said: &[u8]) -> Option<Value> {
        let mut v: Value = serde_json::from_slice(said).ok()?;
        if let Some(k) = self.key.filter(|k| !k.is_empty()) {
            hushed(&mut v, k);
        }
        Some(v)
    }

    /// An answer that came from where it was asked and is no refusal, or why not.
    fn accept(&self, req: &NetRequest, r: &NetResponse) -> Result<()> {
        if origin(&r.url) != origin(&req.url) || (300..400).contains(&r.status) {
            return Err(refusal(Category::Invalid, "aiaccounts.moved", "The service sent the request on to another address. Give that address if you trust it", "no"));
        }
        if (200..300).contains(&r.status) {
            return Ok(());
        }
        let v = self.hush(&r.body);
        // Google calls a wrong key a bad request
        let status = if r.status == 400 && v.as_ref().is_some_and(|v| list(&v["error"], "details").iter().any(|d| d["reason"] == "API_KEY_INVALID")) { 401 } else { r.status };
        let (category, reason, what) = match status {
            401 => (Category::Invalid, "aiaccounts.key_refused", "The service did not accept the key"),
            403 => (Category::Invalid, "aiaccounts.not_covered", "The service knows the key, but it does not cover this use"),
            404 | 405 | 410 => (Category::Invalid, "aiaccounts.not_there", "The service has nothing at that address, or no such model"),
            402 | 429 => (Category::Internal, "aiaccounts.busy", "The service takes no more for now: too many requests, or no credit left"),
            400..=499 => (Category::Invalid, "aiaccounts.refused", "The service refused the request"),
            _ => (Category::Internal, "aiaccounts.failed", "The service failed"),
        };
        let more = v.as_ref().and_then(|v| [&v["error"]["message"], &v["error"], &v["message"], &v["detail"]].into_iter().find_map(|m| m.as_str()));
        // a service that fails may have worked first
        let outcome = if req.body.is_some() && (r.status >= 500 || r.status == 408) { "unknown" } else { "no" };
        Err(refusal(category, reason, self.said(what, more), outcome).with_params(json!({"status": r.status, "outcome": outcome})))
    }

    fn said(&self, what: &str, more: Option<&str>) -> String {
        more.filter(|_| self.tell).map_or(what.to_string(), |m| format!("{what}: {}", m.chars().take(300).collect::<String>()))
    }

    fn get(&self, path: &str) -> Result<Value> {
        self.get_within(path, 30_000)
    }
    fn get_within(&self, path: &str, ms: u64) -> Result<Value> {
        let mut req = self.request(path, None);
        req.timeout_ms = ms;
        let r = self.net.fetch(&req).map_err(|_| no_answer(false))?;
        self.accept(&req, &r)?;
        self.hush(&r.body).filter(|_| !r.truncated).ok_or_else(unreadable)
    }

    /// The models the service offers: `{model, name?, context?, price?, vision?, expires?}`, the price for a million tokens. What it does not
    /// say is left out.
    pub fn models(&self) -> Result<Vec<Value>> {
        let (path, key, read): (_, _, fn(&Value) -> Option<Value>) = match self.wire {
            Wire::OpenAi => ("models", "data", openai::listed),
            Wire::Anthropic => ("models?limit=1000", "data", openai::listed),
            Wire::Gemini => ("models?pageSize=1000", "models", gemini::listed),
        };
        let v = self.get(path)?;
        let mut out: Vec<Value> = v[key].as_array().ok_or_else(unreadable)?.iter().filter_map(read).take(LISTED).collect();
        out.sort_by(|a, b| a["model"].as_str().cmp(&b["model"].as_str()));
        Ok(out)
    }

    /// A call the vendor declared: `{status, body, headers}`, also when the service refused, because only the caller knows what its refusal
    /// means. Sent once, and never on to another address.
    /// The request that opens a declared line.
    pub fn asks(&self, to: &Value) -> NetRequest {
        let mut req = self.request(text(to, "path"), None);
        if to["at"] == "server" {
            req.url = format!("{}/{}", origin(self.address), text(to, "path"));
        }
        if let Some(p) = to["protocol"].as_str() {
            req = req.header("sec-websocket-protocol", p);
        }
        req
    }

    pub fn call(&self, to: &Value, i: &Value) -> Result<Value> {
        let path = text(to, "path");
        let none = json!({});
        let mut req = self.request(path, (to["method"] == "POST").then_some(i.get("body").unwrap_or(&none)));
        if to["at"] == "server" {
            req.url = format!("{}/{path}", origin(self.address));
        }
        if req.body.as_ref().is_some_and(|b| b.len() > MOST_SENT) {
            return Err(refusal(Category::Invalid, "aiaccounts.too_large", "The question is too large to send, so nothing was sent", "no"));
        }
        req.follow = false;
        req.max_bytes = i["max_bytes"].as_u64().map_or(MOST_WHOLE, |n| n as usize).min(MOST_CALLED);
        req.timeout_ms = i["timeout_ms"].as_u64().unwrap_or(PATIENCE).min(PATIENCE_CALLED);
        let r = self.net.fetch(&req).map_err(|_| no_answer(req.body.is_some()))?;
        if origin(&r.url) != origin(&req.url) || (300..400).contains(&r.status) {
            self.accept(&req, &r)?;
        }
        let said = self.hush(&r.body).filter(|_| !r.truncated);
        let mut other = None;
        if said.is_none() && (200..300).contains(&r.status) && !r.body.is_empty() {
            let told = self.key.filter(|k| !k.is_empty()).is_some_and(|k| r.body.windows(k.len()).any(|w| w == k.as_bytes()));
            if i["raw"] != true || r.truncated || told {
                return Err(unreadable());
            }
            other = Some(base64::engine::general_purpose::STANDARD.encode(&r.body));
        }
        let mut headers = json!({});
        if let Some(wait) = r.header("retry-after") {
            let wait = self.key.filter(|k| !k.is_empty()).map_or(wait.to_string(), |k| wait.replace(k, "[secret]"));
            headers["retry-after"] = json!(wait.chars().take(100).collect::<String>());
        }
        let mut out = json!({"status": r.status, "body": said, "headers": headers});
        if let Some(data) = other {
            let mime = r.header("content-type").unwrap_or("").split(';').next().unwrap_or("").trim().to_lowercase();
            (out["mime"], out["data"]) = (json!(mime.chars().take(100).collect::<String>()), json!(data));
        }
        Ok(out)
    }

    /// One question: `{text, usage, tool_calls?, state?, thoughts?, cut?, cut_by?, charged?, request?, guess?}`. With somebody who follows, the
    /// answer is told while it is written. It is asked once: nothing here tries again.
    pub fn ask(&self, q: &Value, session: Option<&str>, follower: Option<Follower>) -> Result<Value> {
        let streamed = follower.is_some();
        let model = text(q, "model");
        let (path, body) = match self.wire {
            Wire::OpenAi => ("chat/completions".to_string(), openai::body(q, streamed, list(self.ways, "cache_marks"), self.max_as())),
            Wire::Anthropic => ("messages".to_string(), anthropic::body(q, streamed)),
            Wire::Gemini => (gemini::path(model, streamed)?, gemini::body(q)),
        };
        let mut req = self.request(&path, Some(&body));
        if req.body.as_ref().is_some_and(|b| b.len() > MOST_SENT) {
            return Err(refusal(Category::Invalid, "aiaccounts.too_large", "The question is too large to send, so nothing was sent", "no"));
        }
        if let (Some(h), Some(s)) = (self.ways["session_header"].as_str(), session) {
            req = req.header(h, s);
        }
        let mut a = Answer { before: list(q, "messages").iter().map(|m| list(m, "tool_calls").len()).sum(), ..Default::default() };
        let (whole, mut cut, named) = match follower {
            Some(f) => self.stream(req, &mut a, f)?,
            None => {
                let r = self.net.fetch(&req).map_err(|_| no_answer(true))?;
                self.accept(&req, &r)?;
                (Some(self.hush(&r.body).filter(|_| !r.truncated).ok_or_else(unreadable)?), None, r.header("x-generation-id").map(String::from))
            }
        };
        if let Some(v) = whole {
            match (self.wire, &v) {
                (Wire::OpenAi, _) => openai::whole(&mut a, &v),
                (Wire::Anthropic, _) => anthropic::whole(&mut a, &v),
                // Google may give a whole answer as the list of its pieces
                (_, Value::Array(some)) => some.iter().for_each(|v| gemini::take(&mut a, v)),
                _ => gemini::take(&mut a, &v),
            }
            a.end = a.end.or(Some(End::Done));
        }
        if named.is_some() {
            a.id = named;
        }
        if let Some(k) = self.key.filter(|k| !k.is_empty()) {
            a.text = a.text.replace(k, "[secret]");
            for c in &mut a.calls {
                c.input = c.input.replace(k, "[secret]");
            }
            a.parts.iter_mut().for_each(|(_, p)| hushed(p, k));
            a.provider = a.provider.map(|p| p.replace(k, "[secret]"));
        }
        if let Some((kind, words)) = a.error.take() {
            if a.silent() {
                let busy = ["overloaded_error", "rate_limit_error"].contains(&kind.as_str());
                let (reason, what) = if busy { ("aiaccounts.busy", "The service takes no more for now") } else { ("aiaccounts.failed", "The service failed while it answered") };
                return Err(refusal(Category::Internal, reason, self.said(what, Some(&words)), "unknown"));
            }
            cut = cut.or(Some("lost"));
        }
        let cut = cut.or(match a.end {
            Some(End::Done) => None,
            Some(End::Limit) => Some("limit"),
            Some(End::Filter) => Some("filter"),
            None => Some("lost"),
        });
        if a.silent() && cut == Some("lost") {
            return Err(no_answer(true));
        }
        let left = ["stop", "lost", "size"].iter().any(|c| cut == Some(c)) && a.end.is_none();
        if left {
            // what was counted so far is not what was used
            a.used.output = None;
        }
        let empty = a.silent() && cut.is_none();
        let letters = a.text.len() + a.thoughts().len() + a.calls.iter().map(|c| c.name.len() + c.input.len()).sum::<usize>();
        let mut out = a.told(self.wire, model, cut);
        if left && !out["charged"].is_number() {
            out["guess"] = json!({"input": guess_input(q), "output": letters.div_ceil(4).max(1)});
            self.charge(&mut out);
        }
        if empty {
            // it was paid for all the same: what it used goes along
            let mut e = refusal(Category::Internal, "aiaccounts.bad_answer", "The service answered without a word", "yes");
            e.params["answer"] = out;
            return Err(e);
        }
        Ok(out)
    }

    /// What was charged for work that was left before the service said so, where it can be asked afterwards. It needs a moment to know.
    fn charge(&self, out: &mut Value) {
        let id = text(out, "request").to_string();
        if self.ways["charge_path"].is_null() || id.is_empty() {
            return;
        }
        for wait in [0, 350, 350] {
            std::thread::sleep(Duration::from_millis(wait));
            let Some(d) = self.charged(&id) else { continue };
            out["charged"] = d["total_cost"].clone();
            if let Some(p) = named(&d["provider_name"]) {
                out["provider"] = json!(p);
            }
            for (k, of) in [("input", "tokens_prompt"), ("output", "tokens_completion")] {
                if d[of].is_u64() {
                    out["usage"][k] = d[of].clone();
                }
            }
            return;
        }
    }

    /// What the service says now of one piece of work, once it knows its `total_cost`.
    pub fn charged(&self, id: &str) -> Option<Value> {
        let path = self.ways["charge_path"].as_str()?;
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)) {
            return None;
        }
        // somebody waits for an answer that is there already
        let d = self.get_within(&format!("{path}{id}"), 5_000).ok()?["data"].take();
        d["total_cost"].as_f64().is_some_and(|c| c >= 0.0).then_some(d)
    }

    /// The answer while it is written. Also what came whole, from a service that does not stream; why it is not all; and its name in the header.
    #[allow(clippy::type_complexity)]
    fn stream(&self, mut req: NetRequest, a: &mut Answer, follower: Follower) -> Result<(Option<Value>, Option<&'static str>, Option<String>)> {
        req.timeout_ms = PATIENCE_STREAMED;
        req.max_bytes = MOST_STREAMED;
        // a service that thinks says nothing for minutes, and who follows may have stopped long ago
        req.ticks = true;
        let (mut lines, mut raw, mut events) = (Lines::default(), vec![], false);
        let (mut hush, mut written, mut last, mut stopped) = (Hush::new(self.key), Written::default(), None::<Instant>, false);
        let mut waiting = String::new();
        let got = self.net.fetch_stream(&req, &mut |chunk| {
            for d in lines.feed(chunk) {
                events = true;
                if d == "[DONE]" {
                    a.end = a.end.or(Some(End::Done));
                } else if let Some(v) = self.hush(d.as_bytes()) {
                    a.take(self.wire, &v);
                }
            }
            if !events && raw.len() < MOST_WHOLE {
                raw.extend_from_slice(chunk);
            }
            waiting.push_str(&hush.say(&std::mem::take(&mut a.news)));
            let since = last.map(|l| l.elapsed());
            if since.is_none_or(|s| s >= PACE) {
                let tool = written.news(&a.calls);
                if !waiting.is_empty() || tool.is_some() || since.is_none_or(|s| s >= ASK_AGAIN) {
                    last = Some(Instant::now());
                    let mut news = json!({"text": std::mem::take(&mut waiting)});
                    if let Some(mut t) = tool {
                        if let Some(k) = self.key.filter(|k| !k.is_empty()) {
                            // the end may be half a key
                            let mut h = Hush::new(Some(k));
                            t["input"] = json!(h.say(text(&t, "input")));
                        }
                        news["tool"] = t;
                    }
                    stopped = !follower(news);
                }
            }
            !stopped
        });
        let (cut, named) = match &got {
            Ok(r) => {
                self.accept(&req, r)?;
                (if r.truncated { Some("size") } else { None }, r.header("x-generation-id").map(String::from))
            }
            // closed before it began to answer
            Err(_) if stopped => (None, None),
            Err(_) if !events && raw.is_empty() => return Err(no_answer(true)),
            Err(_) => (a.end.is_none().then_some("lost"), None),
        };
        if stopped {
            // the last word may have come together with the wish to stop
            return Ok((None, a.end.is_none().then_some("stop"), named));
        }
        let whole = if events { None } else { Some(self.hush(&raw).filter(|_| cut.is_none()).ok_or_else(|| if got.is_ok() { unreadable() } else { no_answer(true) })?) };
        if whole.is_none() {
            waiting.push_str(&hush.say(&std::mem::take(&mut a.news)));
            waiting.push_str(&hush.rest());
            if !waiting.is_empty() {
                follower(json!({"text": waiting}));
            }
        }
        Ok((whole, cut, named))
    }
}
