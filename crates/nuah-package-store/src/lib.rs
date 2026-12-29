// SPDX-License-Identifier: Apache-2.0
//! `@nuah/package-store`: fetches a set of packages once, keeps it while it is used, clears it. It knows no language: which command fetches
//! and what its words mean is asked of the language's own plugin. Fetching happens in a room of its own that reaches the package servers
//! and nothing else; what it made is sealed and can then only be read.
#![recursion_limit = "256"]
use base64::{engine::general_purpose::STANDARD, Engine};
use nuah_kernel::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const SETS: &str = "packages.sets";
/// Which set the names somebody asked for led to.
pub const ASKED: &str = "packages.asked";
const NEEDED: &str = "packages.needed";
const POINT: &str = "runtimes.runtime";
const DAY: i64 = 86_400_000;
/// A set that was just handed out may not have reached its room yet.
const FRESH: i64 = 10 * 60_000;
/// What the rooms of this plugin are called, so that those of an earlier life are known.
const ROOM: &str = "pkg-";
const WHY: [(&str, &str); 10] = [
    ("packages.no_runtime", "There is no such language here"),
    ("packages.invalid", "Something named is not a package"),
    ("packages.not_found", "There is no such package"),
    ("packages.no_ready_build", "The package has no ready-made build"),
    ("packages.too_new", "The version is younger than the days a package has to wait"),
    ("packages.conflict", "The packages do not go together"),
    ("packages.limit", "Fetching reached a limit"),
    ("packages.failed", "The packages could not be fetched"),
    ("packages.stopping", "The service is stopping"),
    ("packages.no_list", "There is no such list of packages, or nobody needed it for long"),
];

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn refusal(category: Category, why: &str, says: &str) -> Error {
    Error::reason(category, &format!("packages.{why}"), says)
}
fn hold<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// What goes on in this life of the program.
#[derive(Default)]
struct Busy {
    /// One at a time for each set.
    sets: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    rooms: Mutex<BTreeSet<String>>,
}
impl Busy {
    fn set(&self, set: &str) -> Arc<Mutex<()>> {
        let mut all = hold(&self.sets);
        all.retain(|_, m| Arc::strong_count(m) > 1);
        all.entry(set.into()).or_default().clone()
    }
}
#[derive(Default)]
pub struct PackageStore(Arc<Busy>);

struct Set {
    wait_days: u64,
    keep_days: i64,
    most_mb: u64,
    seconds: u64,
    disk_mb: u64,
}
fn settings(v: Value) -> Set {
    let n = |k: &str, or: u64| v[k].as_u64().unwrap_or(or);
    Set { wait_days: n("wait_days", 3), keep_days: n("keep_days", 7) as i64, most_mb: n("most_mb", 20480), seconds: n("seconds", 180), disk_mb: n("disk_mb", 3072) }
}

/// The name of something in the store, from what it is made of.
fn name_of(of: Value) -> String {
    Sha256::digest(of.to_string()).iter().map(|b| format!("{b:02x}")).collect()
}

