// SPDX-License-Identifier: Apache-2.0
//! `@nuah/picture-studio`: a person's pictures as projects and versions. The pictures are the person's files; the studio keeps which belong
//! together and how they came to be. A run is a new revision and nothing is overwritten.
//!
//! The platform repeats no outside work by key, so the studio keeps a run of its own: written down before the maker is asked, and looked at
//! before anything is asked for again under the same key.
//!
//! Pictures kept elsewhere before can be brought in by the one plugin an operator named. What belongs to a person can only be written as
//! that person, so the mover first gets a pass for them as itself, and then writes as them with it. Without a pass nobody brings in anything.
use super::*;

const PROJECTS: &str = "studio.projects";
const REVISIONS: &str = "studio.revisions";
const RUNS: &str = "studio.runs";
const PASSES: &str = "studio.passes";
const MOVED: &str = "studio.moved";
/// Where the files of a run say they came from, so they are found again when the run was cut off.
const SOURCE: &str = "studio.run";
const MAX_REVISIONS: u64 = 1000;
/// A run that says nothing for this long lost its end. Longer than a maker may take.
const LOST_MS: i64 = 15 * 60 * 1000;
const KEEP_MS: i64 = 30 * 24 * 60 * 60 * 1000;
/// How long a mover may write for one person before it asks again.
const PASS_MS: i64 = 60 * 60 * 1000;
/// From this many pictures at once the person is asked first, unless an administrator says otherwise.
const CONFIRM_FROM: u64 = 5;

pub struct PictureStudio;

fn refuse(category: Category, reason: &str, message: &str) -> Error {
    Error::reason(category, &format!("studio.{reason}"), message)
}

/// A title from what was asked for: its first line.
fn title_of(said: &str) -> String {
    let t: String = said.trim().lines().next().unwrap_or("").trim().chars().take(80).collect();
    if t.is_empty() { "Untitled".into() } else { t }
}

fn find(tx: &Tx, collection: &str, id: &str, what: &str) -> Result<Doc> {
    tx.get(collection, id)?.filter(|d| !d.deleted).ok_or_else(|| Error::not_found(what))
}

/// A project of this person. One that is still being brought in is not there yet.
fn project(tx: &Tx, id: &str) -> Result<Doc> {
    find(tx, PROJECTS, id, "project").and_then(|d| if d.body["ready"] == true { Ok(d) } else { Err(Error::not_found("project")) })
}

/// The fields of a document that are there, under their own names.
fn some(d: &Doc, keys: &[&str]) -> Value {
    let mut v = json!({"id": d.id});
    for k in keys.iter().filter(|k| !d.body[**k].is_null()) {
        v[*k] = d.body[*k].clone();
    }
    v
}

fn summary(d: &Doc) -> Value {
    let mut v = some(d, &["title", "model", "created", "updated"]);
    v["favourite"] = json!(d.body["favourite"] == true);
    v["revisions"] = json!(d.body["count"].as_u64().unwrap_or(0));
    v["cover"] = d.body["chosen"].as_str().or(d.body["latest"].as_str()).map_or(Value::Null, |f| json!(f));
    v
}

fn revision(d: &Doc) -> Value {
    some(d, &["project", "n", "parent", "files", "from", "mask", "marks", "origin", "prompt", "model", "size", "options", "cost", "accepted", "created"])
}

fn change(tx: &mut Tx, id: &str, with: impl FnOnce(&mut Value)) -> Result<Value> {
    let mut d = project(tx, id)?;
    with(&mut d.body);
    d.body["updated"] = json!(tx.now());
    Ok(summary(&tx.put(PROJECTS, id, d.body, Expect::Rev(d.rev))?))
}

fn new_project(tx: &mut Tx, title: &str) -> Result<Doc> {
    let now = tx.now();
    tx.create(PROJECTS, json!({"title": title_of(title), "favourite": false, "ready": true, "count": 0, "created": now, "updated": now}))
}

/// Every document a query finds, page by page.
fn all(tx: &Tx, collection: &str, q: Query) -> Result<Vec<Doc>> {
    let (mut out, mut from) = (vec![], Some(0));
    while let Some(n) = from {
        let page = tx.query(collection, &q.clone().limit(1000).offset(n))?;
        out.extend(page.items);
        from = page.next;
    }
    Ok(out)
}

/// The state of a run as it is now.
fn state(d: &Doc, now: Millis) -> &str {
    match text(&d.body, "state") {
        "running" | "answered" if now - d.body["created"].as_i64().unwrap_or(now) > LOST_MS => "lost",
        s => s,
    }
}

/// What became of a run, or of the one that was made in its place.
fn became(tx: &Tx, mut d: Doc) -> Result<Value> {
    while let Some(next) = d.body["next"].as_str() {
        let Some(n) = tx.get(RUNS, next)? else { break };
        d = n;
    }
    Ok(json!({"run": d.id, "state": state(&d, tx.now()), "revision": d.body["revision"]}))
}

/// How the picture is made: what was asked for, and for a further version what it does not say, taken from the one before. Options belong
/// to a model, so they go along only while the model stays and nothing else was chosen.
fn how(asked: &Value, parent: Option<&Doc>) -> Value {
    let mut out = json!({});
    for k in ["model", "size", "options"].into_iter().filter(|k| !asked[*k].is_null()) {
        out[k] = asked[k].clone();
    }
    let Some(p) = parent.map(|p| &p.body).filter(|p| p["model"].is_string()) else { return out };
    if out["model"].is_null() {
        out["model"] = p["model"].clone();
    }
    if out["model"] == p["model"] && out["size"].is_null() && out["options"].is_null() {
        for k in ["size", "options"].into_iter().filter(|k| !p[*k].is_null()) {
            out[k] = p[k].clone();
        }
    }
    out.as_object_mut().map(|o| o.retain(|_, v| !v.is_null()));
    out
}

