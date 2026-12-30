// SPDX-License-Identifier: Apache-2.0
//! `@nuah/code-runs`: code comes in, runs once in a closed room, its answer is kept for a while and the code is deleted.
//!
//! The code is never written down here: it waits in the memory of the program until its room starts, and the record holds only its SHA-256.
//! What the sender is told may quote the code; what is kept may not. A run belongs to its record and ends with it: the plugin works on it as
//! itself and with no right of the person, so somebody who came in with a key can start one. Nothing is repeated: a run nobody can account
//! for after a restart is `unknown`.
#![recursion_limit = "256"]
mod counts;
mod manifest;
mod work;

use base64::{engine::general_purpose::STANDARD, Engine};
use nuah_kernel::*;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const RUNS: &str = "code_runs.runs";
pub const PIECES: &str = "code_runs.pieces";
pub const COUNTS: &str = "code_runs.counts";
/// What the rooms of this plugin are called, so that those of an earlier life are known.
const ROOM: &str = "run-";
const DAY: i64 = 86_400_000;
/// How long the sender can still read words that are not kept.
const TOLD: Duration = Duration::from_secs(600);
/// Bytes of a file in one piece.
const PIECE: usize = 3 << 20;
/// The limits: name, what a run gets, the most it may ask for, and what it is called.
pub(crate) const LIMITS: [(&str, u64, u64, &str); 5] = [
    ("cores", 1, 2, "processor cores"),
    ("memory_mb", 512, 2048, "MB of memory"),
    ("ms", 60_000, 600_000, "milliseconds"),
    ("disk_mb", 1024, 5120, "MB of disk"),
    ("processes", 64, 256, "processes at once"),
];

pub(crate) fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
pub(crate) fn refusal(category: Category, why: &str, says: &str) -> Error {
    Error::reason(category, &format!("code_runs.{why}"), says)
}
fn hold<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn is_over(state: &str) -> bool {
    !["waiting", "working"].contains(&state)
}

/// What is only known while a run goes on, or shortly after.
#[derive(Default)]
struct Now {
    /// Taken when its room starts: from then on the code is only there.
    job: Option<Value>,
    state: String,
    place: Option<u64>,
    /// Its room was started.
    room: bool,
    log: String,
    /// When its lines were printed, as the wall says it: `[line, milliseconds since 1970]`.
    stamps: Vec<Value>,
    /// When its turn came.
    since: Option<i64>,
    cut: bool,
    stop: bool,
    /// Somebody is writing down how it ended.
    ending: bool,
    /// Everything about the end, with words that are not kept.
    said: Option<String>,
    over: Option<Instant>,
}
#[derive(Default)]
struct One(Mutex<Now>, Condvar);
#[derive(Default)]
struct Going {
    all: Mutex<HashMap<String, Arc<One>>>,
    core: Mutex<Option<Core>>,
}
impl Going {
    fn get(&self, run: &str) -> Option<Arc<One>> {
        let mut all = hold(&self.all);
        all.retain(|_, o| hold(&o.0).over.is_none_or(|t| t.elapsed() < TOLD));
        all.get(run).cloned()
    }
    /// The state to show for a record: one that nobody works on any more did not simply go on.
    fn state(&self, d: &Doc) -> String {
        let state = text(&d.body, "state");
        if is_over(state) || hold(&self.all).contains_key(&d.id) {
            return state.into();
        }
        lost(&d.body).0.into()
    }
}
/// What became of a run whose program ended in the middle.
fn lost(body: &Value) -> (&'static str, &'static str) {
    if body["began"] == true {
        ("unknown", "The service began again while the code ran. It is not known how far it came, and it is not run again")
    } else {
        ("failed", "The service began again before the code started. Nothing ran; send it again")
    }
}

#[derive(Default)]
pub struct CodeRuns(Arc<Going>);

fn limits(asked: &Value, settings: &Value) -> Result<Value> {
    let mut out = Map::new();
    for (name, normal, most, what) in LIMITS {
        let most = settings[format!("most_{name}")].as_f64().unwrap_or(most as f64);
        let v = match asked.get(name) {
            None => settings[format!("normal_{name}")].as_f64().unwrap_or(normal as f64).min(most),
            Some(v) => v.as_f64().unwrap_or(0.0),
        };
        if v <= 0.0 || v > most {
            return Err(refusal(Category::Invalid, "limit", &format!("The limit {name} is more than 0 and at most {most} {what}")).with_params(json!({"limit": name, "most": most})));
        }
        out.insert(name.into(), if name == "cores" { json!(v) } else { json!(v.ceil() as u64) });
    }
    Ok(out.into())
}