fn ready(busy: &Busy, cx: &Outbound, i: Value) -> Result<Value> {
    let began = Instant::now();
    let runtime = cx.call_as_self("packages.runtime", json!({"id": i["runtime"]}))?;
    let answer = |s: &Value, fetched: bool| json!({"set": s["set"], "versions": s["versions"], "list": s["list"], "ms": began.elapsed().as_millis() as u64, "fetched": fetched});
    let there = |s: &Value| -> Result<bool> { Ok(s["set"].is_string() && kept(cx)?.contains(text(s, "set"))) };
    let (order, wanted) = match i["list"].as_str() {
        Some(list) => {
            // what a language of another version made does not fit any more; the list is then fetched for this one
            let set = name_of(json!([runtime["id"], runtime["version"], list]));
            let known = cx.call_as_self("packages.listed", json!({"list": list, "runtime": runtime["id"]}))?;
            (json!({"packages": [], "wait_days": 0, "lock": known["lock"]}), json!({"set": set, "packages": known["packages"], "list": list}))
        }
        None => (json!({"packages": i["packages"], "wait_days": settings(cx.settings()).wait_days}), Value::Null),
    };
    let mut plan = cx.call_as_self(text(&runtime, "fetch"), order).map_err(|e| if e.category == Category::Invalid { refusal(Category::Invalid, "invalid", &e.message) } else { e })?;
    let (one, used) = if wanted.is_null() {
        let names = name_of(json!([runtime["id"], runtime["version"], plan["packages"]]));
        plan["names"] = json!(names);
        (names.clone(), json!({"names": names}))
    } else {
        for k in ["packages", "list"] {
            plan[k] = wanted[k].clone();
        }
        (text(&wanted, "set").to_string(), json!({"set": wanted["set"]}))
    };
    let one = busy.set(&one);
    let _one = hold(&one);
    let known = cx.call_as_self("packages.used", used)?;
    if there(&known)? {
        return Ok(answer(&known, false));
    }
    let made = fetch(busy, cx, &runtime, &plan, wanted["set"].as_str())?;
    // a full store is no reason to hold back what is ready
    if let Err(e) = tidy(busy, cx) {
        cx.log(Level::Warn, "packages.not_tidied", json!({"reason": e.reason}));
    }
    Ok(answer(&made, true))
}
fn kept(cx: &Outbound) -> Result<BTreeSet<String>> {
    let sets = cx.call_as_self("walls.sets", json!({}))?;
    Ok(sets["sets"].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect())
}

