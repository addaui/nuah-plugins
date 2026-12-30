// SPDX-License-Identifier: Apache-2.0
//! One run from its place in the line to its end.
use super::*;

/// How a run ended. `why` is kept; `said` goes to the sender alone.
#[derive(Default)]
pub(crate) struct End {
    state: &'static str,
    reason: Option<String>,
    why: Option<String>,
    said: Option<String>,
    set: Map<String, Value>,
    files: Vec<(String, Vec<u8>)>,
}
impl End {
    fn new(state: &'static str, reason: &str, why: &str) -> End {
        End { state, reason: Some(reason.into()), why: Some(why.into()), ..Default::default() }
    }
    pub fn stopped() -> End {
        End::new("stopped", "stopped", "It was stopped")
    }
    fn refused(e: Error) -> End {
        // what went wrong inside is for the log of the service
        let says = if e.category == Category::Internal { "Something in the service did not work" } else { &e.message };
        End::new("failed", e.reason.as_deref().unwrap_or("code_runs.failed"), says)
    }
    fn with(mut self, k: &str, v: Value) -> End {
        self.set.insert(k.into(), v);
        self
    }
}

/// When what happened, in milliseconds since 1970. `code` is what the room says: when its code began, and when that was over.
#[derive(Default)]
pub(crate) struct Marks {
    asked: i64,
    begun: Option<i64>,
    up: Option<i64>,
    shut: Option<i64>,
    code: Option<(i64, i64)>,
    /// It had secrets.
    lent: bool,
}
impl Marks {
    /// Where the time went: in the line, until the code began (packages, the room, the language), in the code, and until its room was gone and what it left was kept.
    fn times(&self, now: i64) -> Option<Value> {
        let begun = self.begun?;
        let part = |from: i64, to: i64| (to - from).max(0);
        let wait = part(self.asked, begun);
        let Some(up) = self.up else { return Some(json!({"wait": wait, "load": part(begun, now), "run": 0, "reply": 0})) };
        let up = up.max(begun);
        let shut = self.shut.unwrap_or(now).max(up);
        // a room says what it likes; it cannot have begun before it was asked for, nor go on after its end
        let (from, to) = self.code.map_or((up, shut), |(a, b)| (a.clamp(begun, shut), b.clamp(begun, shut)));
        let to = to.max(from);
        Some(json!({"wait": wait, "load": part(begun, from), "run": part(from, to), "reply": part(to, now)}))
    }
}

/// The certificates a room takes when it has secrets.
const TRUST: &str = "certificates.pem";

/// The longest a place in the line is held: fetching packages, the run itself and some time around it.
pub(crate) fn longest(limits: &Value) -> i64 {
    limits["ms"].as_i64().unwrap_or(0) + 3_600_000 + 120_000
}

/// Which secrets it used, where, and how often it was refused there. Null when nobody may say it.
fn used(cx: &Outbound, room: &str) -> Value {
    let Ok(seen) = cx.import("went", "egress.seen", json!({"for": room})) else { return Value::Null };
    let mut all: BTreeMap<(String, String, String), u64> = BTreeMap::new();
    for c in seen["connections"].as_array().into_iter().flatten() {
        for s in c["secrets"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            let host = text(c, "address").split(':').next().unwrap_or("").to_string();
            *all.entry((s.to_string(), host, text(c, "refused").to_string())).or_default() += 1;
        }
    }
    let one = |((name, address, refused), times): (_, _)| {
        let refused: String = refused;
        let mut o = json!({"name": name, "address": address, "times": times});
        if !refused.is_empty() {
            o["refused"] = json!(refused);
        }
        o
    };
    all.into_iter().map(one).collect()
}

/// Leave nothing of a room.
pub(crate) fn clear(cx: &Outbound, room: &str, started: bool, way: bool) {
    let all = [("walls.remove", json!({"room": room}), started), ("egress.close", json!({"for": room}), way)];
    for (op, input, _) in all.into_iter().filter(|a| a.2) {
        if let Err(e) = cx.call_as_self(op, input) {
            // the next tidying tries again
            cx.log(Level::Warn, "code_runs.left_behind", json!({"room": room, "op": op, "reason": e.reason}));
        }
    }
}

