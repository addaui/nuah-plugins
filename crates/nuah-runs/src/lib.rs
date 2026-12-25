// SPDX-License-Identifier: Apache-2.0
//! Durable runs of long work ([Nuah ADR 0136]). A product starts a run by naming an executor, an operation of its own; the run
//! gets an id at once and the executor works in the background while its steps are stored and sent to the person's screens as
//! Pulse events. A run can be cancelled, survives a restart as "interrupted" (and can be resumed), and is the person's own.
//!
//! A person approves a run once: its executor, the follow-ups of that same work, and the helpers named when it was started. Everything the
//! work starts stays inside that approval and ends with it. The plugin settles runs whose process is gone by itself.
//!
//! The plugin knows no product: `ref` and `meta` are the product's own handle and notes about a run.
//!
//! [Nuah ADR 0136]: https://madar.addaui.com/#/p/c732d1c1f2a8405da02ddc3cf964557c?tab=knowledge&page=bd634703517249f79883debc622dbc3f

use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const RUNS: &str = "runs.runs";
pub const EVENTS: &str = "runs.events";
/// The runs that have not ended, for the clock of this plugin: no words and no name of anyone's.
pub const LIVE: &str = "runs.live";
/// How many runs may work at once in one process; one more is refused until another ends.
const MAX_ACTIVE: usize = 64;
/// A run that has sent no event for this long cannot still be working: a streamed model answer may take ten minutes, and a
/// device call gives up after fifteen. Read as interrupted, and stored so.
const IDLE_MS: i64 = 30 * 60 * 1000;

/// How long a person's approval of one run lasts at most; it ends with the run, or with the last of its follow-ups.
const APPROVED_MS: i64 = 7 * 24 * 60 * 60 * 1000;
/// How often a run at work is written down as alive, at most.
const SEEN_MS: i64 = 60 * 1000;
/// How often the clock looks for runs that cannot still be working.
const LOOK: Duration = Duration::from_secs(30);
/// How a call made under an approval is marked by the Core.
const UNDER: &str = "delegation:";

/// What stands where words were erased.
const ERASED: &str = "[erased]";
/// A text to erase has at least this many characters: a shorter one stands in too many words that mean something else.
const ERASE_MIN: usize = 4;
/// So many characters of a text, at the very end of an entry, are the beginning of that text in a log that was cut short.
const CUT_MIN: usize = 8;

const ENDED_WITH: &str = "the run it worked for ended";

fn manifest(v: Value) -> Manifest {
    serde_json::from_value(v).expect("a valid manifest")
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}
fn words(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
}
fn refused(category: Category, reason: &str, message: &str) -> Error {
    Error::new(category, reason, message).with_reason(reason)
}
fn not_approved(message: &str) -> Error {
    refused(Category::Denied, "runs.not_approved", message)
}