/// The files that go in, read with the right of whoever asks.
fn inputs(cx: &Outbound, asked: &Value, taken: &BTreeSet<String>) -> Result<Vec<Value>> {
    let (mut out, mut size, mut names) = (vec![], 0, BTreeSet::new());
    for f in asked.as_array().into_iter().flatten() {
        let name = text(f, "name");
        if name.contains(['/', '\\', '\0']) || [".", ".."].contains(&name) || taken.contains(name) || nuah_runtimes::TAKEN.contains(&name) || !names.insert(name) {
            return Err(refusal(Category::Invalid, "file_name", &format!("“{name}” cannot be the name of a file here, or it is there twice")));
        }
        let mut bytes = vec![];
        let mut add = |data: &str| -> Result<()> {
            let more = STANDARD.decode(data).map_err(|_| refusal(Category::Invalid, "file", &format!("The content of “{name}” is not base64")))?;
            size += more.len();
            if size > nuah_runtimes::FILES {
                return Err(refusal(Category::Invalid, "files_too_big", &format!("The files are larger than {} MB together", nuah_runtimes::FILES >> 20)));
            }
            bytes.extend(more);
            Ok(())
        };
        match (f["file"].as_str(), f["data"].as_str()) {
            (Some(id), None) => {
                let (mut index, mut pieces) = (0, 1);
                while index < pieces {
                    let got = cx.import("files", "files.read", json!({"id": id, "index": index})).map_err(|e| match e.category {
                        Category::NotFound => refusal(Category::NotFound, "no_file", &format!("There is no file for “{name}”")),
                        _ => e,
                    })?;
                    add(text(&got, "data"))?;
                    pieces = got["pieces"].as_u64().unwrap_or(1);
                    index += 1;
                }
            }
            (None, Some(data)) => add(data)?,
            _ => return Err(refusal(Category::Invalid, "file", &format!("“{name}” needs either `file` or `data`"))),
        }
        out.push(json!({"name": name, "data": STANDARD.encode(bytes)}));
    }
    Ok(out)
}