pub(crate) fn work(cx: &Outbound, one: &One, run: &str) {
    let room = format!("{ROOM}{run}");
    let (mut started, mut way) = (false, false);
    let mut marks = Marks { asked: cx.now(), ..Default::default() };
    let mut done = go(cx, one, run, &room, &mut started, &mut way, &mut marks);
    if marks.lent {
        done = done.with("secrets", used(cx, &room));
    }
    clear(cx, &room, started, way);
    end(cx, one, run, done, &marks);
    if let Err(e) = cx.call_as_self("limits.give_back", json!({"for": run})) {
        cx.log(Level::Warn, "code_runs.place_kept", json!({"run": run, "reason": e.reason}));
    }
}

/// Write down how it ended, once: the first who knows says it.
pub(crate) fn end(cx: &Outbound, one: &One, run: &str, e: End, marks: &Marks) {
    let (log, stamps, cut) = {
        let mut n = hold(&one.0);
        if std::mem::replace(&mut n.ending, true) {
            return;
        }
        n.job = None;
        (n.log.clone(), n.since.map(|_| n.stamps.clone()), n.cut)
    };
    let write = || -> Result<()> {
        let mut files = vec![];
        for (at, (name, bytes)) in e.files.iter().enumerate() {
            for (index, piece) in bytes.chunks(PIECE).enumerate() {
                cx.call_as_self("code_runs.piece", json!({"run": run, "file": at, "index": index, "data": STANDARD.encode(piece)}))?;
            }
            files.push(json!({"name": name, "type": kind(name, bytes), "size": bytes.len(), "pieces": bytes.len().div_ceil(PIECE)}));
        }
        let mut set = e.set.clone();
        for (k, v) in [("state", json!(e.state)), ("log", json!(log)), ("stamps", json!(stamps)), ("cut", json!(cut)), ("files", json!(files)), ("reason", json!(e.reason)), ("why", json!(e.why)), ("times", json!(marks.times(cx.now())))] {
            if !v.is_null() {
                set.insert(k.into(), v);
            }
        }
        cx.call_as_self("code_runs.note", json!({"run": run, "set": set})).map(|_| ())
    };
    let written = write();
    let mut n = hold(&one.0);
    n.over = Some(Instant::now());
    n.said = e.said;
    n.state = e.state.into();
    if let Err(e) = written {
        cx.log(Level::Error, "code_runs.not_written", json!({"run": run, "reason": e.reason}));
        (n.state, n.said) = ("unknown".into(), Some("How it ended could not be written down".into()));
    }
    drop(n);
    one.1.notify_all();
}

/// What a file is, judged by its bytes; the name only tells kinds of text apart.
fn kind(name: &str, b: &[u8]) -> &'static str {
    let starts: [(&[u8], &str); 7] = [
        (b"\x89PNG\r\n", "image/png"),
        (b"\xff\xd8\xff", "image/jpeg"),
        (b"GIF8", "image/gif"),
        (b"%PDF-", "application/pdf"),
        (b"PK\x03\x04", "application/zip"),
        (b"\x1f\x8b", "application/gzip"),
        (b"SQLite format 3", "application/vnd.sqlite3"),
    ];
    if let Some(k) = starts.iter().find(|s| b.starts_with(s.0)) {
        return k.1;
    }
    if b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        return "image/webp";
    }
    if std::str::from_utf8(b).is_err() || b.contains(&0) {
        return "application/octet-stream";
    }
    match name.rsplit('.').next() {
        Some("csv") => "text/csv",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("html") => "text/html",
        Some("md") => "text/markdown",
        _ => "text/plain",
    }
}

fn go(cx: &Outbound, one: &One, run: &str, room: &str, started: &mut bool, way: &mut bool, marks: &mut Marks) -> End {
    let note = |set: Value| cx.call_as_self("code_runs.note", json!({"run": run, "set": set}));
    let halted = || {
        if hold(&one.0).stop {
            return Some(End::stopped());
        }
        cx.is_stopping().then(|| End::new("stopped", "stopping", "The service was stopped"))
    };
    let Some(job) = hold(&one.0).job.clone() else { return End::stopped() };
    let limits = &job["limits"];
    loop {
        if let Some(e) = halted() {
            return e;
        }
        let line = match cx.call_as_self("limits.take", json!({"for": run, "who": job["who"], "ms": longest(limits)})) {
            Ok(l) => l,
            Err(e) => return End::refused(e),
        };
        if line["go"] == true {
            break;
        }
        let mut n = hold(&one.0);
        n.place = line["place"].as_u64();
        drop(one.1.wait_timeout(n, Duration::from_millis(200)));
    }
    marks.begun = Some(cx.now());
    if let Err(e) = note(json!({"state": "working", "since": marks.begun})) {
        return End::refused(e);
    }
    {
        let mut n = hold(&one.0);
        if !n.ending {
            (n.state, n.since) = ("working".into(), marks.begun);
        }
    }
    let mut versions = json!({});
    let (mut set, mut list) = (None, None);
    let wants = if job["list"].is_string() { Some("list") } else { job["packages"].as_array().filter(|p| !p.is_empty()).map(|_| "packages") };
    if let Some(what) = wants {
        match cx.call_as_self("packages.ready", json!({"runtime": job["runtime"], what: job[what]})) {
            Ok(p) => (set, versions, list) = (Some(p["set"].clone()), p["versions"].clone(), Some(p["list"].clone())),
            Err(e) => return End::refused(e),
        }
    }
    let ended = in_room(cx, one, &job, room, set, started, way, marks, &note, &halted);
    let ended = ended.with("versions", versions);
    match list {
        Some(l) => ended.with("list", l),
        None => ended,
    }
}