/// Fetch in a room of its own. However it ends, the room and its way out are gone afterwards.
fn fetch(busy: &Busy, cx: &Outbound, runtime: &Value, plan: &Value, held: Option<&str>) -> Result<Value> {
    let room = format!("{ROOM}{}", cx.new_id());
    hold(&busy.rooms).insert(room.clone());
    let done = in_room(busy, cx, runtime, plan, held, &room);
    for op in ["walls.remove", "egress.close"] {
        let who = if op == "egress.close" { "for" } else { "room" };
        if let Err(e) = cx.call_as_self(op, json!({who: room})) {
            cx.log(Level::Warn, "packages.left_behind", json!({"room": room, "op": op, "reason": e.reason}));
        }
    }
    // from here on `tidy` may take away what is left
    hold(&busy.rooms).remove(&room);
    done
}
/// Answers what is written down of the set. `held` is the set whose place the caller holds already.
fn in_room(busy: &Busy, cx: &Outbound, runtime: &Value, plan: &Value, held: Option<&str>, room: &str) -> Result<Value> {
    let s = settings(cx.settings());
    let until = cx.now() + (s.seconds as i64 + 60) * 1000;
    let way = cx.call_as_self("egress.open", json!({"for": room, "reach": plan["reach"], "until": until}))?;
    let files = plan["files"].as_array().into_iter().flatten();
    let files: Vec<Value> = files.map(|f| json!({"name": f["name"], "data": STANDARD.encode(text(f, "text"))})).collect();
    let limits = json!({"cores": 2, "memory_mb": 1024, "ms": s.seconds * 1000, "disk_mb": s.disk_mb, "processes": 256});
    cx.call_as_self("walls.start", json!({"room": room, "command": plan["command"], "files": files, "env": plan["env"], "way_out": way, "limits": limits, "results": plan["results"]}))?;
    let (mut from, mut log) = (json!(0), String::new());
    let ended = loop {
        if cx.is_stopping() {
            return Err(refusal(Category::Unsupported, "stopping", "The service is stopping; ask again"));
        }
        let now = cx.call_as_self("walls.follow", json!({"room": room, "from": from, "wait_ms": 1000}))?;
        log += text(&now, "log");
        from = now["next"].clone();
        if now["ended"].is_object() {
            break now["ended"].clone();
        }
    };
    if let Some(limit) = ended["limit"].as_str() {
        return Err(refusal(Category::Unsupported, "limit", &format!("Fetching the packages reached the limit of {limit}")).with_params(json!({"limit": limit})));
    }
    let well = ended["code"] == 0;
    let results = if well { cx.call_as_self("walls.collect", json!({"room": room}))? } else { json!({}) };
    let read = |f: &Value| Some(json!({"name": f["name"], "text": String::from_utf8(STANDARD.decode(text(f, "data")).ok()?).ok()?}));
    let results: Vec<Value> = results["files"].as_array().into_iter().flatten().filter_map(read).collect();
    let said = cx.call_as_self(text(runtime, "read"), json!({"well": well, "log": log, "files": results}))?;
    if !said["versions"].is_object() {
        // a wrong name is the asker's; what no language understands is for whoever looks after this
        let level = if said["problem"]["kind"] == "failed" { Level::Warn } else { Level::Info };
        cx.log(level, "packages.not_fetched", json!({"runtime": runtime["id"], "packages": plan["packages"], "problem": said["problem"], "said": last(&log)}));
        return Err(problem(&said["problem"], text(runtime, "title"), s.wait_days));
    }
    let lock = said["lock"].as_str().ok_or_else(|| Error::internal("the language left no list"))?;
    let list = name_of(json!(lock));
    if plan["list"].as_str().is_some_and(|l| l != list) {
        return Err(refusal(Category::Unsupported, "failed", WHY[7].1));
    }
    // the same versions are the same set, whatever names they were asked by
    let set = name_of(json!([runtime["id"], runtime["version"], list]));
    let one = busy.set(&set);
    // nobody clears it between its files and its record
    let _one = (held != Some(&set)).then(|| hold(&one));
    let sealed = cx.call_as_self("walls.seal", json!({"room": room, "folder": runtime["folder"], "set": set}))?;
    let mut new = json!({"set": set, "list": list, "lock": lock, "runtime": runtime["id"], "packages": plan["packages"], "versions": said["versions"], "size_mb": sealed["size_mb"]});
    if plan["names"].is_string() {
        new["names"] = plan["names"].clone();
    }
    cx.call_as_self("packages.keep", new.clone())?;
    Ok(new)
}
/// The last words of a tool, for the log of whoever looks after this.
fn last(log: &str) -> String {
    let letters = log.trim().chars().count();
    log.trim().chars().skip(letters.saturating_sub(600)).collect()
}
/// One plain sentence that names the package, never a page of what a tool printed.
fn problem(p: &Value, title: &str, days: u64) -> Error {
    let name = p["package"].as_str().map_or("A package".to_string(), |n| format!("“{n}”"));
    let wait = if days > 0 { format!(" that is older than {days} days") } else { String::new() };
    let (why, says) = match text(p, "kind") {
        "not_found" => ("not_found", format!("{name} is not there for {title}, or not in a version{wait}")),
        "no_ready_build" => ("no_ready_build", format!("{name} has no ready-made build for {title}, and packages are not built here")),
        "too_new" => ("too_new", format!("{name} has no version{wait}; younger ones are not taken yet")),
        "conflict" => match p["with"].as_str() {
            Some(with) => ("conflict", format!("These packages do not go together: {name} needs another version of “{with}”")),
            None => ("conflict", "These packages do not go together".to_string()),
        },
        _ => ("failed", format!("The packages for {title} could not be fetched")),
    };
    refusal(Category::Unsupported, why, &says).with_params(json!({"package": p["package"], "with": p["with"]}))
}