/// Write down that a run starts, or say what became of the one with this key. With `again` it takes the place of a run that never ended
/// well: of two who ask for that at once, one starts it and the other hears of it.
fn begin(tx: &mut Tx, i: &Value) -> Result<Value> {
    let (key, now) = (text(i, "key"), tx.now());
    let before = i["again"].as_str().map(|r| find(tx, RUNS, r, "run")).transpose()?;
    if let Some(d) = &before {
        if d.body["away"] == true {
            return Err(Error::not_found("run"));
        }
        let was = became(tx, d.clone())?;
        if was["run"] != d.id.as_str() || !["lost", "maybe_paid", "not_kept"].contains(&text(&was, "state")) {
            return Ok(was);
        }
    }
    let asked = before.as_ref().map_or(&i["asked"], |d| &d.body["asked"]).clone();
    if asked["prompt"].is_null() {
        return Err(Error::invalid("asked", "is needed"));
    }
    if !key.is_empty() {
        if let Some(d) = tx.query(RUNS, &Query::new().eq("key", key).limit(1))?.items.into_iter().next() {
            if d.body["asked"] != asked {
                return Err(refuse(Category::Conflict, "key_used", "this key was used for another picture"));
            }
            return became(tx, d);
        }
    }
    if let Some(p) = asked["project"].as_str() {
        if project(tx, p)?.body["count"].as_u64().unwrap_or(0) >= MAX_REVISIONS {
            return Err(refuse(Category::Conflict, "full", "this project holds as many versions as a project can"));
        }
    }
    let parent = asked["parent"].as_str().map(|r| find(tx, REVISIONS, r, "version")).transpose()?;
    if let Some(p) = &parent {
        project(tx, text(&p.body, "project"))?;
    }
    for old in tx.query(RUNS, &Query::new().lt("expires", now).limit(100))?.items {
        tx.delete(RUNS, &old.id)?;
    }
    let how = how(&asked, parent.as_ref());
    let mut order = json!({"prompt": asked["prompt"]});
    for (from, k) in [(&asked, "count"), (&asked, "from"), (&asked, "mask"), (&asked, "marks"), (&how, "model"), (&how, "size"), (&how, "options")] {
        if !from[k].is_null() {
            order[k] = from[k].clone();
        }
    }
    let mut body = json!({"asked": asked, "how": how, "state": "running", "created": now, "expires": now + KEEP_MS});
    if !key.is_empty() {
        body["key"] = json!(key);
    }
    if let Some(d) = &before {
        body["before"] = json!(d.id);
    }
    let run = tx.create(RUNS, body)?;
    if let Some(mut d) = before {
        d.body["next"] = json!(run.id);
        tx.put(RUNS, &d.id, d.body, Expect::Rev(d.rev))?;
    }
    Ok(json!({"run": run.id, "state": "new", "order": order}))
}

/// Take a run that ended badly out of the person's sight for good, with those it stood in for. It stays written down until its time is over,
/// so its key still says that it may have been paid.
fn dismiss(tx: &mut Tx, id: &str) -> Result<Value> {
    let d = find(tx, RUNS, id, "run")?;
    match state(&d, tx.now()) {
        "running" | "answered" => return Err(refuse(Category::Conflict, "running", "this picture is still being made")),
        "done" => return Err(refuse(Category::Conflict, "already_kept", "this one is already kept")),
        _ => {}
    }
    let mut at = Some(d);
    while let Some(mut d) = at.filter(|d| d.body["away"] != true) {
        d.body["away"] = json!(true);
        at = d.body["before"].as_str().map(|b| tx.get(RUNS, b)).transpose()?.flatten();
        tx.put(RUNS, &d.id, d.body, Expect::Rev(d.rev))?;
    }
    Ok(json!({}))
}