#[allow(clippy::too_many_arguments)]
fn in_room(cx: &Outbound, one: &One, job: &Value, room: &str, set: Option<Value>, started: &mut bool, way: &mut bool, marks: &mut Marks, note: &dyn Fn(Value) -> Result<Value>, halted: &dyn Fn() -> Option<End>) -> End {
    let limits = &job["limits"];
    let mut order = json!({"room": room, "command": job["command"], "files": job["files"], "env": job["env"], "limits": limits, "results": ["result.json", "result.bin"]});
    if let Some(s) = set {
        order["packages"] = s;
    }
    let ticket = &job["ticket"];
    if job["reach"].as_array().is_some_and(|r| !r.is_empty()) || ticket.is_string() {
        let until = cx.now() + limits["ms"].as_i64().unwrap_or(0) + 60_000;
        let mut ask = json!({"for": room, "reach": job["reach"], "until": until});
        if ticket.is_string() {
            ask["ticket"] = ticket.clone();
        }
        match cx.call_as_self("egress.open", ask) {
            Ok(w) => {
                (order["way_out"], *way) = (json!({"host": w["host"], "port": w["port"]}), true);
                // at the address of a secret the room meets the gate, so it takes the gate's certificate beside those of the web
                if let (Some(t), Some(files)) = (w["trust"].as_str(), order["files"].as_array_mut()) {
                    marks.lent = true;
                    files.push(json!({"name": TRUST, "data": STANDARD.encode(t)}));
                    let at = json!(format!("~/{TRUST}"));
                    let names = ["SSL_CERT_FILE", "REQUESTS_CA_BUNDLE", "CURL_CA_BUNDLE", "NODE_EXTRA_CA_CERTS"];
                    order["env"].as_array_mut().into_iter().for_each(|e| e.extend(names.map(|n| json!([n, at]))));
                }
            }
            Err(e) => return End::refused(e),
        }
    }
    // asked before it is written that the room begins: when nobody answers here, nothing ran for certain
    if let Err(e) = cx.call_as_self("walls.rooms", json!({})) {
        return End::refused(e);
    }
    {
        let mut n = hold(&one.0);
        if n.stop || n.ending {
            return End::stopped();
        }
        n.room = true;
        n.job = None;
    }
    if let Some(e) = halted() {
        return e;
    }
    if let Err(e) = note(json!({"began": true})) {
        return End::refused(e);
    }
    *started = true;
    let nobody_knows = |e: Error| End::new("unknown", e.reason.as_deref().unwrap_or("code_runs.failed"), "The program that runs code did not answer any more. It is not known how far the code came, and it is not run again");
    let gone = |e: &Error| ["walls.no_answer", "walls.room_lost", "walls.room_missing"].contains(&e.reason.as_deref().unwrap_or(""));
    if let Err(e) = cx.call_as_self("walls.start", order) {
        return if gone(&e) { nobody_knows(e) } else { End::refused(e) };
    }
    marks.up = Some(cx.now());
    let (mut from, mut asked) = (json!(0), false);
    let ended = loop {
        let halt = halted();
        if halt.is_some() && !std::mem::replace(&mut asked, true) {
            if let Err(e) = cx.call_as_self("walls.stop", json!({"room": room})) {
                return nobody_knows(e);
            }
        }
        let now = match cx.call_as_self("walls.follow", json!({"room": room, "from": from, "wait_ms": 500})) {
            Ok(n) => n,
            Err(e) => return nobody_knows(e),
        };
        from = now["next"].clone();
        {
            let mut n = hold(&one.0);
            n.log += text(&now, "log");
            n.stamps.extend(now["stamps"].as_array().into_iter().flatten().cloned());
            n.cut |= now["cut"] == true;
        }
        one.1.notify_all();
        if now["ended"].is_object() {
            break now["ended"].clone();
        }
    };
    marks.shut = Some(cx.now());
    let e = match halted().filter(|_| asked) {
        Some(e) => e,
        None => came_of(cx, room, job, &ended, marks),
    };
    let e = e.with("ms", ended["ms"].clone()).with("memory_mb", ended["memory_mb"].clone());
    if ended["code"].is_i64() { e.with("code", ended["code"].clone()) } else { e }
}