/// Take away what nobody speaks of or used for long, and the longest unused while there is too much.
fn tidy(busy: &Busy, cx: &Outbound) -> Result<Value> {
    let s = settings(cx.settings());
    let rooms = cx.call_as_self("walls.rooms", json!({}))?;
    for r in rooms["rooms"].as_array().into_iter().flatten().map(|r| text(r, "room")).filter(|r| r.starts_with(ROOM)) {
        let mine = hold(&busy.rooms).contains(r);
        if let Some(e) = (!mine).then(|| cx.call_as_self("walls.remove", json!({"room": r})).err()).flatten() {
            // one that cannot go now is no reason to clear nothing
            cx.log(Level::Warn, "packages.left_behind", json!({"room": r, "op": "walls.remove", "reason": e.reason}));
        }
    }
    // in this order: a set that is finished meanwhile is either still busy or has its record
    let there = kept(cx)?;
    let working: BTreeSet<String> = hold(&busy.sets).iter().filter(|(_, m)| Arc::strong_count(m) > 1).map(|(s, _)| s.clone()).collect();
    let records = cx.call_as_self("packages.all", json!({}))?;
    let mut records: Vec<Value> = records["sets"].as_array().cloned().unwrap_or_default();
    let known: BTreeSet<&str> = records.iter().map(|r| text(r, "set")).collect();
    let mut gone = vec![];
    for set in there.iter().filter(|s| !known.contains(s.as_str()) && !working.contains(*s)) {
        gone.extend(take_away(cx, set)?);
    }
    let needed = cx.call_as_self("packages.need", json!({}))?;
    if needed["unknown"] == true {
        cx.log(Level::Warn, "packages.need_unknown", json!({}));
    }
    let needs = |r: &Value| needed["unknown"] == true || r["list"].is_string() && needed["lists"].as_array().is_some_and(|l| l.contains(&r["list"]));
    records.sort_by_key(|r| r["used"].as_i64());
    let mut size: u64 = records.iter().filter(|r| there.contains(text(r, "set"))).filter_map(|r| r["size_mb"].as_u64()).sum();
    for r in &records {
        let (set, age) = (text(r, "set"), cx.now() - r["used"].as_i64().unwrap_or(0));
        let (missing, needed) = (!there.contains(set), needs(r));
        // of what is needed only the files go, and only for room: its list brings them back
        if working.contains(set) || !(missing && !needed || age > s.keep_days * DAY && !needed || !missing && size > s.most_mb && age > FRESH) {
            continue;
        }
        let one = busy.set(set);
        let Ok(_one) = one.try_lock() else { continue };
        if !missing {
            match take_away(cx, set)? {
                Some(s) => gone.push(s),
                None => continue,
            }
            size -= r["size_mb"].as_u64().unwrap_or(0);
        }
        if !needed {
            cx.call_as_self("packages.drop", json!({"set": set}))?;
        }
    }
    Ok(json!({"gone": gone}))
}
/// The set that went, or nothing when a room uses it.
fn take_away(cx: &Outbound, set: &str) -> Result<Option<String>> {
    match cx.call_as_self("walls.forget", json!({"set": set})) {
        Ok(_) => Ok(Some(set.into())),
        Err(e) if e.reason.as_deref() == Some("walls.set_in_use") => Ok(None),
        Err(e) => Err(e),
    }
}

/// Tidies when the program starts and every hour.
struct Tidying(Arc<(Mutex<bool>, Condvar)>, Option<std::thread::JoinHandle<()>>);
impl Service for Tidying {
    fn stop(mut self: Box<Self>) {
        *hold(&self.0 .0) = true;
        self.0 .1.notify_all();
        if let Some(h) = self.1.take() {
            let _ = h.join();
        }
    }
}