/// Names this running process. A run records the process that drives it; one still "running" whose process is gone is shown as
/// interrupted.
fn boot_id() -> &'static str {
    static BOOT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    BOOT.get_or_init(|| format!("{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)))
}

fn run_of(tx: &Tx, id: &str) -> Result<Doc> {
    tx.get(RUNS, id)?.ok_or_else(|| Error::not_found("run"))
}

/// A run stored as running that nobody drives any more is shown as interrupted, also before that is stored.
fn status(tx: &Tx, d: &Doc) -> Result<String> {
    let lost = d.body["status"] == "running" && (d.body["boot"] != boot_id() || tx.get(LIVE, &d.id)?.is_none());
    Ok(if lost { "interrupted" } else { text(&d.body, "status") }.into())
}

fn shown(tx: &Tx, d: &Doc) -> Result<Value> {
    let b = &d.body;
    let mut v = json!({"id": d.id, "ref": b["ref"], "kind": b["kind"], "executor": b["executor"], "status": status(tx, d)?, "started": b["started"], "meta": b.get("meta").cloned().unwrap_or(json!({}))});
    for k in ["finished", "error", "reason", "code", "usage", "cost", "cost_source", "currency", "parent", "next"] {
        if let Some(x) = b.get(k).filter(|x| !x.is_null()) {
            v[k] = x.clone();
        }
    }
    Ok(v)
}

/// The approval this call is made under, when it is work and not the person.
fn under(tx: &Tx) -> Option<String> {
    tx.who().via.as_deref().and_then(|v| v.strip_prefix(UNDER)).map(String::from)
}

/// The run that works under this approval; one at a time does.
fn holder(tx: &Tx, approval: &str) -> Result<Option<Doc>> {
    if approval.is_empty() {
        return Ok(None);
    }
    Ok(tx.query(RUNS, &Query::new().eq("delegation", approval).limit(1))?.items.into_iter().next())
}

/// The helpers started under this approval whose work has not ended.
fn helpers_of(tx: &Tx, approval: &str) -> Result<Vec<Doc>> {
    if approval.is_empty() {
        return Ok(vec![]);
    }
    Ok(tx.query(RUNS, &Query::new().eq("under", approval).ne("delegation", Value::Null).limit(1000))?.items)
}

/// What a person's yes to a run covers: its executor, noting how it ended, and the helpers they were shown. Asked from inside a run, it is a
/// part of that run's approval: only a helper named there, and no longer than it.
fn approve(tx: &mut Tx, body: &mut Value) -> Result<()> {
    let (executor, helpers) = (text(body, "executor").to_string(), words(&body["helpers"]));
    let mut until = tx.now() + APPROVED_MS;
    let within = under(tx);
    if let Some(id) = &within {
        if let Some(first) = holder(tx, id)? {
            let may = words(&first.body["helpers"]);
            if let Some(op) = std::iter::once(&executor).chain(&helpers).find(|op| !may.contains(op)) {
                return Err(not_approved(&format!("{op} was not approved with this run")));
            }
            if first.body["status"] != "running" {
                return Err(refused(Category::Conflict, "runs.not_running", "a run that has ended starts no other"));
            }
            until = until.min(first.body["until"].as_i64().unwrap_or(until));
            body["parent"] = json!(first.id);
            touch(tx, &first, 0)?;
        }
        body["under"] = json!(id);
    }
    let mut purpose = format!("Work on a run of {executor}");
    if !helpers.is_empty() {
        purpose += &format!(", which may start {}", helpers.join(", "));
    }
    let mut operations = vec![executor, "runs.finish".into()];
    for h in helpers {
        if !operations.contains(&h) {
            operations.push(h);
        }
    }
    body["delegation"] = json!(tx.delegate(NewDelegation { purpose, operations, until })?);
    body["until"] = json!(until);
    Ok(())
}

/// Write down that a run is at work, and which process drives it.
fn alive(tx: &mut Tx, run: &str, body: &Value) -> Result<()> {
    let mut l = json!({"boot": body["boot"], "seen": tx.now()});
    if let Some(d) = body.get("delegation") {
        l["delegation"] = d.clone();
    }
    tx.put(LIVE, run, l, Expect::Any).map(|_| ())
}

/// It said something, so it is at work, and so is the run it helps.
fn touch(tx: &mut Tx, d: &Doc, after: i64) -> Result<()> {
    let Some(mut l) = tx.get(LIVE, &d.id)? else { return Ok(()) };
    let now = tx.now();
    if now - l.body["seen"].as_i64().unwrap_or(0) <= after {
        return Ok(());
    }
    l.body["seen"] = json!(now);
    tx.put(LIVE, &d.id, l.body, Expect::Any)?;
    match holder(tx, text(&d.body, "under"))? {
        Some(first) => touch(tx, &first, after),
        None => Ok(()),
    }
}

/// At most one at a time of this ref and kind. One that was stopped keeps its place until its work has really ended.
fn alone(tx: &mut Tx, body: &Value) -> Result<()> {
    if text(body, "ref").is_empty() {
        return Err(Error::invalid("ref", "is needed to be the only one of it"));
    }
    let of = || Query::new().eq("ref", body["ref"].clone()).eq("kind", body["kind"].clone()).limit(1000);
    let mut busy = tx.query(RUNS, &of().eq("status", "running"))?.items;
    busy.extend(tx.query(RUNS, &of().eq("status", "cancelled").ne("delegation", Value::Null))?.items);
    for d in busy {
        if !settle(tx, d.clone())? {
            return Err(refused(Category::Conflict, "runs.already_running", "one of these is still running").with_params(json!({"run": d.id, "status": d.body["status"]})));
        }
    }
    Ok(())
}

/// End a run that cannot still be working: its process is gone, or it has said nothing for `IDLE_MS`. Its log and what it used stay.
/// Answers whether it was so.
fn settle(tx: &mut Tx, d: Doc) -> Result<bool> {
    let live = tx.get(LIVE, &d.id)?;
    let why = match &live {
        None if d.body["status"] != "running" => return Ok(true),
        _ if d.body["boot"] != boot_id() => "the server restarted while it was running",
        None => "its approval ended while it was running",
        Some(l) if tx.now() - l.body["seen"].as_i64().unwrap_or(0) > IDLE_MS => "it sent no steps for 30 minutes",
        Some(_) => return Ok(false),
    };
    interrupt(tx, d, why)?;
    Ok(true)
}

/// End a run at once, with its helpers and its approval.
fn interrupt(tx: &mut Tx, mut d: Doc, why: &str) -> Result<()> {
    let approval = text(&d.body, "delegation").to_string();
    for h in helpers_of(tx, &approval)? {
        interrupt(tx, h, ENDED_WITH)?;
    }
    let was_running = d.body["status"] == "running";
    if was_running {
        d.body["status"] = json!("interrupted");
        d.body["finished"] = json!(tx.now());
        d.body["reason"] = json!(why);
    }
    release(tx, &d.id, &mut d.body)?;
    tx.put(RUNS, &d.id, d.body.clone(), Expect::Any)?;
    if was_running {
        record(tx, &d, "run.interrupted", json!({"why": why}))?;
    }
    let_go(tx, text(&d.body, "under"))
}

/// The person's stop, for a run and what it started. The work sees it at its next look and then ends.
fn stop(tx: &mut Tx, mut d: Doc) -> Result<()> {
    if d.body["status"] == "running" {
        d.body["status"] = json!("cancelled");
        d.body["finished"] = json!(tx.now());
        tx.put(RUNS, &d.id, d.body.clone(), Expect::Any)?;
        record(tx, &d, "run.cancelled", json!({}))?;
    }
    for h in helpers_of(tx, text(&d.body, "delegation"))? {
        stop(tx, h)?;
    }
    Ok(())
}

/// Nothing works on this run any more, and the approval ends with it.
fn release(tx: &mut Tx, run: &str, body: &mut Value) -> Result<()> {
    if let Some(id) = body.as_object_mut().and_then(|o| o.remove("delegation")) {
        tx.revoke_delegation(id.as_str().unwrap_or(""))?;
    }
    tx.delete(LIVE, run)?;
    Ok(())
}

/// Store a run whose work has ended. Helpers still at work are stopped, and the approval stays just until they have said what they used.
fn end(tx: &mut Tx, mut d: Doc) -> Result<()> {
    let helpers = helpers_of(tx, text(&d.body, "delegation"))?;
    if helpers.is_empty() {
        release(tx, &d.id, &mut d.body)?;
    }
    tx.put(RUNS, &d.id, d.body.clone(), Expect::Any)?;
    for h in helpers {
        stop(tx, h)?;
    }
    let_go(tx, text(&d.body, "under"))
}

/// A helper has ended: when it was the last one of a run that is over, so is the approval of that run.
fn let_go(tx: &mut Tx, approval: &str) -> Result<()> {
    match holder(tx, approval)? {
        Some(first) if first.body["status"] != "running" && first.body["ended"] == true && helpers_of(tx, approval)?.is_empty() => end(tx, first),
        _ => Ok(()),
    }
}

fn keep_use(body: &mut Value, i: &Value) {
    for k in ["usage", "cost", "cost_source", "currency"] {
        if let Some(v) = i.get(k).filter(|v| !v.is_null()) {
            body[k] = v.clone();
        }
    }
}

/// Add an entry to a run's log and tell the person's open screens.
fn record(tx: &mut Tx, d: &Doc, kind: &str, data: Value) -> Result<i64> {
    let (run, rf) = (d.id.as_str(), text(&d.body, "ref"));
    let seq = tx.count(EVENTS, &[Cond { field: "run".into(), op: Cmp::Eq, value: json!(run) }])? as i64 + 1;
    tx.create(EVENTS, json!({"run": run, "ref": rf, "seq": seq, "kind": kind, "at": tx.now(), "data": data}))?;
    let who = tx.who().subject.clone();
    tx.emit("runs.event", Audience::subject(&who), json!({"run": run, "ref": rf, "seq": seq, "kind": kind, "data": data}))?;
    Ok(seq)
}

/// The ways a text may stand in a log: as written, on one line, and each of them inside JSON kept as text. The longest first, so that a
/// part never hides the whole.
fn forms(texts: &[String]) -> Vec<String> {
    let mut all = vec![];
    for t in texts {
        for f in [t.trim().to_string(), t.split_whitespace().collect::<Vec<_>>().join(" ")] {
            let coded = Value::String(f.clone()).to_string();
            all.push(coded[1..coded.len() - 1].to_string());
            all.push(f);
        }
    }
    all.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    all.dedup();
    all
}

/// Where the end of `s` is the beginning of `form`, cut short in the middle.
fn cut_at(s: &str, form: &str) -> Option<usize> {
    let head = &form[..form.char_indices().nth(CUT_MIN)?.0];
    let end = s.trim_end_matches('…');
    end.match_indices(head).map(|(at, _)| at).find(|at| form.starts_with(&end[*at..]))
}

/// Put the mark where the words stand, in every text inside `v`. Names of fields stay. Answers whether anything changed.
fn blank(v: &mut Value, forms: &[String]) -> bool {
    match v {
        Value::String(s) => {
            let was = s.clone();
            for form in forms {
                // never inside a mark that is there already
                let mut parts: Vec<String> = s.split(ERASED).map(|p| p.replace(form.as_str(), ERASED)).collect();
                if let Some(last) = parts.last_mut() {
                    if let Some(at) = cut_at(last, form) {
                        last.truncate(at);
                        last.push_str(ERASED);
                    }
                }
                *s = parts.join(ERASED);
            }
            *s != was
        }
        Value::Array(a) => a.iter_mut().fold(false, |c, x| blank(x, forms) | c),
        Value::Object(o) => o.values_mut().fold(false, |c, x| blank(x, forms) | c),
        _ => false,
    }
}

/// Erase words from the named fields of every record of the person in a collection. Answers how many records changed.
fn erase(tx: &mut Tx, collection: &str, fields: &[&str], forms: &[String]) -> Result<u64> {
    let (mut changed, mut from) = (0, 0);
    loop {
        let page = tx.query(collection, &Query::new().limit(200).offset(from))?;
        for mut d in page.items {
            if fields.iter().fold(false, |c, k| d.body.get_mut(*k).is_some_and(|v| blank(v, forms)) | c) {
                tx.put(collection, &d.id, d.body, Expect::Any)?;
                changed += 1;
            }
        }
        match page.next {
            Some(n) => from = n,
            None => return Ok(changed),
        }
    }
}

/// What the work is given to begin with.
fn order(run: &str, body: &Value) -> Value {
    json!({"run": run, "executor": body["executor"], "ref": body["ref"], "input": body["input"]})
}

/// End `r` and start the next in its place, in this one transaction and under the same approval: only the work itself can ask for it, only
/// for what the person approved, and the approval's end does not move.
fn follow(tx: &mut Tx, mut r: Doc, next: &Value, stamp: &str) -> Result<Value> {
    let approval = text(&r.body, "delegation").to_string();
    let executor = next["executor"].as_str().unwrap_or(text(&r.body, "executor")).to_string();
    if executor != text(&r.body, "executor") && !words(&r.body["helpers"]).contains(&executor) {
        return Err(not_approved(&format!("{executor} was not approved with this run")));
    }
    let id = tx.new_id();
    r.body.as_object_mut().expect("a run is an object").remove("delegation");
    r.body["next"] = json!(id);
    tx.put(RUNS, &r.id, r.body.clone(), Expect::Any)?;
    tx.delete(LIVE, &r.id)?;
    let mut body = json!({"executor": executor, "delegation": approval, "status": "running", "started": tx.now(), "boot": stamp,
        "input": next.get("input").cloned().unwrap_or(json!({})), "meta": next.get("meta").cloned().unwrap_or(json!({}))});
    for k in ["ref", "kind", "helpers", "until", "under", "parent", "alone"] {
        if let Some(v) = next.get(k).or(r.body.get(k)) {
            body[k] = v.clone();
        }
    }
    if body["alone"] == true {
        alone(tx, &body)?;
    }
    let d = tx.put(RUNS, &id, body, Expect::Absent)?;
    alive(tx, &id, &d.body)?;
    record(tx, &d, "run.started", json!({"after": r.id}))?;
    Ok(order(&id, &d.body))
}

/// What the service lends the operations: the Core, to work on a run in the background.
#[derive(Default)]
struct Launcher {
    core: Mutex<Option<Core>>,
    active: AtomicUsize,
    stopping: AtomicBool,
}

/// A place among the runs at work, given back when the work ends however it ends.
struct Slot(Arc<Launcher>, Core);
impl Drop for Slot {
    fn drop(&mut self) {
        self.0.active.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Launcher {
    fn stopping(&self) -> bool {
        self.stopping.load(Ordering::SeqCst)
    }

    /// Taken before anything is written, so a run that cannot work is not begun.
    fn slot(self: &Arc<Self>) -> Result<Slot> {
        let core = self.core.lock().unwrap().clone().ok_or_else(|| Error::internal("runs are not running: the service of @nuah/runs has not started"))?;
        if self.stopping() {
            return Err(refused(Category::Internal, "runs.stopping", "the service is stopping; try again in a moment"));
        }
        let before = self.active.fetch_add(1, Ordering::SeqCst);
        let slot = Slot(self.clone(), core);
        if before >= MAX_ACTIVE {
            return Err(refused(Category::Internal, "runs.busy", "too many runs are working; try again in a moment"));
        }
        Ok(slot)
    }

    /// Work on a run in the background, for the person who started it, under the approval they gave with it; then on what follows it.
    fn launch(slot: Slot, approval: String, first: Value, mut resumed: bool) -> Result<()> {
        std::thread::Builder::new()
            .name("nuah-run".into())
            .spawn(move || {
                let mut now = first;
                loop {
                    let after = slot.work(&approval, &now, resumed);
                    // a follow-up that did not begin is found by the next process, and the person can resume it
                    if after["run"].is_null() || slot.0.stopping() {
                        break;
                    }
                    (now, resumed) = (after, false);
                }
            })
            .map_err(|e| Error::internal(format!("cannot start a run: {e}")))?;
        Ok(())
    }
}

impl Slot {
    /// One run from its executor to its end; answers the run that follows it, if one does.
    fn work(&self, approval: &str, o: &Value, resumed: bool) -> Value {
        let mut fin = json!({"run": o["run"]});
        match self.1.call_delegated(approval, text(o, "executor"), json!({"run": o["run"], "ref": o["ref"], "input": o["input"], "resumed": resumed})) {
            Ok(out) => {
                fin["status"] = json!(if out["interrupted"] == true && self.0.stopping() { "interrupted" } else { "done" });
                keep_use(&mut fin, &out);
            }
            Err(e) => {
                fin["status"] = json!("failed");
                fin["error"] = json!(e.message);
                if let Some(r) = &e.reason {
                    fin["reason"] = json!(r);
                }
                if let Some(c) = e.params["status"].as_i64() {
                    fin["code"] = json!(c);
                }
            }
        }
        match self.1.call_delegated(approval, "runs.finish", fin) {
            Ok(done) => done["next"].clone(),
            Err(e) => {
                forget(&self.1, &e, &o["run"], &json!(approval));
                Value::Null
            }
        }
    }
}

/// The approval no longer stands, so nothing can be written for the person. The plugin only stops counting the run as alive, and with that it
/// is shown as interrupted.
fn forget(core: &Core, e: &Error, run: &Value, approval: &Value) {
    if matches!(e.category, Category::Denied | Category::Unauthenticated | Category::NotFound) {
        let _ = core.call_as_self("runs.drop", json!({"run": run, "delegation": approval}));
    }
}

/// End the runs that cannot still be working, each under the approval its person gave with it; nobody has to be there.
fn clear(core: &Core) {
    let Ok(stale) = core.call_as_self("runs.stale", json!({})) else { return };
    for l in stale["runs"].as_array().into_iter().flatten() {
        let Some(approval) = l["delegation"].as_str() else {
            let _ = core.call_as_self("runs.drop", json!({"run": l["run"]}));
            continue;
        };
        if let Err(e) = core.call_delegated(approval, "runs.finish", json!({"run": l["run"], "status": "interrupted"})) {
            forget(core, &e, &l["run"], &l["delegation"]);
        }
    }
}

/// Whether the Core has begun to stop. It waits for calls at work before it tells the services, and refuses calls from outside in that time;
/// that refusal comes first, before anything about the call is looked at, so an empty one asks without doing anything.
fn draining(core: &Core) -> bool {
    core.call(CallRequest { credential: None, op: "runs.status".into(), input: Value::Null, key: None, contract: Some(String::new()) }).is_err_and(|e| e.key == "kernel.draining")
}

struct RunsService {
    launcher: Arc<Launcher>,
    over: Arc<AtomicBool>,
    clock: Option<std::thread::JoinHandle<()>>,
}
impl Service for RunsService {
    fn stop(mut self: Box<Self>) {
        self.launcher.stopping.store(true, Ordering::SeqCst);
        self.over.store(true, Ordering::SeqCst);
        if let Some(h) = self.clock.take() {
            let _ = h.join();
        }
        // work still going is given a moment to end; the Core has already waited for the calls it counted
        let started = Instant::now();
        while self.launcher.active.load(Ordering::SeqCst) > 0 && started.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(10));
        }
        *self.launcher.core.lock().unwrap() = None;
    }
}

#[derive(Default)]
pub struct Runs {
    launcher: Arc<Launcher>,
    stamp: Option<String>,
}

impl Runs {
    /// For tests: new runs are stamped with another process's name, as if an earlier process had left them running.
    pub fn as_left_by(process: &str) -> Self {
        Runs { stamp: Some(process.into()), ..Default::default() }
    }
}

impl Plugin for Runs {
    fn manifest(&self) -> Manifest {
        let id = |d: &str, props: Value, req: &[&str]| json!({"kind": "command", "permission": "runs.use", "description": d, "input": {"type": "object", "required": req, "properties": props, "additionalProperties": false}});
        let clock = |kind: &str, d: &str, props: Value, req: &[&str]| json!({"kind": kind, "permission": "runs.clock", "description": d, "output": {"type": "object"}, "input": {"type": "object", "required": req, "properties": props, "additionalProperties": false}});
        let begin = json!({"executor": {"type": "string"}, "ref": {"type": "string"}, "kind": {"type": "string"}, "input": {"type": "object"}, "meta": {"type": "object"},
            "alone": {"type": "boolean", "description": "Refuse when one of the same ref and kind is still at work"},
            "helpers": {"type": "array", "maxItems": 20, "items": {"type": "string"}, "description": "The operations this work may start runs of. The person approves them together with the run; one that is not named is refused"}});
        let next = json!({"type": "object", "additionalProperties": false, "properties": {"executor": {"type": "string"}, "ref": {"type": "string"}, "kind": {"type": "string"}, "input": {"type": "object"}, "meta": {"type": "object"}},
            "description": "Start this run in the same step, under the same approval and its end time. Only the work itself can ask for it. What is left out is as in the run that ends; the executor is that one or one of its helpers"});
        let with_reasons = |mut op: Value, names: &[&str]| {
            for n in names {
                op["reasons"][*n] = json!(match *n {
                    "runs.already_running" => "One of these is still running; `run` in the details names it",
                    "runs.not_approved" => "The person did not approve that together with this run",
                    "runs.not_running" => "That run has ended, so nothing follows it",
                    "runs.not_interrupted" => "Only an interrupted run can be resumed",
                    "runs.stopping" => "The service is stopping; try again in a moment",
                    _ => "Too many runs are working; try again in a moment",
                });
            }
            op
        };
        manifest(json!({
            "id": "@nuah/runs", "version": "0.2.0", "name": "Runs", "namespaces": ["runs"],
            "description": "Long work that has an id, steps you can follow, a stop button and survives a restart: a product names the operation that does the work",
            "requires": {"capabilities": ["emit", "serve", "delegate"]},
            // `runs.finish` is no action: it is handed over so that an action of a product, whose work is a run, may name it as `later`
            "provides": [{"extension_point": "actions.action", "optional": true, "operations": ["runs.begin", "runs.cancel", "runs.finish"], "data": {"actions": [
                {"id": "runs.start", "operation": "runs.begin", "title": "Start a run", "icon": "play", "fields": [
                    {"name": "executor", "title": "Work", "type": "choice", "required": true, "choices": {"operation": "runs.startable", "at": "work", "value": "executor", "title": "title"}},
                    {"name": "ref", "title": "What it is for", "type": "text"}, {"name": "text", "title": "Words for the work", "type": "long"}]},
                {"id": "runs.stop", "operation": "runs.cancel", "title": "Stop a run", "icon": "stop", "fields": [{"name": "run", "title": "Run", "type": "text", "required": true}]}]}}],
            "permissions": {
                "runs.use": {"description": "Start, follow and stop your own runs", "default": ["admin", "member"]},
                "runs.clock": {"description": "See which runs seem to have died, without whose they are or what they do (the clock of the instance)", "default": ["plugin:@nuah/runs"]}},
            "settings_schema": {"type": "object", "additionalProperties": false, "properties": {
                "startable": {"type": "array", "maxItems": 50, "default": [], "title": "Work that can be started as an action", "description": "Only these operations; none when empty", "x-tier": "operator", "x-apply": "live",
                    "items": {"type": "object", "required": ["executor", "title"], "additionalProperties": false, "properties": {"executor": {"type": "string", "maxLength": 120}, "title": {"type": "string", "maxLength": 100}}}}}},
            "events": {"runs.event": {}},
            "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/runs.json")).expect("the schema file is JSON")},
            "operations": {
                "runs.start": with_reasons(json!({"kind": "outbound", "permission": "runs.use", "description": "Start a run: answers its id at once while the executor works in the background",
                    "input": {"type": "object", "required": ["executor"], "properties": begin, "additionalProperties": false}}), &["runs.already_running", "runs.not_approved", "runs.not_running", "runs.busy", "runs.stopping"]),
                "runs.startable": {"kind": "query", "permission": "runs.use", "description": "The work the operator lets people start as an action",
                    "output": {"type": "object", "required": ["work"], "properties": {"work": {"type": "array", "items": {"type": "object", "required": ["executor", "title"], "properties": {"executor": {"type": "string"}, "title": {"type": "string"}}}}}}},
                "runs.begin": {"kind": "outbound", "permission": "runs.use", "description": "Start a run of work the operator listed (the action \"Start a run\"); the words reach it as `text` in its input",
                    "input": {"type": "object", "required": ["executor"], "properties": {"executor": {"type": "string"}, "ref": {"type": "string", "maxLength": 200}, "text": {"type": "string", "maxLength": 20000}}, "additionalProperties": false},
                    "output": {"type": "object", "required": ["run"], "properties": {"run": {"type": "string"}}}, "reasons": {"runs.not_offered": "The operator does not offer that work"}},
                "runs.resume": with_reasons(json!({"kind": "outbound", "permission": "runs.use", "description": "Start the executor again for a run that was interrupted",
                    "input": {"type": "object", "required": ["run"], "properties": {"run": {"type": "string"}}, "additionalProperties": false}}), &["runs.already_running", "runs.not_interrupted", "runs.busy", "runs.stopping"]),
                "runs.create": with_reasons(id("Create the record of a run (used by runs.start). Without an executor it is only a record: nothing works on it and nothing is approved, and who made it ends it with runs.finish", begin.clone(), &[]), &["runs.already_running", "runs.not_approved", "runs.not_running"]),
                "runs.remove": id("Delete the runs of a ref and their logs (when the product deletes what they belong to)", json!({"ref": {"type": "string"}}), &["ref"]),
                "runs.erase": {"kind": "command", "permission": "runs.use", "description": "Take words out of all your runs and their logs, also of runs still at work: what a run was started with, the notes and the error on it and every step say [erased] in their place. For a product where a person deletes something its logs repeat. Answers how many records changed. What a run writes after this is not looked at",
                    "input": {"type": "object", "required": ["texts"], "additionalProperties": false, "properties": {"texts": {"type": "array", "minItems": 1, "maxItems": 100, "items": {"type": "string", "minLength": ERASE_MIN, "maxLength": 20000}, "description": "Each is erased wherever it stands, also inside a longer word; upper and lower case count"}}},
                    "output": {"type": "object", "required": ["changed"], "properties": {"changed": {"type": "integer"}}}},
                "runs.reopen": id("Mark an interrupted run as running again (used by runs.resume)", json!({"run": {"type": "string"}}), &["run"]),
                "runs.input": {"kind": "query", "permission": "runs.use", "description": "What a run was started with (used by runs.resume)", "input": {"type": "object", "required": ["run"], "properties": {"run": {"type": "string"}}, "additionalProperties": false}},
                "runs.get": {"kind": "query", "permission": "runs.use", "input": {"type": "object", "required": ["id"], "properties": {"id": {"type": "string"}}, "additionalProperties": false}},
                "runs.list": {"kind": "query", "permission": "runs.use", "description": "Your runs, newest first, by ref, kind or status or since a time",
                    "input": {"type": "object", "properties": {"ref": {"type": "string"}, "kind": {"type": "string"}, "status": {"type": "string"}, "since": {"type": "integer"}, "limit": {"type": "integer", "minimum": 1, "maximum": 5000}}, "additionalProperties": false}},
                "runs.status": {"kind": "query", "permission": "runs.use", "description": "Where a run stands, and whether the process is stopping: work that hears so keeps what it did and answers {interrupted: true}, and can be resumed later", "input": {"type": "object", "required": ["run"], "properties": {"run": {"type": "string"}}, "additionalProperties": false}},
                "runs.events": {"kind": "query", "permission": "runs.use", "input": {"type": "object", "required": ["run"], "properties": {"run": {"type": "string"}}, "additionalProperties": false}},
                "runs.record": id("Add a step to a run's log", json!({"run": {"type": "string"}, "kind": {"type": "string"}, "data": {"type": "object"}}), &["run", "kind"]),
                "runs.delta": id("A piece of output as it is written: shown live, never stored; answers whether the run is still wanted", json!({"run": {"type": "string"}, "text": {"type": "string"}}), &["run", "text"]),
                "runs.cancel": id("Stop a run that is still going", json!({"run": {"type": "string"}}), &["run"]),
                "runs.finish": with_reasons(id("End a run as done or failed, and with `next` start the one that follows it in the same step; `interrupted` only ends one that cannot still be working", json!({"run": {"type": "string"}, "status": {"type": "string"}, "error": {"type": "string"}, "reason": {"type": "string"}, "code": {"type": "integer"}, "usage": {"type": "object"}, "cost": {"type": "number"}, "cost_source": {"type": "string"}, "currency": {"type": "string"}, "next": next}), &["run", "status"]), &["runs.already_running", "runs.not_approved", "runs.not_running"]),
                "runs.settle": id("End the runs of yours that cannot still be working: a process that is gone, or no step for 30 minutes (this plugin does the same for everybody at startup and every half minute)", json!({}), &[]),
                "runs.stale": clock("query", "Runs that seem to have died: their ids and nothing else about them", json!({}), &[]),
                "runs.drop": clock("command", "Stop counting a run as alive when its approval no longer stands", json!({"run": {"type": "string"}, "delegation": {"type": "string"}}), &["run"])
            }
        }))
    }

    fn bind(&self, b: &mut Bindings) {
        b.provide("actions.action", |_, _| Ok(json!({})));
        let stamp = self.stamp.clone().unwrap_or_else(|| boot_id().to_string());
        let mine = stamp.clone();
        b.op("runs.create", move |tx, i| {
            let mut body = json!({"kind": text(&i, "kind"), "ref": text(&i, "ref"), "input": i.get("input").cloned().unwrap_or(json!({})), "meta": i.get("meta").cloned().unwrap_or(json!({})), "status": "running", "started": tx.now(), "boot": mine});
            for k in ["executor", "helpers", "alone"] {
                if let Some(v) = i.get(k) {
                    body[k] = v.clone();
                }
            }
            if body["alone"] == true {
                alone(tx, &body)?;
            }
            if body.get("executor").is_some() {
                approve(tx, &mut body)?;
            } else if body.get("helpers").is_some() {
                return Err(Error::invalid("helpers", "belong to a run with an executor"));
            }
            let d = tx.create(RUNS, body)?;
            alive(tx, &d.id, &d.body)?;
            record(tx, &d, "run.started", json!({}))?;
            let mut out = json!({"run": d.id});
            if let Some(a) = d.body.get("delegation") {
                out["delegation"] = a.clone();
            }
            Ok(out)
        });
        let launcher = self.launcher.clone();
        b.outbound("runs.start", move |cx, i| {
            let slot = launcher.slot()?;
            let created = cx.call("runs.create", i.clone())?;
            let first = json!({"run": created["run"], "executor": i["executor"], "ref": text(&i, "ref"), "input": i.get("input").cloned().unwrap_or(json!({}))});
            if let Err(e) = Launcher::launch(slot, text(&created, "delegation").into(), first, false) {
                let _ = cx.call("runs.finish", json!({"run": created["run"], "status": "failed", "error": e.message}));
                return Err(e);
            }
            Ok(json!({"run": created["run"]}))
        });
        b.op("runs.startable", |tx, _| Ok(json!({"work": tx.settings().get("startable").cloned().unwrap_or(json!([]))})));
        b.outbound("runs.begin", |cx, i| {
            // whoever may only do actions must not reach every operation through a name typed here
            if !cx.settings()["startable"].as_array().into_iter().flatten().any(|w| w["executor"] == i["executor"]) {
                return Err(refused(Category::Denied, "runs.not_offered", "the operator does not offer that work"));
            }
            let input = i.get("text").map(|t| json!({"text": t})).unwrap_or(json!({}));
            cx.call("runs.start", json!({"executor": i["executor"], "ref": text(&i, "ref"), "input": input}))
        });
        let launcher = self.launcher.clone();
        b.outbound("runs.resume", move |cx, i| {
            let slot = launcher.slot()?;
            let again = cx.call("runs.reopen", json!({"run": i["run"]}))?;
            let mut first = cx.call("runs.input", json!({"run": i["run"]}))?;
            first["run"] = i["run"].clone();
            Launcher::launch(slot, text(&again, "delegation").into(), first, true)?;
            Ok(json!({"run": i["run"]}))
        });
        b.op("runs.remove", |tx, i| {
            let rf = text(&i, "ref");
            if rf.is_empty() {
                return Err(Error::invalid("ref", "is empty"));
            }
            let mut n = 0;
            loop {
                let page = tx.query(RUNS, &Query::new().eq("ref", rf).limit(100))?;
                if page.items.is_empty() {
                    break;
                }
                for mut d in page.items {
                    loop {
                        let ev = tx.query(EVENTS, &Query::new().eq("run", d.id.as_str()).limit(200))?;
                        if ev.items.is_empty() {
                            break;
                        }
                        for e in ev.items {
                            tx.delete(EVENTS, &e.id)?;
                        }
                    }
                    let approval = text(&d.body, "delegation").to_string();
                    release(tx, &d.id, &mut d.body)?;
                    tx.delete(RUNS, &d.id)?;
                    for h in helpers_of(tx, &approval)? {
                        interrupt(tx, h, ENDED_WITH)?;
                    }
                    let_go(tx, text(&d.body, "under"))?;
                    n += 1;
                }
            }
            Ok(json!({"removed": n}))
        });
        b.op("runs.erase", |tx, i| {
            let texts = words(&i["texts"]);
            if texts.iter().any(|t| t.trim().chars().count() < ERASE_MIN) {
                return Err(Error::invalid("texts", "each has at least 4 characters"));
            }
            let forms = forms(&texts);
            let runs = erase(tx, RUNS, &["input", "meta", "error"], &forms)?;
            Ok(json!({"changed": runs + erase(tx, EVENTS, &["data"], &forms)?}))
        });
        b.op("runs.reopen", |tx, i| {
            let run = text(&i, "run");
            let d = run_of(tx, run)?;
            if d.body["status"] == "running" {
                settle(tx, d)?;
            }
            let mut r = run_of(tx, run)?;
            // looked at in the transaction that changes it, so two at the same moment resume it once
            if r.body["status"] != "interrupted" || r.body.get("executor").is_none() {
                return Err(refused(Category::Conflict, "runs.not_interrupted", "only an interrupted run can be resumed"));
            }
            if r.body["alone"] == true {
                alone(tx, &r.body)?;
            }
            for k in ["finished", "reason", "under", "parent", "ended"] {
                r.body.as_object_mut().expect("a run is an object").remove(k);
            }
            r.body["status"] = json!("running");
            r.body["boot"] = json!(boot_id());
            approve(tx, &mut r.body)?;
            let d = tx.put(RUNS, run, r.body, Expect::Any)?;
            alive(tx, run, &d.body)?;
            record(tx, &d, "run.resumed", json!({}))?;
            Ok(json!({"delegation": d.body["delegation"]}))
        });
        b.op("runs.input", |tx, i| {
            let r = run_of(tx, text(&i, "run"))?;
            Ok(json!({"executor": r.body["executor"], "ref": r.body["ref"], "input": r.body["input"]}))
        });
        b.op("runs.get", |tx, i| shown(tx, &run_of(tx, text(&i, "id"))?));
        b.op("runs.list", |tx, i| {
            let want = i["limit"].as_u64().unwrap_or(500) as usize;
            let mut q = Query::new().desc("started").limit(want.max(200));
            for k in ["ref", "kind"] {
                if let Some(v) = i.get(k).and_then(|v| v.as_str()) {
                    q = q.eq(k, v);
                }
            }
            let status = i.get("status").and_then(|s| s.as_str());
            match status {
                // one that died may still be stored as running, so the limit counts what is shown, not what is stored
                Some("interrupted") => q = q.is_in("status", vec![json!("running"), json!("interrupted")]),
                Some(s) => q = q.eq("status", s),
                None => {}
            }
            if let Some(s) = i.get("since").and_then(|s| s.as_i64()) {
                q = q.gte("started", s);
            }
            let (mut runs, mut from) = (vec![], 0);
            loop {
                let page = tx.query(RUNS, &q.clone().offset(from))?.items;
                for d in &page {
                    let v = shown(tx, d)?;
                    if runs.len() < want && status.is_none_or(|s| v["status"] == s) {
                        runs.push(v);
                    }
                }
                from += page.len();
                if runs.len() >= want || page.is_empty() {
                    break;
                }
            }
            Ok(json!({"runs": runs}))
        });
        let launcher = self.launcher.clone();
        b.op("runs.status", move |tx, i| {
            let d = run_of(tx, text(&i, "run"))?;
            Ok(json!({"status": status(tx, &d)?, "stopping": launcher.stopping()}))
        });
        b.op("runs.events", |tx, i| {
            let page = tx.query(EVENTS, &Query::new().eq("run", text(&i, "run")).asc("seq").limit(5000))?;
            Ok(json!({"events": page.items.iter().map(|d| json!({"seq": d.body["seq"], "kind": d.body["kind"], "at": d.body["at"], "data": d.body["data"]})).collect::<Vec<_>>()}))
        });
        b.op("runs.settle", |tx, _| {
            let mut ended = 0;
            for d in tx.query(RUNS, &Query::new().eq("status", "running").limit(500))?.items {
                // ending one may have ended its helpers, which are in this list too
                let d = run_of(tx, &d.id)?;
                if d.body["status"] == "interrupted" || settle(tx, d)? {
                    ended += 1;
                }
            }
            Ok(json!({"ended": ended}))
        });
        b.op("runs.stale", |tx, _| {
            let old = tx.now() - IDLE_MS;
            let mut all = tx.query(LIVE, &Query::new().ne("boot", boot_id()).limit(200))?.items;
            all.extend(tx.query(LIVE, &Query::new().eq("boot", boot_id()).lt("seen", old).asc("seen").limit(200))?.items);
            Ok(json!({"runs": all.iter().map(|l| json!({"run": l.id, "delegation": l.body.get("delegation")})).collect::<Vec<_>>()}))
        });
        b.op("runs.drop", |tx, i| {
            // whatever works under the approval that ended: a follow-up may have taken the place of the run that is named. One resumed in
            // between has a new approval, and stays
            let found = match i.get("delegation") {
                Some(a) => tx.query(LIVE, &Query::new().eq("delegation", a.clone()).limit(10))?.items,
                None => tx.get(LIVE, text(&i, "run"))?.into_iter().filter(|l| l.body.get("delegation").is_none()).collect(),
            };
            for l in found {
                tx.delete(LIVE, &l.id)?;
            }
            Ok(json!({}))
        });
        b.op("runs.record", |tx, i| {
            let r = run_of(tx, text(&i, "run"))?;
            touch(tx, &r, SEEN_MS)?;
            let seq = record(tx, &r, text(&i, "kind"), i.get("data").cloned().unwrap_or(json!({})))?;
            Ok(json!({"seq": seq}))
        });
        b.op("runs.delta", |tx, i| {
            let r = run_of(tx, text(&i, "run"))?;
            touch(tx, &r, SEEN_MS)?;
            let who = tx.who().subject.clone();
            tx.emit("runs.event", Audience::subject(&who), json!({"run": text(&i, "run"), "ref": r.body["ref"], "seq": 0, "kind": "delta", "data": {"text": text(&i, "text")}}))?;
            Ok(json!({"go_on": r.body["status"] == "running"}))
        });
        b.op("runs.cancel", |tx, i| {
            let r = run_of(tx, text(&i, "run"))?;
            if r.body["status"] != "running" || settle(tx, r.clone())? {
                return Ok(json!({"cancelled": false}));
            }
            stop(tx, r)?;
            Ok(json!({"cancelled": true}))
        });
        let launcher = self.launcher.clone();
        b.op("runs.finish", move |tx, i| {
            let mut r = run_of(tx, text(&i, "run"))?;
            let within = under(tx);
            let itself = |b: &Value| within.is_some() && b["delegation"].as_str() == within.as_deref();
            let said = text(&i, "status");
            if !["done", "failed", "interrupted"].contains(&said) {
                return Err(Error::invalid("status", "is done, failed or interrupted"));
            }
            if said == "interrupted" {
                if r.body["status"] == "running" && itself(&r.body) && launcher.stopping() {
                    keep_use(&mut r.body, &i);
                    interrupt(tx, r, "the server stopped while it was running")?;
                } else if r.body.get("delegation").is_some() || r.body["status"] == "running" {
                    settle(tx, r)?;
                }
                return Ok(json!({}));
            }
            // it ended itself and named what follows: say so again to who starts it
            if let Some(n) = r.body["next"].as_str() {
                if i.get("next").is_some() {
                    return Err(refused(Category::Conflict, "runs.not_running", "this run has ended and another followed it"));
                }
                return Ok(match tx.get(RUNS, n)? {
                    Some(n) if itself(&n.body) && n.body["status"] == "running" => json!({"next": order(&n.id, &n.body)}),
                    Some(mut n) if itself(&n.body) => {
                        // stopped before it began
                        n.body["ended"] = json!(true);
                        end(tx, n)?;
                        json!({})
                    }
                    _ => json!({}),
                });
            }
            let next = i.get("next");
            if next.is_some() && !itself(&r.body) {
                return Err(not_approved("only the work of this run can start what follows it"));
            }
            if next.is_some() && r.body["status"] != "running" {
                return Err(refused(Category::Conflict, "runs.not_running", "a run that has ended is followed by nothing"));
            }
            // a run the person stopped stays stopped, but what it used before the stop is still what was spent; and one that said itself how
            // it ended while its helpers were still at work keeps that
            if r.body["status"] == "cancelled" || r.body["ended"] == true {
                keep_use(&mut r.body, &i);
                r.body["ended"] = json!(true);
                end(tx, r)?;
                return Ok(json!({}));
            }
            r.body["status"] = json!(said);
            r.body["finished"] = json!(tx.now());
            r.body["ended"] = json!(true);
            keep_use(&mut r.body, &i);
            for k in ["error", "reason", "code"] {
                if let Some(v) = i.get(k).filter(|v| !v.is_null()) {
                    r.body[k] = v.clone();
                }
            }
            record(tx, &r, if said == "done" { "run.finished" } else { "run.failed" }, json!({"error": i.get("error"), "usage": i.get("usage")}))?;
            if let Some(n) = next {
                return Ok(json!({"next": follow(tx, r, n, &stamp)?}));
            }
            end(tx, r)?;
            Ok(json!({}))
        });
    }

    fn serve(&self, ctx: ServiceContext) -> Result<Option<Box<dyn Service>>> {
        let over = Arc::new(AtomicBool::new(false));
        self.launcher.stopping.store(false, Ordering::SeqCst);
        *self.launcher.core.lock().unwrap() = Some(ctx.core.clone());
        let (launcher, flag, core) = (self.launcher.clone(), over.clone(), ctx.core);
        let clock = std::thread::Builder::new()
            .name("nuah-runs".into())
            .spawn(move || {
                let mut looked: Option<Instant> = None;
                while !flag.load(Ordering::SeqCst) {
                    if draining(&core) {
                        launcher.stopping.store(true, Ordering::SeqCst);
                    } else if looked.is_none_or(|t| t.elapsed() >= LOOK) {
                        clear(&core);
                        looked = Some(Instant::now());
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            })
            .map_err(|e| Error::internal(format!("cannot start the clock of runs: {e}")))?;
        Ok(Some(Box::new(RunsService { launcher: self.launcher.clone(), over, clock: Some(clock) })))
    }
}