/// Files become a revision: an upload, or what a run made. A project that is gone by then is started anew, so nothing paid for is lost.
fn add(tx: &mut Tx, i: &Value) -> Result<Value> {
    let run = i["run"].as_str().map(|r| find(tx, RUNS, r, "run")).transpose()?;
    if run.as_ref().is_some_and(|r| r.body["state"] == "done") {
        return Err(refuse(Category::Conflict, "already_kept", "this one is already kept"));
    }
    for f in i["files"].as_array().into_iter().flatten() {
        if tx.import("files", "files.info", json!({"id": f}))?["kind"] != "image" {
            return Err(refuse(Category::Invalid, "not_a_picture", "only pictures go in a project"));
        }
    }
    let asked = run.as_ref().map(|r| r.body["asked"].clone()).unwrap_or(json!({}));
    let title = [text(i, "title"), text(&asked, "title"), text(&asked, "prompt")].into_iter().find(|t| !t.trim().is_empty()).unwrap_or("").to_string();
    let named = i["project"].as_str().or(asked["project"].as_str());
    let old = match named {
        Some(p) => tx.get(PROJECTS, p)?.filter(|d| d.body["ready"] == true),
        None => None,
    };
    if named.is_some() && old.is_none() && run.is_none() {
        return Err(Error::not_found("project"));
    }
    let mut p = match old {
        Some(p) => p,
        None => new_project(tx, &title)?,
    };
    let (now, n) = (tx.now(), p.body["count"].as_u64().unwrap_or(0) + 1);
    if run.is_none() && n > MAX_REVISIONS {
        return Err(refuse(Category::Conflict, "full", "this project holds as many versions as a project can"));
    }
    let mut body = json!({"project": p.id, "n": n, "files": i["files"], "origin": if run.is_some() { "made" } else { "added" }, "created": now});
    for k in ["prompt", "from", "mask", "marks", "parent"] {
        if !asked[k].is_null() {
            body[k] = asked[k].clone();
        }
    }
    for k in ["size", "options"] {
        if let Some(v) = run.as_ref().map(|r| &r.body["how"][k]).filter(|v| !v.is_null()) {
            body[k] = v.clone();
        }
    }
    for k in ["model", "cost"] {
        if let Some(v) = run.as_ref().map(|r| &r.body[k]).filter(|v| !v.is_null()) {
            body[k] = v.clone();
        }
    }
    let r = tx.create(REVISIONS, body)?;
    if text(&p.body, "title") == "Untitled" {
        p.body["title"] = json!(title_of(&title));
    }
    p.body["latest"] = i["files"][0].clone();
    if !r.body["model"].is_null() {
        p.body["model"] = r.body["model"].clone();
    }
    p.body["count"] = json!(n);
    p.body["updated"] = json!(now);
    tx.put(PROJECTS, &p.id, p.body, Expect::Rev(p.rev))?;
    if let Some(mut run) = run {
        run.body["state"] = json!("done");
        run.body["revision"] = json!(r.id);
        tx.put(RUNS, &run.id, run.body, Expect::Rev(run.rev))?;
    }
    Ok(json!({"project": p.id, "revision": revision(&r)}))
}

/// Let the plugin that asks write for the person it works for, for a while. Who that person is comes from the platform.
fn admit(tx: &mut Tx) -> Result<Value> {
    let who = tx.who().clone();
    let Some(person) = who.acting_for else {
        return Err(refuse(Category::Denied, "not_admitted", "only a plugin that works for a person can bring in their pictures"));
    };
    let now = tx.now();
    for old in tx.query(PASSES, &Query::new().lt("until", now).limit(100))?.items {
        tx.delete(PASSES, &old.id)?;
    }
    let d = tx.create(PASSES, json!({"person": person, "by": who.subject, "until": now + PASS_MS}))?;
    Ok(json!({"pass": d.id, "until": now + PASS_MS}))
}

/// Bring in projects kept elsewhere, with their ids and times. What is here already is left as it is, so every step can be repeated, and a
/// project that came in whole never comes back after the person deleted it.
fn bring(tx: &mut Tx, i: &Value) -> Result<Value> {
    let pass = tx.get(PASSES, text(i, "pass"))?;
    if !pass.is_some_and(|p| p.body["person"] == tx.who().subject.as_str() && p.body["until"].as_i64().is_some_and(|u| u >= tx.now())) {
        return Err(refuse(Category::Denied, "not_admitted", "only the plugin an administrator named can bring in pictures"));
    }
    let (mut projects, mut revisions, mut known, mut missing) = (0, 0, 0, vec![]);
    for p in i["projects"].as_array().into_iter().flatten() {
        let id = text(p, "id");
        let mark = tx.get(MOVED, id)?;
        if mark.as_ref().is_some_and(|m| m.body["whole"] == true) {
            known += 1;
            continue;
        }
        let whole = p["more"] != true;
        let mut d = match &mark {
            Some(_) => find(tx, PROJECTS, id, "project")?,
            // an id that is taken belongs to something else, and nothing is written over
            None => tx.put(PROJECTS, id, json!({"title": if text(p, "title").trim().is_empty() { "Untitled" } else { text(p, "title").trim() }, "favourite": p["favourite"] == true, "ready": false, "count": 0, "created": p["created"], "updated": p["updated"]}), Expect::Absent)?,
        };
        for r in p["revisions"].as_array().into_iter().flatten() {
            if tx.get(REVISIONS, text(r, "id"))?.is_some() {
                continue;
            }
            let mut files = vec![];
            for f in r["files"].as_array().into_iter().flatten() {
                match tx.import("files", "files.info", json!({"id": f})) {
                    Ok(_) => files.push(f.clone()),
                    Err(e) if e.category == Category::NotFound => missing.push(json!({"revision": r["id"], "file": f})),
                    Err(e) => return Err(e),
                }
            }
            let n = d.body["count"].as_u64().unwrap_or(0) + 1;
            if n > MAX_REVISIONS {
                return Err(refuse(Category::Conflict, "full", "this project holds as many versions as a project can"));
            }
            let mut body = r.clone();
            body.as_object_mut().map(|o| (o.remove("id"), o.remove("accepted")));
            body["project"] = json!(id);
            body["n"] = json!(n);
            body["origin"] = json!(r["origin"].as_str().unwrap_or("made"));
            if files.contains(&r["accepted"]) {
                body["accepted"] = r["accepted"].clone();
                d.body["chosen"] = r["accepted"].clone();
            }
            if let Some(f) = files.first() {
                d.body["latest"] = f.clone();
            }
            body["files"] = json!(files);
            if !r["model"].is_null() {
                d.body["model"] = r["model"].clone();
            }
            d.body["count"] = json!(n);
            tx.put(REVISIONS, text(r, "id"), body, Expect::Absent)?;
            revisions += 1;
        }
        d.body["ready"] = json!(whole);
        tx.put(PROJECTS, id, d.body, Expect::Rev(d.rev))?;
        tx.put(MOVED, id, json!({"whole": whole, "at": tx.now()}), mark.map_or(Expect::Absent, |m| Expect::Rev(m.rev)))?;
        projects += usize::from(whole);
    }
    Ok(json!({"projects": projects, "revisions": revisions, "known": known, "missing": missing}))
}

