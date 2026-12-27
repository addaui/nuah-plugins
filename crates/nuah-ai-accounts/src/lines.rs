// SPDX-License-Identifier: Apache-2.0
//! Lines that stay open: a socket the vendor declared, held by one call for as long as it lasts, while small calls beside it put messages in
//! and take messages out. Nothing of it is kept: a line lives in this process and ends with it, with its holder, or when nobody asks for it.
use super::{given, text, wires};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use nuah_kernel::*;
use parking_lot::{Condvar, Mutex};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

/// Nobody took anything out for this long: whoever wanted it is gone.
const LEFT: Duration = Duration::from_secs(25);
/// No line lasts longer.
const LONGEST: Duration = Duration::from_secs(35 * 60);
/// How long the end of a line can still be read.
const AFTER: Duration = Duration::from_secs(30);
/// How long a call waits for the line it names to be there: its holder may have started at the same time.
const BEGIN: Duration = Duration::from_secs(15);
/// The most that may wait on either side, and the largest message.
const MOST_WAITING: usize = 16 << 20;
const MOST_MESSAGE: usize = 8 << 20;
const MOST_LINES: usize = 200;
/// How long the service may still say what it cost after it was enough.
const GRACE: Duration = Duration::from_secs(2);
/// How long the line listens before it looks whether there is something to send.
const LISTEN: u64 = 15;

#[derive(Default)]
struct Inside {
    out: VecDeque<NetFrame>,
    /// Bytes waiting to be sent, and to be taken.
    waiting: (usize, usize),
    inn: VecDeque<Value>,
    open: bool,
    /// Whoever used it said it is enough.
    enough: bool,
    ended: Option<(Value, Instant)>,
}
struct Line {
    inside: Mutex<(Inside, Instant)>,
    news: Condvar,
}
/// Whose line, and its name.
type Name = (String, String);
fn lines() -> &'static Mutex<HashMap<Name, Arc<Line>>> {
    static L: OnceLock<Mutex<HashMap<Name, Arc<Line>>>> = OnceLock::new();
    L.get_or_init(Default::default)
}
fn no_line() -> Error {
    Error::reason(Category::NotFound, "aiaccounts.no_line", "This line is not open")
}
fn name(cx: &Outbound, i: &Value) -> Name {
    (cx.who().subject.clone(), text(i, "line").to_string())
}

fn frame(v: &Value) -> Result<NetFrame> {
    match (v["text"].as_str(), v["data"].as_str()) {
        (Some(t), None) => Ok(NetFrame::Text(t.into())),
        (None, Some(d)) => STANDARD.decode(d).map(NetFrame::Binary).map_err(|_| Error::invalid("messages", "holds data that is not base64")),
        _ => Err(Error::invalid("messages", "holds a message that is neither text nor data")),
    }
}
fn size(f: &NetFrame) -> usize {
    match f {
        NetFrame::Text(t) => t.len(),
        NetFrame::Binary(b) => b.len(),
    }
}

/// The address of the socket, with what the caller adds to it.
fn address(web: &str, params: &Value) -> Result<String> {
    let at = web.strip_prefix("https://").map(|r| format!("wss://{r}")).or_else(|| web.strip_prefix("http://").map(|r| format!("ws://{r}")));
    let mut at = at.ok_or_else(no_line)?;
    for (n, (k, v)) in params.as_object().into_iter().flatten().enumerate() {
        at.push(if n == 0 { '?' } else { '&' });
        for (part, s) in [("", k.as_str()), ("=", v.as_str().unwrap_or(""))] {
            at.push_str(part);
            for b in s.bytes() {
                match b {
                    b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b':' => at.push(b as char),
                    _ => at.push_str(&format!("%{b:02X}")),
                }
            }
        }
    }
    Ok(at)
}