/// Run code for whoever asks, or code that a plugin keeps for the person it names in `who`.
fn start(going: &Arc<Going>, cx: &Outbound, i: Value) -> Result<Value> {
    let kept = i.get("how").is_some();
    let who = if kept { text(&i, "who").to_string() } else { cx.who().subject.clone() };
    let through = if kept { i["through"].as_str().map(String::from) } else { cx.who().via.clone() };
    // code that is only loaded has no way out, whatever it names
    let reach = if i["how"] == "load" { json!([]) } else { i.get("reach").cloned().unwrap_or(json!([])) };
    let core = hold(&going.core).clone().filter(|_| !cx.is_stopping()).ok_or_else(|| refusal(Category::Unsupported, "stopping", "The service is stopping; try again in a moment"))?;
    let limits = limits(&i["limits"], &cx.settings())?;
    let runtime = cx.call_as_self("code_runs.runtime", json!({"id": i["runtime"]}))?;
    let code = text(&i, "code");
    let wrong = |why: &'static str| move |e: Error| if e.category == Category::Invalid { refusal(Category::Invalid, why, &e.message) } else { e };
    let how = cx.call_as_self(text(&runtime, "start"), if kept { json!({"code": code, "how": i["how"]}) } else { json!({"code": code}) }).map_err(wrong("script"))?;
    let named = [&how["packages"], &i["packages"]].into_iter().filter_map(Value::as_array).flatten();
    let packages: Vec<Value> = named.cloned().collect::<Vec<_>>();
    if packages.len() > 50 {
        return Err(refusal(Category::Invalid, "package", "At most 50 packages"));
    }
    // a wrong name is said now, not after waiting in the line. With a list there are no names
    let packages = if i["list"].is_string() { json!([]) } else { cx.call_as_self(text(&runtime, "fetch"), json!({"packages": packages, "wait_days": 0})).map_err(wrong("package"))?["packages"].clone() };
    let text_file = |f: &Value| json!({"name": f["name"], "data": STANDARD.encode(text(f, "text"))});
    let own: Vec<Value> = how["files"].as_array().into_iter().flatten().map(text_file).collect();
    let taken = own.iter().map(|f| text(f, "name").to_string()).collect();
    let given = inputs(cx, &i["files"], &taken)?;
    let names: Vec<&Value> = given.iter().map(|f| &f["name"]).collect();
    let ours = [("input.json", i["input"].to_string()), ("files.json", json!(names).to_string())].map(|(n, t)| json!({"name": n, "data": STANDARD.encode(t)}));
    let files: Vec<Value> = own.into_iter().chain(ours).chain(given.iter().cloned()).collect();
    let env: Vec<Value> = [&how["env"], &i["env"]].into_iter().filter_map(Value::as_array).flatten().cloned().collect();
    let run = cx.new_id();
    let job = json!({"who": who, "how": i["how"], "list": i["list"], "files": files, "env": env, "command": how["command"], "packages": packages, "runtime": runtime["id"], "reach": reach, "ticket": i["ticket"], "limits": limits});
    let line = cx.call_as_self("limits.take", json!({"for": run, "who": who, "ms": work::longest(&limits)})).map_err(|e| match e.reason.as_deref() {
        Some("limits.full") => refusal(Category::Unsupported, "full", "Too many runs wait already; try again later"),
        _ => e,
    })?;
    let one = Arc::new(One::default());
    {
        let mut n = hold(&one.0);
        (n.job, n.state, n.place) = (Some(job), "waiting".into(), line["place"].as_u64());
    }
    hold(&going.all).insert(run.clone(), one.clone());
    let hash: String = Sha256::digest(code).iter().map(|b| format!("{b:02x}")).collect();
    let mut body = json!({"owner": who, "state": "waiting", "runtime": runtime["id"], "code_hash": hash, "limits": limits, "reach": reach});
    if kept {
        body["how"] = i["how"].clone();
        body["of"] = json!({"by": cx.who().subject, "id": i["of"]["id"], "name": i["of"]["name"], "version": i["of"]["version"]});
    }
    if let Some(via) = through {
        body["through"] = json!(via);
    }
    let begun = cx.call_as_self("code_runs.note", json!({"run": run, "set": body, "new": true})).and_then(|_| {
        let (going, run) = (going.clone(), run.clone());
        let work = move || {
            // the operation writes down every end itself; what it could not write is found as lost
            let _ = core.call_as_self("code_runs.work", json!({"run": run}));
            hold(&going.all).entry(run).and_modify(|o| {
                let mut n = hold(&o.0);
                (n.job, n.over) = (None, n.over.or(Some(Instant::now())));
            });
        };
        std::thread::Builder::new().name("nuah-code-run".into()).spawn(work).map_err(|e| Error::internal(format!("cannot start a run: {e}")))
    });
    if let Err(e) = begun {
        hold(&going.all).remove(&run);
        let _ = cx.call_as_self("limits.give_back", json!({"for": run}));
        return Err(e);
    }
    Ok(json!({"run": run}))
}

/// From a place in a text, wherever a letter begins.
fn tail(log: &str, from: usize) -> &str {
    let mut at = from.min(log.len());
    while !log.is_char_boundary(at) {
        at -= 1;
    }
    &log[at..]
}
fn look(going: &Going, cx: &Outbound, i: Value) -> Result<Value> {
    let run = text(&i, "run");
    let get = || cx.call("code_runs.get", json!({"run": run}));
    let mut kept = get()?;
    let from = i["from"].as_u64().unwrap_or(0) as usize;
    let (mut log, mut cut) = (text(&kept, "log").to_string(), kept["cut"] == true);
    let mut stamps = kept["stamps"].as_array().cloned();
    if let Some(one) = going.get(run) {
        let until = Instant::now() + Duration::from_millis(i["wait_ms"].as_u64().unwrap_or(0));
        let mut n = hold(&one.0);
        while !is_over(&n.state) && n.log.len() <= from && Instant::now() < until && !cx.is_stopping() {
            n = one.1.wait_timeout(n, Duration::from_millis(200)).unwrap_or_else(|e| e.into_inner()).0;
        }
        let over = is_over(&n.state);
        (log, cut) = (n.log.clone(), n.cut);
        stamps = n.since.map(|_| n.stamps.clone());
        let since = n.since;
        let (state, place, said) = (n.state.clone(), n.place, n.said.clone());
        drop(n);
        if over {
            kept = get()?;
            if let Some(s) = said {
                kept["why"] = json!(s);
            }
        } else {
            kept["state"] = json!(state);
            if let Some(s) = since {
                kept["since"] = json!(s);
            }
            if let Some(p) = place.filter(|_| state == "waiting") {
                kept["place"] = json!(p);
            }
        }
    }
    if kept["none"] == true && kept["state"] == "done" {
        kept["answer"] = json!(log.trim_end());
    }
    kept.as_object_mut().map(|o| o.remove("none"));
    let rest = tail(&log, from);
    if let Some(all) = stamps {
        // the lines that begin in what is told
        let before = &log[..log.len() - rest.len()];
        let first = before.matches('\n').count() + usize::from(!before.is_empty() && !before.ends_with('\n'));
        kept["stamps"] = all.into_iter().filter(|s| s[0].as_u64().unwrap_or(0) >= first as u64).collect();
    }
    kept["log"] = json!(rest);
    kept["next"] = json!(log.len());
    kept["cut"] = json!(cut);
    Ok(kept)
}