/// One of the person's files, whole, as a picture to start from.
fn read(cx: &Outbound, id: &Value) -> Result<Value> {
    let (mut bytes, mut n, mut pieces) = (vec![], 0, 1);
    while n < pieces {
        let p = cx.import("files", "files.read", json!({"id": id, "index": n}))?;
        pieces = p["pieces"].as_u64().unwrap_or(1);
        bytes.extend(decode(text(&p, "data")).unwrap_or_default());
        n += 1;
        if bytes.len() > MAX_PICTURE {
            break;
        }
    }
    Ok(json!({"mime": picture_type(&bytes).unwrap_or(""), "data": encode(&bytes)}))
}

/// Put a picture among the person's files. One that does not fit leaves nothing behind.
fn keep(cx: &Outbound, run: &str, n: usize, picture: &Value) -> Result<Value> {
    let bytes = decode(text(picture, "data")).unwrap_or_default();
    let mime = text(picture, "mime");
    let name = format!("picture-{}-{}.{}", cx.now(), n + 1, mime.rsplit('/').next().unwrap_or("png"));
    let up = cx.import("files", "files.start", json!({"name": name, "type": mime, "source": {"kind": SOURCE, "id": run}}))?;
    let piece = up["piece_bytes"].as_u64().unwrap_or(1 << 20).max(1) as usize;
    let done = bytes
        .chunks(piece)
        .enumerate()
        .try_for_each(|(k, c)| cx.import("files", "files.append", json!({"id": up["id"], "index": k, "data": encode(c)})).map(|_| ()))
        .and_then(|_| cx.import("files", "files.finish", json!({"id": up["id"]})));
    if done.is_err() {
        // what cannot be removed now is an upload nobody finished, which the files clear away
        let _ = cx.import("files", "files.delete", json!({"id": up["id"]}));
    }
    done.map(|f| f["id"].clone())
}

fn maker_there(cx: &Outbound) -> Result<()> {
    cx.provider("pictures").map(|_| ()).ok_or_else(|| free("studio.no_maker", "nothing here makes pictures; you can still add your own"))
}

fn make(cx: &Outbound, i: &Value) -> Result<Value> {
    maker_there(cx)?;
    let mut asked = i.clone();
    let mut take = |k: &str| asked.as_object_mut().and_then(|o| o.remove(k)).unwrap_or(Value::Null);
    let (key, sure) = (take("key"), take("confirm") == true);
    enough(cx, i["count"].as_u64().unwrap_or(1), sure)?;
    let begun = cx.call("studio.begin", json!({"key": text(&json!({"key": key}), "key"), "asked": asked}))?;
    go_on(cx, &begun)
}

/// Many pictures at once cost many times as much, so they are made only when the person said so.
fn enough(cx: &Outbound, count: u64, sure: bool) -> Result<()> {
    let from = cx.settings()["confirm_from"].as_u64().unwrap_or(CONFIRM_FROM);
    if count >= from && !sure {
        let mut e = free("studio.confirm", "this makes many pictures at once; say that you want them all");
        e.params["count"] = json!(count);
        return Err(e);
    }
    Ok(())
}

/// Make once more what may have been paid for already. The person asked for exactly that, by naming the run.
fn again(cx: &Outbound, i: &Value) -> Result<Value> {
    maker_there(cx)?;
    let runs = cx.call("studio.runs", json!({}))?;
    if let Some(d) = runs["runs"].as_array().into_iter().flatten().find(|r| r["id"] == i["run"]) {
        if let Some(found) = arrived(cx, text(i, "run"), text(d, "state"))? {
            return Ok(found);
        }
        enough(cx, d["asked"]["count"].as_u64().unwrap_or(1), i["confirm"] == true)?;
    }
    let begun = cx.call("studio.begin", json!({"again": i["run"]}))?;
    go_on(cx, &begun)
}

/// The pictures of a run that was cut off, when they reached the person's files after all: they become its version now.
fn arrived(cx: &Outbound, run: &str, was: &str) -> Result<Option<Value>> {
    if !["lost", "maybe_paid", "not_kept"].contains(&was) {
        return Ok(None);
    }
    let found = cx.import("files", "files.list", json!({"source": {"kind": SOURCE, "id": run}}))?;
    let files: Vec<&Value> = found["files"].as_array().into_iter().flatten().map(|f| &f["id"]).collect();
    if files.is_empty() {
        return Ok(None);
    }
    let r = cx.call("studio.add", json!({"run": run, "files": files}))?;
    Ok(Some(json!({"run": run, "kept": true, "repeated": true, "project": r["project"], "revision": r["revision"]})))
}