/// What the code handed back. The room wrote it, so nothing in it is believed.
fn came_of(cx: &Outbound, room: &str, job: &Value, ended: &Value, marks: &mut Marks) -> End {
    let limits = &job["limits"];
    if let Some(limit) = ended["limit"].as_str() {
        let had = match limit {
            "time" => format!("{} seconds", limits["ms"].as_f64().unwrap_or(0.0) / 1000.0),
            "memory" => format!("{} MB", limits["memory_mb"]),
            "disk" => format!("{} MB", limits["disk_mb"]),
            _ => format!("{} at once", limits["processes"]),
        };
        return End::new("failed", "limit", &format!("It reached its limit of {limit}: {had}")).with("limit", json!(limit));
    }
    let got = match cx.call_as_self("walls.collect", json!({"room": room})) {
        Ok(g) => g,
        Err(e) => return End::refused(e),
    };
    let file = |name: &str| got["files"].as_array().into_iter().flatten().find(|f| f["name"] == name).and_then(|f| STANDARD.decode(text(f, "data")).ok());
    let Some(result) = file("result.json").and_then(|b| serde_json::from_slice::<Value>(&b).ok()).filter(Value::is_object) else {
        return match ended["code"].as_i64() {
            Some(0) if job["how"].is_null() => End { state: "done", ..Default::default() }.with("none", json!(true)),
            Some(c) => End::new("failed", "ended", &format!("Its program ended with {c}")),
            None => End::new("failed", "ended", "Its program was ended by a signal"),
        };
    };
    if let (Some(a), Some(b)) = (result["began"].as_i64(), result["over"].as_i64()) {
        marks.code = Some((a, b));
    }
    if result["problem"].is_object() {
        let p = &result["problem"];
        let known = ["error", "ended", "not_json", "too_big", "files", "no_main", "outside"].into_iter().find(|k| p["kind"] == *k).unwrap_or("error");
        let short = |k: &str, most: usize| text(p, k).chars().take(most).collect::<String>();
        let mut e = End::new("failed", known, &short("kept", 300));
        e.said = Some(short("says", 5000));
        return e;
    }
    let early = match job["how"].as_str() {
        Some("load") => result["loaded"] != true,
        Some(_) => result["none"] == true,
        None => false,
    };
    if early {
        return End::new("failed", "ended", "It ended itself before its main was over");
    }
    let too_big = || End::new("failed", "too_big", "What it handed back is too big");
    if result["answer"].to_string().len() > nuah_runtimes::ANSWER + 1024 {
        return too_big();
    }
    let bytes = file("result.bin").unwrap_or_default();
    let (mut files, mut at, mut names) = (vec![], 0usize, BTreeSet::new());
    for f in result["files"].as_array().into_iter().flatten() {
        let (name, size) = (text(f, "name").to_string(), f["size"].as_u64().unwrap_or(u64::MAX) as usize);
        let plain = !name.is_empty() && name.chars().count() <= 200 && !name.contains(['/', '\\']) && !name.chars().any(char::is_control) && ![".", ".."].contains(&name.as_str());
        let Some(end) = at.checked_add(size).filter(|e| *e <= bytes.len()) else { return too_big() };
        if !plain || !names.insert(name.clone()) || files.len() >= nuah_runtimes::COUNT {
            return End::new("failed", "files", "A file it handed back has a name that is not possible, or there are too many");
        }
        files.push((name, bytes[at..end].to_vec()));
        at = end;
    }
    let mut e = End { state: "done", files, ..Default::default() };
    if ended["code"] != 0 {
        e = End::new("failed", "ended", "Its program did not end well");
    }
    if job["how"] == "load" { e } else if result["none"] == true { e.with("none", json!(true)) } else { e.with("answer", result["answer"].clone()) }
}