fn stop(going: &Going, cx: &Outbound, i: Value) -> Result<Value> {
    let run = text(&i, "run");
    let kept = cx.call("code_runs.get", json!({"run": run}))?;
    let (Some(one), false) = (going.get(run), is_over(text(&kept, "state"))) else { return Ok(json!({"state": kept["state"]})) };
    let room = {
        let mut n = hold(&one.0);
        n.stop = true;
        one.1.notify_all();
        n.room
    };
    if !room {
        // it waits or fetches packages: what goes on is not begun any more
        work::end(cx, &one, run, work::End::stopped(), &work::Marks::default());
        let _ = cx.call_as_self("limits.give_back", json!({"for": run}));
    }
    let until = Instant::now() + Duration::from_secs(20);
    let mut n = hold(&one.0);
    while !is_over(&n.state) && Instant::now() < until {
        n = one.1.wait_timeout(n, Duration::from_millis(100)).unwrap_or_else(|e| e.into_inner()).0;
    }
    Ok(json!({"state": n.state}))
}

/// End what an earlier life left, and what is older than it is kept.
fn tidy(going: &Going, cx: &Outbound) -> Result<Value> {
    // what an earlier version wrote is counted before any of it is deleted
    while cx.call_as_self("code_runs.settle", json!({}))?["more"] == true {}
    let old = cx.call_as_self("code_runs.old", json!({}))?;
    let list = |k: &str| -> Vec<String> { old[k].as_array().into_iter().flatten().filter_map(|r| r.as_str().map(String::from)).collect() };
    // the rooms first: nothing of a run goes on once it is said how it ended
    let rooms = cx.call_as_self("walls.rooms", json!({}));
    for r in rooms.iter().flat_map(|r| r["rooms"].as_array().into_iter().flatten()).map(|r| text(r, "room")) {
        if r.strip_prefix(ROOM).is_some_and(|run| !hold(&going.all).contains_key(run)) {
            work::clear(cx, r, true, true);
        }
    }
    for run in list("lost") {
        cx.call_as_self("code_runs.lose", json!({"run": run}))?;
    }
    for run in list("expired") {
        cx.call_as_self("code_runs.drop", json!({"run": run}))?;
    }
    rooms.map(|_| json!({"lost": list("lost").len(), "expired": list("expired").len()}))
}

struct Keeping(Arc<Going>, Arc<(Mutex<bool>, Condvar)>, Option<std::thread::JoinHandle<()>>);
impl Service for Keeping {
    fn stop(mut self: Box<Self>) {
        *hold(&self.0.core) = None;
        *hold(&self.1 .0) = true;
        self.1 .1.notify_all();
        if let Some(h) = self.2.take() {
            let _ = h.join();
        }
    }
}

/// The caller's own run. One of somebody else and one that is not there get the same answer.
fn own(tx: &Tx, run: &str) -> Result<Doc> {
    tx.get(RUNS, run)?.filter(|d| d.body["owner"] == json!(tx.who().subject)).ok_or_else(|| Error::not_found("run"))
}

/// Tell that a run ended: how, and never what it said. Where it may not tell, a run of the person's own ends all the same; a plugin whose code
/// ran would wait for ever, so for those nothing begins there.
fn tell(tx: &mut Tx, run: &str, body: &Value) -> Result<()> {
    if !is_over(text(body, "state")) {
        return Ok(());
    }
    let mut news = json!({"run": run});
    for k in manifest::NEWS.into_iter().skip(1) {
        if let Some(v) = body.get(k) {
            news[k] = v.clone();
        }
    }
    let told = tx.emit("code_runs.ended", Audience::subject(text(body, "owner")), news);
    if body["of"].is_null() { Ok(()) } else { told }
}