/// Make the picture of a run that just began, or answer with what became of it.
fn go_on(cx: &Outbound, begun: &Value) -> Result<Value> {
    let run = text(begun, "run");
    match text(begun, "state") {
        "new" => {}
        "done" => {
            let r = cx.call("studio.revision", json!({"id": begun["revision"]}))?;
            return Ok(json!({"run": run, "kept": true, "repeated": true, "project": r["project"], "revision": r}));
        }
        "running" | "answered" => return Err(refuse(Category::Conflict, "running", "this picture is still being made")),
        was => {
            // before anything is made again: did it reach the person's files after all?
            if let Some(found) = arrived(cx, run, was)? {
                return Ok(found);
            }
            let mut e = if was == "not_kept" {
                refuse(Category::Conflict, "not_kept", "this was made and handed over, but there was no way to keep it; add the pictures you were given")
            } else {
                refuse(Category::Conflict, "maybe_paid", "this may have been made and paid for, but it never arrived; make it again only if you accept to pay twice")
            };
            e.params = json!({"run": run});
            return Err(e);
        }
    }
    let note = |state: &str, why: &str, more: &Value| -> Result<()> {
        let mut n = json!({"run": run, "state": state, "why": why});
        for k in ["model", "cost"] {
            if !more[k].is_null() {
                n[k] = more[k].clone();
            }
        }
        cx.call("studio.note", n).map(|_| ())
    };
    let mut order = begun["order"].clone();
    let filled = || -> Result<Value> {
        let from = order["from"].as_array().into_iter().flatten().map(|f| read(cx, f)).collect::<Result<Vec<Value>>>()?;
        order["from"] = json!(from);
        for k in ["mask", "marks"] {
            if order[k].is_string() {
                order[k] = read(cx, &order[k])?;
            }
        }
        Ok(order)
    }();
    let made = match filled.map_err(|e| charged(e, json!(false))).and_then(|order| cx.import("pictures", "pictures.make", order)) {
        Ok(m) => m,
        Err(e) => {
            // without a word about it the call was stopped before the maker was asked
            let spent = !(e.params["charged"].is_null() || e.params["charged"] == false);
            let _ = note(if spent { "maybe_paid" } else { "free" }, e.reason.as_deref().unwrap_or(&e.key), &e.params);
            return Err(e);
        }
    };
    // from here it is paid for: whatever goes wrong, the person gets the pictures
    let noted = note("answered", "", &made);
    let (mut files, mut unkept, mut why) = (vec![], vec![], String::new());
    let mut stop = |e: Error| why = e.reason.unwrap_or(e.key);
    for (n, p) in made["pictures"].as_array().into_iter().flatten().enumerate() {
        match keep(cx, run, n, p) {
            Ok(f) => files.push(f),
            Err(e) => {
                stop(e);
                unkept.push(p.clone());
            }
        }
    }
    let mut out = json!({"run": run, "kept": unkept.is_empty(), "left_out": made["left_out"]});
    if !files.is_empty() {
        match cx.call("studio.add", json!({"run": run, "files": files})) {
            Ok(r) => {
                out["project"] = r["project"].clone();
                out["revision"] = r["revision"].clone();
            }
            // they are among the files, and asking again under the key finds them there
            Err(e) => {
                stop(e);
                out["kept"] = json!(false);
                out["files"] = json!(files);
            }
        }
    }
    if out["revision"].is_null() {
        if let Err(e) = noted.and_then(|_| note("not_kept", &why, &Value::Null)) {
            cx.log(Level::Error, "studio.not_noted", json!({"error": e.message}));
        }
    }
    if !made["cost"].is_null() {
        out["cost"] = made["cost"].clone();
    }
    if out["kept"] == false {
        out["why"] = json!(why);
        out["pictures"] = json!(unkept);
    }
    Ok(out)
}