/// Holds the line until it ends: `{opened, status, code, reason, ended, ms, last}`. `who` is whose line it is.
pub(super) fn hold(cx: &Outbound, net: &dyn Net, mut req: NetRequest, key: Option<&str>, who: &str, i: &Value) -> Result<Value> {
    req.url = address(&req.url, &i["params"])?;
    req.timeout_ms = 15_000;
    req.max_bytes = MOST_MESSAGE;
    let name = (who.to_string(), text(i, "line").to_string());
    let first: VecDeque<NetFrame> = i["first"].as_array().into_iter().flatten().map(frame).collect::<Result<_>>()?;
    let remember: Vec<&str> = i["remember"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let mut last = json!({});
    let line = Arc::new(Line { inside: Mutex::new((Inside { out: first, ..Default::default() }, Instant::now())), news: Condvar::new() });
    {
        let mut all = lines().lock();
        all.retain(|_, l| l.inside.lock().0.ended.as_ref().is_none_or(|(_, at)| at.elapsed() < AFTER));
        // one that has ended frees its name
        if all.get(&name).is_some_and(|l| l.inside.lock().0.ended.is_none()) {
            return Err(Error::reason(Category::Conflict, "aiaccounts.line_taken", "A line with this name is open already"));
        }
        if all.len() >= MOST_LINES {
            return Err(Error::reason(Category::Denied, "aiaccounts.busy", "Too many lines are open"));
        }
        all.insert(name, line.clone());
    }
    /// However the holder ends, whoever waits on the line is told.
    struct End<'a>(&'a Line, Value);
    impl Drop for End<'_> {
        fn drop(&mut self) {
            self.0.inside.lock().0.ended = Some((self.1.take(), Instant::now()));
            self.0.news.notify_all();
        }
    }
    let mut end = End(&line, json!({"opened": false, "ended": "failed"}));
    let began = Instant::now();
    let mut socket = match net.open_socket(&req).map_err(|_| wires::no_answer(false))? {
        NetOpened::Open(s) => s,
        NetOpened::Refused(r) => {
            end.1 = json!({"opened": false, "ended": "refused", "status": r.status});
            return Ok(end.1.clone());
        }
    };
    end.1 = json!({"opened": true, "ended": "failed"});
    line.inside.lock().0.open = true;
    line.news.notify_all();
    let began_open = Instant::now();
    let mut enough_at: Option<Instant> = None;
    let (why, code, reason) = loop {
        let (send, enough, left) = {
            let mut g = line.inside.lock();
            g.0.waiting.0 = 0;
            (std::mem::take(&mut g.0.out), g.0.enough, g.1.elapsed() > LEFT)
        };
        let mut broke = false;
        for f in send {
            broke = broke || socket.send(f).is_err();
        }
        // what was still to be said is said, and answered, then it is enough
        if enough || left {
            enough_at = enough_at.or(Some(Instant::now()));
        }
        let over = enough_at.is_some_and(|at| at.elapsed() > GRACE);
        if broke || over || cx.is_stopping() || began.elapsed() > LONGEST {
            break (if broke { "broken" } else if enough { "enough" } else if left { "left" } else if over { "enough" } else { "too_long" }, Value::Null, String::new());
        }
        let v = match socket.receive(LISTEN) {
            Ok(NetHeard::Quiet) => continue,
            Ok(NetHeard::Closed(code, why)) => break ("closed", json!(code), hush(&why, key)),
            Ok(NetHeard::Frame(NetFrame::Text(t))) => json!({"text": hush(&t, key)}),
            Ok(NetHeard::Frame(NetFrame::Binary(b))) => json!({"data": STANDARD.encode(b)}),
            Err(_) => break ("broken", Value::Null, String::new()),
        };
        if let Some(t) = v["text"].as_str() {
            for k in remember.iter().filter(|k| t.contains(**k)) {
                last[*k] = json!(t);
            }
        }
        let n = v["text"].as_str().or(v["data"].as_str()).map_or(0, str::len);
        let mut g = line.inside.lock();
        // nobody waits for this any more, or it is far more than anybody takes
        if enough_at.is_some() {
            continue;
        }
        if g.0.waiting.1 + n > MOST_WAITING {
            break ("too_much", Value::Null, String::new());
        }
        g.0.waiting.1 += n;
        g.0.inn.push_back(v);
        drop(g);
        line.news.notify_all();
    };
    end.1 = json!({"opened": true, "ended": why, "code": code, "reason": reason.chars().take(200).collect::<String>(), "ms": began_open.elapsed().as_millis() as u64, "last": last});
    Ok(end.1.clone())
}
fn hush(s: &str, key: Option<&str>) -> String {
    key.filter(|k| !k.is_empty()).map_or(s.to_string(), |k| s.replace(k, "[secret]"))
}

fn find(cx: &Outbound, i: &Value) -> Result<Arc<Line>> {
    let (name, until) = (name(cx, i), Instant::now() + BEGIN);
    loop {
        if let Some(l) = lines().lock().get(&name) {
            return Ok(l.clone());
        }
        if i["begin"] != true || Instant::now() > until {
            return Err(no_line());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Puts messages in, and says when it is enough. They wait until the line is open.
pub(super) fn send(cx: &Outbound, i: &Value) -> Result<Value> {
    let frames: Vec<NetFrame> = i["messages"].as_array().into_iter().flatten().map(frame).collect::<Result<_>>()?;
    let line = find(cx, i)?;
    let mut g = line.inside.lock();
    if g.0.ended.is_some() {
        return Err(no_line());
    }
    let n: usize = frames.iter().map(size).sum();
    if g.0.waiting.0 + n > MOST_WAITING {
        return Err(Error::reason(Category::Denied, "aiaccounts.busy", "More waits to be sent than the line can carry"));
    }
    g.0.waiting.0 += n;
    g.0.out.extend(frames);
    g.0.enough |= i["enough"] == true;
    Ok(json!({"sent": true}))
}

/// Takes out what came, or waits for it: `{messages, open, ended?}`. After the last message `ended` says how it ended.
pub(super) fn next(cx: &Outbound, i: &Value) -> Result<Value> {
    let line = find(cx, i)?;
    let until = Instant::now() + Duration::from_millis(i["wait_ms"].as_u64().unwrap_or(10_000).min(20_000));
    let mut g = line.inside.lock();
    g.1 = Instant::now();
    while g.0.inn.is_empty() && g.0.ended.is_none() {
        if line.news.wait_until(&mut g, until).timed_out() {
            break;
        }
    }
    g.1 = Instant::now();
    g.0.waiting.1 = 0;
    let messages: Vec<Value> = std::mem::take(&mut g.0.inn).into();
    let mut out = json!({"messages": messages, "open": g.0.open && g.0.ended.is_none()});
    if let Some((how, _)) = &g.0.ended {
        out["ended"] = how.clone();
    }
    Ok(out)
}

pub(super) fn named(i: &Value) -> bool {
    given(i, "line").is_some()
}