impl Plugin for CodeRuns {
    fn manifest(&self) -> Manifest {
        manifest::manifest()
    }
    fn bind(&self, b: &mut Bindings) {
        let g = |s: &Self| s.0.clone();
        let going = g(self);
        b.outbound("code_runs.start", move |cx, i| start(&going, cx, i));
        let going = g(self);
        b.outbound("code_runs.begin", move |cx, i| start(&going, cx, i));
        let going = g(self);
        b.outbound("code_runs.look", move |cx, i| look(&going, cx, i));
        let going = g(self);
        b.outbound("code_runs.stop", move |cx, i| stop(&going, cx, i));
        let going = g(self);
        b.outbound("code_runs.work", move |cx, i| {
            if let Some(one) = going.get(text(&i, "run")) {
                work::work(cx, &one, text(&i, "run"));
            }
            Ok(json!({}))
        });
        let going = g(self);
        b.outbound("code_runs.tidy", move |cx, _| tidy(&going, cx));
        let going = g(self);
        b.op("code_runs.get", move |tx, i| {
            let d = own(tx, text(&i, "run"))?;
            let (state, mut v) = (going.state(&d), d.body.clone());
            if state != text(&v, "state") {
                v["why"] = json!(lost(&v).1);
            }
            for k in ["owner", "began", "asked", "kind", "kept"] {
                v.as_object_mut().map(|o| o.remove(k));
            }
            (v["run"], v["state"], v["started"]) = (json!(d.id), json!(state), d.body["asked"].clone());
            Ok(v)
        });
        let going = g(self);
        b.op("code_runs.list", move |tx, i| {
            let most = i["limit"].as_u64().unwrap_or(200) as usize;
            let mut q = Query::new().eq("owner", tx.who().subject.clone()).desc("asked").limit(most + 1);
            for (field, asked) in [("kind", "kind"), ("kept", "of")] {
                if let Some(v) = i[asked].as_str() {
                    q = q.eq(field, v);
                }
            }
            let mut mine = tx.query(RUNS, &q)?.items;
            let more = mine.len() > most;
            mine.truncate(most);
            let show = |d: &Doc| {
                let mut v = json!({"run": d.id, "state": going.state(d), "started": d.body["asked"]});
                for k in ["runtime", "through", "limit", "limits", "why", "versions", "ms", "times", "memory_mb", "until", "of", "how"] {
                    if let Some(x) = d.body.get(k) {
                        v[k] = x.clone();
                    }
                }
                v
            };
            Ok(json!({"runs": mine.iter().map(show).collect::<Vec<_>>(), "more": more}))
        });
        b.op("code_runs.stats", |tx, i| counts::stats(tx, i["days"].as_i64().unwrap_or(7)));
        b.op("code_runs.settle", |tx, _| counts::settle(tx));
        b.op("code_runs.file", |tx, i| {
            let d = own(tx, text(&i, "run"))?;
            let index = i["index"].as_u64().unwrap_or(0);
            let files = d.body["files"].as_array().cloned().unwrap_or_default();
            let at = files.iter().position(|f| f["name"] == i["name"]).filter(|at| index < files[*at]["pieces"].as_u64().unwrap_or(0));
            let at = at.ok_or_else(|| Error::not_found("file"))?;
            let piece = tx.get(PIECES, &format!("{}-{at}-{index}", d.id))?.ok_or_else(|| Error::not_found("file"))?;
            let mut v = files[at].clone();
            v["data"] = piece.body["data"].clone();
            Ok(v)
        });
        let going = g(self);
        b.op("code_runs.remove", move |tx, i| {
            let d = own(tx, text(&i, "run"))?;
            if !is_over(&going.state(&d)) {
                return Err(refusal(Category::Conflict, "working", "It still goes on; stop it first"));
            }
            tx.delete(RUNS, &d.id)?;
            hold(&going.all).remove(&d.id);
            Ok(json!({}))
        });
        b.op("code_runs.runtime", |tx, i| {
            let found = nuah_runtimes::find(tx, text(&i, "id"))?;
            found.ok_or_else(|| refusal(Category::Invalid, "no_runtime", &format!("“{}” is not a language here", text(&i, "id"))))
        });
        b.op("code_runs.note", |tx, i| {
            let (run, new) = (text(&i, "run"), i["new"] == true);
            let mut body = if new { json!({"asked": tx.now(), "until": tx.now() + DAY * 7}) } else { tx.get(RUNS, run)?.ok_or_else(|| Error::not_found("run"))?.body };
            if !new && is_over(text(&body, "state")) {
                return Ok(json!({}));
            }
            for (k, v) in i["set"].as_object().into_iter().flatten() {
                body[k] = v.clone();
            }
            counts::sort(&mut body);
            if is_over(text(&body, "state")) {
                counts::add(tx, &body)?;
                body["until"] = json!(tx.now() + tx.settings()["keep_days"].as_i64().unwrap_or(7) * DAY);
            }
            if new && !body["of"].is_null() {
                let news = json!({"run": run, "owner": body["owner"], "of": body["of"], "how": body["how"]});
                tx.emit("code_runs.began", Audience::subject(text(&body, "owner")), news).map_err(|_| refusal(Category::Unsupported, "no_news", "Code runs may not tell of their end here. Whoever looks after this server has to give @nuah/code-runs the right “emit”"))?;
            }
            tx.put(RUNS, run, body.clone(), if new { Expect::Absent } else { Expect::Any })?;
            tell(tx, run, &body)?;
            Ok(json!({}))
        });
        b.op("code_runs.piece", |tx, i| {
            let id = format!("{}-{}-{}", text(&i, "run"), i["file"], i["index"]);
            tx.put(PIECES, &id, json!({"run": i["run"], "data": i["data"]}), Expect::Any)?;
            Ok(json!({}))
        });
        let going = g(self);
        b.op("code_runs.old", move |tx, _| {
            let (mut lost, mut expired) = (vec![], vec![]);
            for state in ["waiting", "working"] {
                let open = tx.query(RUNS, &Query::new().eq("state", state).limit(1000))?.items;
                lost.extend(open.into_iter().filter(|d| is_over(&going.state(d))).map(|d| d.id));
            }
            for d in tx.query(RUNS, &Query::new().lt("until", tx.now()).limit(1000))?.items {
                if is_over(text(&d.body, "state")) {
                    expired.push(d.id);
                }
            }
            Ok(json!({"lost": lost, "expired": expired}))
        });
        b.op("code_runs.lose", |tx, i| {
            let Some(mut d) = tx.get(RUNS, text(&i, "run"))?.filter(|d| !is_over(text(&d.body, "state"))) else { return Ok(json!({})) };
            let (state, why) = lost(&d.body);
            (d.body["state"], d.body["why"], d.body["reason"]) = (json!(state), json!(why), json!("restarted"));
            d.body["until"] = json!(tx.now() + tx.settings()["keep_days"].as_i64().unwrap_or(7) * DAY);
            counts::sort(&mut d.body);
            counts::add(tx, &d.body)?;
            tx.put(RUNS, &d.id, d.body.clone(), Expect::Any)?;
            tell(tx, &d.id, &d.body)?;
            Ok(json!({}))
        });
        b.op("code_runs.drop", |tx, i| {
            tx.delete(RUNS, text(&i, "run"))?;
            Ok(json!({}))
        });
    }

    fn serve(&self, ctx: ServiceContext) -> Result<Option<Box<dyn Service>>> {
        *hold(&self.0.core) = Some(ctx.core.clone());
        let stop = Arc::new((Mutex::new(false), Condvar::new()));
        let theirs = stop.clone();
        let run = move || {
            let mut over = hold(&theirs.0);
            while !*over {
                drop(over);
                // when the rooms could not be asked for, soon again
                let wait = if ctx.core.call_as_self("code_runs.tidy", json!({})).is_ok() { 3600 } else { 30 };
                over = hold(&theirs.0);
                if !*over {
                    over = theirs.1.wait_timeout(over, Duration::from_secs(wait)).unwrap_or_else(|e| e.into_inner()).0;
                }
            }
        };
        let handle = std::thread::Builder::new().name("nuah-code-runs".into()).spawn(run);
        let handle = handle.map_err(|e| Error::internal(format!("cannot start tidying: {e}")))?;
        Ok(Some(Box::new(Keeping(self.0.clone(), stop, Some(handle)))))
    }
}