impl Plugin for PictureStudio {
    fn manifest(&self) -> Manifest {
        let id = json!({"type": "string", "minLength": 1, "maxLength": 100});
        let one = json!({"type": "object", "required": ["id"], "additionalProperties": false, "properties": {"id": id}});
        let title = json!({"type": "string", "maxLength": 120});
        let files = json!({"type": "array", "minItems": 1, "maxItems": 16, "items": id});
        let picture = json!({"type": "object", "required": ["mime", "data"], "properties": {"mime": {"type": "string"}, "data": {"type": "string"}}});
        let cost = json!({"type": "object", "required": ["amount", "currency"], "properties": {"amount": {"type": "number"}, "currency": {"type": "string"}}});
        let project = json!({"type": "object", "required": ["id", "title", "favourite", "revisions"], "properties": {"id": id, "title": {"type": "string"}, "favourite": {"type": "boolean"}, "revisions": {"type": "integer"}, "cover": {"type": ["string", "null"]},
            "model": {"type": "string"}, "created": {"type": "integer"}, "updated": {"type": "integer"}}});
        let rev = json!({"type": "object", "required": ["id", "project", "n", "files", "origin", "created"], "properties": {"id": id, "project": id, "n": {"type": "integer"}, "parent": id, "files": {"type": "array", "items": id, "description": "Empty only for a version brought in after its pictures were deleted"}, "from": {"type": "array", "items": id}, "mask": id, "marks": id, "options": options(),
            "origin": {"type": "string", "enum": ["made", "added"]}, "prompt": {"type": "string"}, "model": {"type": "string"}, "size": {"type": "string"}, "cost": cost, "accepted": id, "created": {"type": "integer"}}});
        let mut whole = project.clone();
        whole["properties"]["revisions"] = json!({"type": "array", "items": rev});
        let asked = json!({"project": id, "title": title, "prompt": {"type": "string", "minLength": 1, "maxLength": 8000}, "model": {"type": "string", "maxLength": 300}, "size": {"type": "string", "maxLength": 40},
            "count": {"type": "integer", "minimum": 1, "maximum": 8}, "from": {"type": "array", "maxItems": 16, "items": id}, "parent": id,
            "options": options(), "mask": id, "marks": id});
        let key = json!({"type": "string", "maxLength": 200, "description": "One word for one picture: asked again under it, nothing is paid twice"});
        let mut ask = asked.clone();
        ask["key"] = key.clone();
        let confirm = json!({"type": "boolean", "description": "Yes, make them all: needed for many pictures at once"});
        ask["confirm"] = confirm.clone();
        let time = json!({"type": "integer", "minimum": 0});
        let mut pass = json!({"type": "string", "minLength": 1, "maxLength": 100});
        pass["x-secret"] = json!(true);
        let arriving = json!({"type": "object", "required": ["id", "files", "created"], "additionalProperties": false, "properties": {"id": id, "parent": id, "files": {"type": "array", "maxItems": 16, "items": id}, "from": {"type": "array", "maxItems": 16, "items": id}, "mask": id, "marks": id,
            "origin": {"type": "string", "enum": ["made", "added"]}, "prompt": {"type": "string", "maxLength": 8000}, "model": {"type": "string", "maxLength": 300}, "size": {"type": "string", "maxLength": 40}, "options": options(), "cost": cost, "accepted": id, "created": time}});
        let made = json!({"type": "object", "required": ["run", "kept"], "properties": {"run": id, "kept": {"type": "boolean"}, "repeated": {"type": "boolean"}, "project": id, "revision": rev, "files": files, "pictures": {"type": "array", "items": picture}, "why": {"type": "string"}, "cost": cost, "left_out": {"type": "array"}}});
        let effects = json!({"changes": "Adds a version to a project", "external": "Sends your words and pictures to the service that makes them", "cost": "What the service charges for a picture", "recovery": "irreversible", "retry": "with_key", "cancel": "finishes", "unknown_outcome": "studio.maybe_paid"});
        let why = json!({"studio.no_maker": "Nothing here makes pictures", "studio.running": "This picture is still being made", "studio.key_used": "This key was used for another picture", "studio.confirm": "This makes many pictures at once; say that you want them all",
            "studio.not_kept": "It was made and handed over but not kept", "studio.maybe_paid": "It may have been made and paid for, but it never arrived", "studio.full": "This project holds as many versions as a project can"});
        serde_json::from_value(json!({
            "id": "@nuah/picture-studio", "version": "0.1.0", "name": "Picture studio", "namespaces": ["studio"],
            "description": "Your pictures as projects and versions: made here or added, starred, chosen, never overwritten. The pictures themselves are your files",
            "imports": {
                "files": {"plugin": "@nuah/files", "version": ">=0.2, <1", "operations": ["files.info", "files.read", "files.list", "files.start", "files.append", "files.finish", "files.delete"]},
                "pictures": {"plugin": "@nuah/pictures", "version": ">=0.1, <1", "operations": ["pictures.make"], "optional": true}},
            "permissions": {"studio.use": {"description": "Keep your own pictures in projects", "default": ["admin", "member"]},
                "studio.import": {"description": "Bring in the pictures of whoever it works for from where they were kept before. Give it only to the role `plugin:<id of the mover>`, and only until the move is done", "default": []}},
            "settings_schema": {"type": "object", "additionalProperties": false, "properties": {
                "confirm_from": {"type": "integer", "minimum": 2, "maximum": 9, "default": CONFIRM_FROM, "title": "Ask before this many pictures at once", "description": "9 never asks", "x-tier": "owner", "x-apply": "live"}}},
            "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/studio.json")).expect("the schema file is JSON")},
            "operations": {
                "studio.list": {"kind": "query", "permission": "studio.use", "description": "Your projects, the newest work first; `q` looks in titles and in what was asked for",
                    "input": {"type": "object", "additionalProperties": false, "properties": {"q": {"type": "string", "maxLength": 200}, "favourites": {"type": "boolean"}, "model": {"type": "string", "maxLength": 300, "description": "Only projects last made with this model"}, "after": {"type": "integer", "minimum": 0}, "limit": {"type": "integer", "minimum": 1, "maximum": 200}}},
                    "output": {"type": "object", "required": ["projects", "next"], "properties": {"projects": {"type": "array", "items": project}, "next": {"type": ["integer", "null"]}}}},
                "studio.get": {"kind": "query", "permission": "studio.use", "description": "One project with every version, the oldest first", "input": one, "output": whole},
                "studio.revision": {"kind": "query", "permission": "studio.use", "description": "One version", "input": one, "output": rev},
                "studio.runs": {"kind": "query", "permission": "studio.use", "description": "What you asked for that did not end as a version: still being made, lost on the way, perhaps paid for, or not kept. Those you put away are left out",
                    "output": {"type": "object", "required": ["runs"], "properties": {"runs": {"type": "array", "items": {"type": "object", "required": ["id", "state", "asked", "created"], "properties": {"state": {"type": "string", "enum": ["running", "answered", "lost", "maybe_paid", "not_kept"]}}}}}}},
                "studio.create": {"kind": "command", "permission": "studio.use", "description": "Start a project", "input": {"type": "object", "additionalProperties": false, "properties": {"title": title}}, "output": project},
                "studio.rename": {"kind": "command", "permission": "studio.use", "description": "Rename a project", "input": {"type": "object", "required": ["id", "title"], "additionalProperties": false, "properties": {"id": id, "title": {"type": "string", "minLength": 1, "maxLength": 120}}}, "output": project},
                "studio.favourite": {"kind": "command", "permission": "studio.use", "description": "Star a project, or take the star away", "input": {"type": "object", "required": ["id", "on"], "additionalProperties": false, "properties": {"id": id, "on": {"type": "boolean"}}}, "output": project},
                "studio.accept": {"kind": "command", "permission": "studio.use", "description": "Choose one of the pictures of a version", "input": {"type": "object", "required": ["revision", "file"], "additionalProperties": false, "properties": {"revision": id, "file": id}}, "output": rev,
                    "reasons": {"studio.not_in_revision": "That picture is not one of this version's"}},
                "studio.delete": {"kind": "command", "permission": "studio.use", "description": "Delete a project and its versions; the pictures stay among your files", "input": one, "output": {"type": "object"}},
                "studio.add": {"kind": "command", "permission": "studio.use", "description": "Keep pictures from your files as a new version, in a project or a new one. With `run`, they are what that run made",
                    "input": {"type": "object", "required": ["files"], "additionalProperties": false, "properties": {"files": files, "project": id, "title": title, "run": id}},
                    "output": {"type": "object", "required": ["project", "revision"], "properties": {"project": id, "revision": rev}},
                    "reasons": {"studio.not_a_picture": "Only pictures go in a project", "studio.already_kept": "This one is already kept", "studio.full": "This project holds as many versions as a project can"}},
                "studio.make": {"kind": "outbound", "permission": "studio.use", "description": "Make a picture, from words or from your own pictures, and keep it as a new version. With `mask` or `marks` (files) only a part of the first picture changes. With `parent`, the model, size and options you do not name are those of that version; name `options` ({} for none) or `size` to choose anew. With `kept: false`, `pictures` holds what was made and could not be kept, and `why`",
                    "input": {"type": "object", "required": ["prompt"], "additionalProperties": false, "properties": ask}, "output": made, "effects": effects, "reasons": why},
                "studio.again": {"kind": "outbound", "permission": "studio.use", "description": "Make once more what a run of studio.runs asked for, when it was lost, perhaps paid for, or not kept. It may cost again. Asked twice at once, it is made once",
                    "input": {"type": "object", "required": ["run"], "additionalProperties": false, "properties": {"run": id, "confirm": confirm}}, "output": made, "effects": effects, "reasons": why},
                "studio.dismiss": {"kind": "command", "permission": "studio.use", "description": "Put a run of studio.runs away for good, when it was lost, perhaps paid for, or not kept. It changes nothing about the money: what may have been paid stays counted, and asking under the same key still pays nothing twice",
                    "input": {"type": "object", "required": ["run"], "additionalProperties": false, "properties": {"run": id}}, "output": {"type": "object"},
                    "reasons": {"studio.running": "This picture is still being made", "studio.already_kept": "This one is already kept"}},
                "studio.begin": {"kind": "command", "permission": "studio.use", "description": "Write down that a picture is asked for, or say what became of it (a step of studio.make). With `again` it takes the place of that run",
                    "input": {"type": "object", "additionalProperties": false, "properties": {"key": key, "again": id, "asked": {"type": "object", "required": ["prompt"], "additionalProperties": false, "properties": asked}}},
                    "output": {"type": "object", "required": ["run", "state"], "properties": {"run": id, "state": {"type": "string"}, "order": {"type": "object"}}}},
                "studio.admit": {"kind": "command", "permission": "studio.import", "description": "Let the plugin that asks bring in pictures for the person it works for, for an hour (called as itself, before studio.import)",
                    "output": {"type": "object", "required": ["pass", "until"], "properties": {"pass": pass, "until": time}}, "reasons": {"studio.not_admitted": "Only the plugin an administrator named can bring in pictures"}},
                "studio.import": {"kind": "command", "permission": "studio.use", "description": "Bring in projects kept elsewhere as they are: ids, times, order. Called as the person, with a pass of studio.admit. A project is seen once it is whole; with `more`, further versions of it follow. What is here already is left alone, and a project that was whole and then deleted stays away, so it is safe to repeat. `missing` names pictures that are no longer among the files",
                    "input": {"type": "object", "required": ["pass", "projects"], "additionalProperties": false, "properties": {"pass": pass, "projects": {"type": "array", "maxItems": 200, "items": {"type": "object", "required": ["id", "title", "created", "updated", "revisions"], "additionalProperties": false,
                        "properties": {"id": id, "title": title, "favourite": {"type": "boolean"}, "created": time, "updated": time, "more": {"type": "boolean"}, "revisions": {"type": "array", "maxItems": 200, "items": arriving, "description": "The oldest first"}}}}}},
                    "output": {"type": "object", "required": ["projects", "revisions", "known", "missing"], "properties": {"projects": {"type": "integer"}, "revisions": {"type": "integer"}, "known": {"type": "integer"}, "missing": {"type": "array", "items": {"type": "object", "required": ["revision", "file"]}}}},
                    "reasons": {"studio.not_admitted": "Only the plugin an administrator named can bring in pictures", "studio.full": "This project holds as many versions as a project can"}},
                "studio.note": {"kind": "command", "permission": "studio.use", "description": "Write down how far a run came (a step of studio.make); `free` forgets one that cost nothing",
                    "input": {"type": "object", "required": ["run", "state"], "additionalProperties": false, "properties": {"run": id, "state": {"type": "string", "enum": ["answered", "not_kept", "maybe_paid", "free"]}, "why": {"type": "string", "maxLength": 300}, "model": {"type": "string", "maxLength": 300}, "cost": cost}},
                    "output": {"type": "object"}}
            }
        }))
        .expect("the studio manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("studio.list", |tx, i| {
            let mut q = Query::new().eq("ready", true).desc("updated");
            if i["favourites"] == true {
                q = q.eq("favourite", true);
            }
            if let Some(m) = i["model"].as_str() {
                q = q.eq("model", m);
            }
            let (from, limit) = (i["after"].as_u64().unwrap_or(0) as usize, i["limit"].as_u64().unwrap_or(50) as usize);
            let words = text(&i, "q").trim().to_lowercase();
            if words.is_empty() {
                let page = tx.query(PROJECTS, &q.limit(limit).offset(from))?;
                return Ok(json!({"projects": page.items.iter().map(summary).collect::<Vec<_>>(), "next": page.next}));
            }
            let has = |s: &str| s.to_lowercase().contains(&words);
            let asked: std::collections::HashSet<String> = all(tx, REVISIONS, Query::new())?.iter().filter(|r| has(text(&r.body, "prompt"))).map(|r| text(&r.body, "project").to_string()).collect();
            let found: Vec<Value> = all(tx, PROJECTS, q)?.iter().filter(|p| asked.contains(&p.id) || has(text(&p.body, "title"))).map(summary).collect();
            let next = (found.len() > from + limit).then_some(from + limit);
            Ok(json!({"projects": found.into_iter().skip(from).take(limit).collect::<Vec<_>>(), "next": next}))
        });
        b.op("studio.get", |tx, i| {
            let p = project(tx, text(&i, "id"))?;
            let revs = all(tx, REVISIONS, Query::new().eq("project", p.id.as_str()).asc("n"))?;
            let mut v = summary(&p);
            v["revisions"] = json!(revs.iter().map(revision).collect::<Vec<_>>());
            Ok(v)
        });
        b.op("studio.revision", |tx, i| {
            let r = find(tx, REVISIONS, text(&i, "id"), "version")?;
            project(tx, text(&r.body, "project"))?;
            Ok(revision(&r))
        });
        b.op("studio.runs", |tx, _| {
            let now = tx.now();
            let open = all(tx, RUNS, Query::new().is_in("state", ["running", "answered", "not_kept", "maybe_paid"].map(|s| json!(s)).to_vec()).desc("created"))?;
            Ok(json!({"runs": open.iter().filter(|d| d.body["next"].is_null() && d.body["away"] != true).take(200).map(|d| {
                let mut v = some(d, &["key", "asked", "why", "model", "cost", "created"]);
                v["state"] = json!(state(d, now));
                v
            }).collect::<Vec<_>>()}))
        });
        b.op("studio.create", |tx, i| Ok(summary(&new_project(tx, text(&i, "title"))?)));
        b.op("studio.rename", |tx, i| change(tx, text(&i, "id"), |p| p["title"] = json!(title_of(text(&i, "title")))));
        b.op("studio.favourite", |tx, i| change(tx, text(&i, "id"), |p| p["favourite"] = i["on"].clone()));
        b.op("studio.accept", |tx, i| {
            let mut r = find(tx, REVISIONS, text(&i, "revision"), "version")?;
            if !r.body["files"].as_array().is_some_and(|f| f.contains(&i["file"])) {
                return Err(refuse(Category::Invalid, "not_in_revision", "that picture is not one of this version's"));
            }
            r.body["accepted"] = i["file"].clone();
            let project = text(&r.body, "project").to_string();
            let r = tx.put(REVISIONS, &r.id, r.body, Expect::Rev(r.rev))?;
            change(tx, &project, |p| p["chosen"] = i["file"].clone())?;
            Ok(revision(&r))
        });
        b.op("studio.delete", |tx, i| {
            let p = project(tx, text(&i, "id"))?;
            tx.delete(PROJECTS, &p.id)?;
            Ok(json!({}))
        });
        b.op("studio.add", |tx, i| add(tx, &i));
        b.op("studio.dismiss", |tx, i| dismiss(tx, text(&i, "run")));
        b.op("studio.begin", |tx, i| begin(tx, &i));
        b.op("studio.note", |tx, i| {
            let mut d = find(tx, RUNS, text(&i, "run"), "run")?;
            if i["state"] == "free" {
                // the run it stood in for is open again
                if let Some(mut b) = d.body["before"].as_str().map(|b| tx.get(RUNS, b)).transpose()?.flatten() {
                    b.body.as_object_mut().map(|o| o.remove("next"));
                    tx.put(RUNS, &b.id, b.body, Expect::Rev(b.rev))?;
                }
                return Ok(json!({"gone": tx.delete(RUNS, &d.id)?}));
            }
            if d.body["state"] == "done" {
                return Err(refuse(Category::Conflict, "already_kept", "this one is already kept"));
            }
            for k in ["state", "why", "model", "cost"] {
                if !i[k].is_null() {
                    d.body[k] = i[k].clone();
                }
            }
            tx.put(RUNS, &d.id, d.body, Expect::Rev(d.rev))?;
            Ok(json!({}))
        });
        b.op("studio.admit", |tx, _| admit(tx));
        b.op("studio.import", |tx, i| bring(tx, &i));
        b.outbound("studio.make", |cx, i| make(cx, &i));
        b.outbound("studio.again", |cx, i| again(cx, &i));
    }
}