impl Plugin for PackageStore {
    fn manifest(&self) -> Manifest {
        let obj = |p: Value, r: &[&str]| json!({"type": "object", "additionalProperties": false, "properties": p, "required": r});
        let (none, int) = (obj(json!({}), &[]), json!({"type": "integer", "minimum": 0, "maximum": 9_007_199_254_740_991u64}));
        let id = json!({"type": "string", "minLength": 1, "maxLength": 20});
        let set = json!({"type": "string", "minLength": 64, "maxLength": 64});
        let names = json!({"type": "array", "minItems": 1, "maxItems": 50, "items": {"type": "string", "minLength": 1, "maxLength": 200}});
        let versions = json!({"type": "object", "additionalProperties": {"type": "string"}});
        let one = json!({"set": set, "runtime": id, "packages": names, "versions": versions, "size_mb": int, "list": set, "lock": {"type": "string"}, "names": set});
        let of_one = obj(json!({"set": set}), &["set"]);
        let number = |least: u64, most: u64, or: u64, title: &str, about: &str| json!({"type": "integer", "minimum": least, "maximum": most, "default": or, "title": title, "description": about, "x-tier": "owner", "x-apply": "live"});
        let reasons: serde_json::Map<String, Value> = WHY.iter().map(|w| (w.0.to_string(), json!(w.1))).collect();
        let changes = |what: &str| json!({"changes": what, "recovery": "irreversible", "retry": "safe"});
        serde_json::from_value(json!({
            "manifest": 2, "id": "@nuah/package-store", "publisher": "nuah", "version": "0.2.0", "name": "Package store", "namespaces": ["packages"],
            "description": "Fetches the packages foreign code needs once, keeps them while they are used, and clears them",
            "requires": {"capabilities": [format!("call:{POINT}"), "serve"], "extension_points": ["runtimes.runtime@^1", "packages.needed@^1"]},
            "defines": {"extension_points": {NEEDED: {"policy": "many", "version": "1.0.0", "on_failure": "report", "input": none, "output": obj(json!({"lists": {"type": "array", "items": set}}), &["lists"]),
                "description": "The lists a plugin needs for longer than they are used: they are kept until nobody names them. While one that answers cannot be asked, nothing is cleared for its age"}}},
            "imports": {
                "walls": {"plugin": "@nuah/walls", "version": ">=0.1.0, <1.0.0", "operations": ["walls.start", "walls.follow", "walls.collect", "walls.remove", "walls.rooms", "walls.seal", "walls.sets", "walls.forget"]},
                "egress": {"plugin": "@nuah/egress", "version": ">=0.1.0, <1.0.0", "operations": ["egress.open", "egress.close"]}},
            "settings_schema": obj(json!({
                "wait_days": number(0, 365, 3, "Days a new version waits", "A version younger than this is not taken. 0 takes everything"),
                "keep_days": number(1, 3650, 7, "Days an unused set stays", "Counted from its last use"),
                "most_mb": number(1, 10_000_000, 20480, "Largest store in MB", "Above it, the sets unused for longest go first"),
                "seconds": number(1, 3600, 180, "Seconds for fetching", "Fetching one set ends after this"),
                "disk_mb": number(1, 1_000_000, 3072, "Disk for fetching in MB", "Fetching one set may take this much, the packed files too")}), &[]),
            "permissions": {
                "packages.fetch": {"description": "Have packages fetched (only plugins that have checked whose wish it is)", "default": ["plugin:@nuah/code-runs"]},
                "packages.see": {"description": "See which package sets are kept", "default": ["admin"]},
                "packages.clear": {"description": "Clear what is not used any more", "default": ["admin", "plugin:@nuah/package-store"]},
                "packages.write": {"description": "Write down what the store holds (only this plugin)", "default": ["plugin:@nuah/package-store"]}},
            "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/packages.json")).expect("the schema file is JSON")},
            "operations": {
                "packages.ready": {"kind": "outbound", "permission": "packages.fetch", "description": "The set with these `packages`, or with exactly those of an earlier `list`; fetched now if it is not kept already. `set` is its name for a room, `versions` what is in it, `list` brings the same files again",
                    "input": obj(json!({"runtime": id, "packages": names, "list": set}), &["runtime"]), "output": obj(json!({"set": set, "versions": versions, "list": set, "ms": int, "fetched": {"type": "boolean"}}), &["set", "versions", "list", "ms", "fetched"]),
                    "effects": {"changes": "Keeps a set of packages", "external": "Fetches from the package servers of the language", "recovery": "irreversible", "retry": "safe", "cancel": "finishes"}, "reasons": reasons},
                "packages.list": {"kind": "query", "permission": "packages.see", "description": "The package sets that are kept, last used first, and until when", "input": none,
                    "output": obj(json!({"sets": {"type": "array", "items": obj(json!({"runtime": id, "packages": names, "versions": versions, "size_mb": int, "used": int, "kept_until": int}), &["runtime", "packages", "versions", "size_mb", "used", "kept_until"])}}), &["sets"])},
                "packages.tidy": {"kind": "outbound", "permission": "packages.clear", "description": "Clear the sets nobody used for long, now. It also happens every hour", "input": none, "output": obj(json!({"gone": {"type": "array", "items": {"type": "string"}}}), &["gone"]),
                    "effects": {"changes": "Deletes package sets that no room uses", "external": "Asks the program that keeps them", "recovery": "irreversible", "retry": "safe", "cancel": "finishes"}},
                "packages.runtime": {"kind": "query", "permission": "packages.write", "description": "The language of this name", "input": obj(json!({"id": id}), &["id"]), "output": {"type": "object", "additionalProperties": true}, "reasons": {"packages.no_runtime": WHY[0].1}},
                "packages.all": {"kind": "query", "permission": "packages.write", "description": "Every record", "input": none, "output": obj(json!({"sets": {"type": "array", "items": obj(json!({"set": set, "used": int, "size_mb": int, "list": set}), &["set", "used", "size_mb"])}}), &["sets"])},
                "packages.used": {"kind": "command", "permission": "packages.write", "description": "Write down that a set is used now, by its own name or by the names of what was asked for, and say what is in it if it is known", "input": obj(json!({"set": set, "names": set}), &[]), "output": obj(json!({"set": set, "versions": versions, "list": set}), &[]), "effects": changes("When the set was last used")},
                "packages.keep": {"kind": "command", "permission": "packages.write", "description": "Write down a new set", "input": obj(one, &["set", "runtime", "packages", "versions", "size_mb", "list", "lock"]), "output": none, "effects": changes("Adds a record")},
                "packages.listed": {"kind": "query", "permission": "packages.write", "description": "What a list holds", "input": obj(json!({"list": set, "runtime": id}), &["list", "runtime"]), "output": obj(json!({"lock": {"type": "string"}, "packages": names}), &["lock", "packages"]), "reasons": {"packages.no_list": WHY[9].1}},
                "packages.need": {"kind": "query", "permission": "packages.write", "description": "The lists other plugins need, or that one of them could not be asked", "input": none, "output": obj(json!({"lists": {"type": "array", "items": set}, "unknown": {"type": "boolean"}}), &["lists", "unknown"])},
                "packages.drop": {"kind": "command", "permission": "packages.write", "description": "Remove the record of a set that is gone", "input": of_one, "output": none, "effects": changes("Removes a record")}
            }
        }))
        .expect("a valid manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        let busy = self.0.clone();
        b.outbound("packages.ready", move |cx, i| ready(&busy, cx, i));
        let busy = self.0.clone();
        b.outbound("packages.tidy", move |cx, _| tidy(&busy, cx));
        b.op("packages.runtime", |tx, i| {
            let found = nuah_runtimes::find(tx, text(&i, "id"))?;
            found.ok_or_else(|| refusal(Category::Invalid, "no_runtime", &format!("“{}” is not a language here", text(&i, "id"))))
        });
        b.op("packages.used", |tx, i| {
            let mut set = i["set"].as_str().map(String::from);
            if let Some(names) = i["names"].as_str() {
                let Some(mut a) = tx.get(ASKED, names)? else { return Ok(json!({})) };
                // nobody asked for these names for long: what they mean is looked up anew
                if tx.now() - a.body["at"].as_i64().unwrap_or(0) > settings(tx.settings()).keep_days * DAY {
                    return Ok(json!({}));
                }
                a.body["at"] = json!(tx.now());
                set = a.body["set"].as_str().map(String::from);
                tx.put(ASKED, names, a.body, Expect::Any)?;
            }
            let Some(mut d) = set.map(|s| tx.get(SETS, &s)).transpose()?.flatten() else { return Ok(json!({})) };
            d.body["used"] = json!(tx.now());
            let known = json!({"set": d.id, "versions": d.body["versions"], "list": d.body["list"]});
            tx.put(SETS, &d.id, d.body, Expect::Any)?;
            Ok(known)
        });
        b.op("packages.keep", |tx, mut i| {
            let set = text(&i, "set").to_string();
            let names = i.as_object_mut().and_then(|o| {
                o.remove("set");
                o.remove("names")
            });
            (i["made"], i["used"]) = (json!(tx.now()), json!(tx.now()));
            tx.put(SETS, &set, i, Expect::Any)?;
            if let Some(n) = names.as_ref().and_then(Value::as_str) {
                tx.put(ASKED, n, json!({"set": set, "at": tx.now()}), Expect::Any)?;
            }
            Ok(json!({}))
        });
        b.op("packages.drop", |tx, i| {
            tx.delete(SETS, text(&i, "set"))?;
            Ok(json!({}))
        });
        b.op("packages.listed", |tx, i| {
            let found = tx.query(SETS, &Query::new().eq("list", text(&i, "list")).limit(10))?.items;
            let one = found.into_iter().find(|d| d.body["runtime"] == i["runtime"]).ok_or_else(|| refusal(Category::NotFound, "no_list", WHY[9].1))?;
            Ok(json!({"lock": one.body["lock"], "packages": one.body["packages"]}))
        });
        b.op("packages.need", |tx, _| {
            let all = tx.extension_call(NEEDED, json!({}))?;
            let all = all.as_array().cloned().unwrap_or_default();
            let lists: BTreeSet<String> = all.iter().flat_map(|a| a["output"]["lists"].as_array().into_iter().flatten()).filter_map(|l| l.as_str().map(String::from)).collect();
            Ok(json!({"lists": lists, "unknown": all.iter().any(|a| a["ok"] != true)}))
        });
        b.op("packages.all", |tx, _| Ok(json!({"sets": all(tx)?.iter().map(|d| {
            let mut v = json!({"set": d.id, "used": d.body["used"], "size_mb": d.body["size_mb"]});
            if d.body["list"].is_string() {
                v["list"] = d.body["list"].clone();
            }
            v
        }).collect::<Vec<_>>()})));
        b.op("packages.list", |tx, _| {
            let days = settings(tx.settings()).keep_days;
            let mut sets = all(tx)?;
            sets.sort_by_key(|d| std::cmp::Reverse(d.body["used"].as_i64()));
            let show = |d: &Doc| {
                let mut v = d.body.clone();
                for k in ["made", "list", "lock"] {
                    v.as_object_mut().map(|o| o.remove(k));
                }
                v["kept_until"] = json!(v["used"].as_i64().unwrap_or(0) + days * DAY);
                v
            };
            Ok(json!({"sets": sets.iter().map(show).collect::<Vec<_>>()}))
        });
    }

    fn serve(&self, ctx: ServiceContext) -> Result<Option<Box<dyn Service>>> {
        let stop = Arc::new((Mutex::new(false), Condvar::new()));
        let theirs = stop.clone();
        let run = move || {
            let mut over = hold(&theirs.0);
            while !*over {
                drop(over);
                // what it could not do is tried again in an hour; the operation logs why
                let _ = ctx.core.call_as_self("packages.tidy", json!({}));
                over = hold(&theirs.0);
                if !*over {
                    over = theirs.1.wait_timeout(over, Duration::from_secs(3600)).unwrap_or_else(|e| e.into_inner()).0;
                }
            }
        };
        let handle = std::thread::Builder::new().name("nuah-package-store".into()).spawn(run);
        let handle = handle.map_err(|e| Error::internal(format!("cannot start tidying: {e}")))?;
        Ok(Some(Box::new(Tidying(stop, Some(handle)))))
    }
}

fn all(tx: &Tx) -> Result<Vec<Doc>> {
    let (mut out, mut q) = (vec![], Query::default());
    loop {
        let page = tx.query(SETS, &q)?;
        out.extend(page.items);
        match page.next {
            Some(n) => q.offset = n,
            None => return Ok(out),
        }
    }
}
