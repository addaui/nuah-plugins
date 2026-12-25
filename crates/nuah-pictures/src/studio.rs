// SPDX-License-Identifier: Apache-2.0
//! `@nuah/picture-studio`: a person's pictures as projects and versions. The pictures are the person's files; the studio keeps which belong
//! together and how they came to be. A run is a new revision and nothing is overwritten.
//!
//! The platform repeats no outside work by key, so the studio keeps a run of its own: written down before the maker is asked, and looked at
//! before anything is asked for again under the same key.
use super::*;

const PROJECTS: &str = "studio.projects";
const REVISIONS: &str = "studio.revisions";
const RUNS: &str = "studio.runs";
/// Where the files of a run say they came from, so they are found again when the run was cut off.
const SOURCE: &str = "studio.run";
const MAX_REVISIONS: u64 = 1000;
/// A run that says nothing for this long lost its end. Longer than a maker may take.
const LOST_MS: i64 = 15 * 60 * 1000;
const KEEP_MS: i64 = 30 * 24 * 60 * 60 * 1000;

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
    some(d, &["project", "n", "parent", "files", "from", "origin", "prompt", "model", "size", "cost", "accepted", "created"])
}

fn change(tx: &mut Tx, id: &str, with: impl FnOnce(&mut Value)) -> Result<Value> {
    let mut d = find(tx, PROJECTS, id, "project")?;
    with(&mut d.body);
    d.body["updated"] = json!(tx.now());
    Ok(summary(&tx.put(PROJECTS, id, d.body, Expect::Rev(d.rev))?))
}

fn new_project(tx: &mut Tx, title: &str) -> Result<Doc> {
    let now = tx.now();
    tx.create(PROJECTS, json!({"title": title_of(title), "favourite": false, "count": 0, "created": now, "updated": now}))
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

/// Write down that a run starts, or say what became of the one with this key.
fn begin(tx: &mut Tx, i: &Value) -> Result<Value> {
    let (asked, key, now) = (&i["asked"], text(i, "key"), tx.now());
    if !key.is_empty() {
        if let Some(d) = tx.query(RUNS, &Query::new().eq("key", key).limit(1))?.items.into_iter().next() {
            if d.body["asked"] != *asked {
                return Err(refuse(Category::Conflict, "key_used", "this key was used for another picture"));
            }
            return Ok(json!({"run": d.id, "state": state(&d, now), "revision": d.body["revision"]}));
        }
    }
    if let Some(p) = asked["project"].as_str() {
        if find(tx, PROJECTS, p, "project")?.body["count"].as_u64().unwrap_or(0) >= MAX_REVISIONS {
            return Err(refuse(Category::Conflict, "full", "this project holds as many versions as a project can"));
        }
    }
    if let Some(r) = asked["parent"].as_str() {
        find(tx, REVISIONS, r, "version")?;
    }
    for old in tx.query(RUNS, &Query::new().lt("expires", now).limit(100))?.items {
        tx.delete(RUNS, &old.id)?;
    }
    let mut body = json!({"asked": asked, "state": "running", "created": now, "expires": now + KEEP_MS});
    if !key.is_empty() {
        body["key"] = json!(key);
    }
    Ok(json!({"run": tx.create(RUNS, body)?.id, "state": "new"}))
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
        Some(p) => tx.get(PROJECTS, p)?.filter(|d| !d.deleted),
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
    for k in ["prompt", "size", "from", "parent"] {
        if !asked[k].is_null() {
            body[k] = asked[k].clone();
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

fn make(cx: &Outbound, i: &Value) -> Result<Value> {
    if cx.provider("pictures").is_none() {
        return Err(free("studio.no_maker", "nothing here makes pictures; you can still add your own"));
    }
    let mut asked = i.clone();
    let key = asked.as_object_mut().and_then(|o| o.remove("key")).unwrap_or(json!(""));
    let begun = cx.call("studio.begin", json!({"key": key, "asked": asked}))?;
    let run = text(&begun, "run");
    match text(&begun, "state") {
        "new" => {}
        "done" => {
            let r = cx.call("studio.revision", json!({"id": begun["revision"]}))?;
            return Ok(json!({"run": run, "kept": true, "repeated": true, "project": r["project"], "revision": r}));
        }
        "running" | "answered" => return Err(refuse(Category::Conflict, "running", "this picture is still being made")),
        was => {
            // before anything is made again: did it reach the person's files after all?
            let found = cx.import("files", "files.list", json!({"source": {"kind": SOURCE, "id": run}}))?;
            let files: Vec<&Value> = found["files"].as_array().into_iter().flatten().map(|f| &f["id"]).collect();
            if !files.is_empty() {
                let r = cx.call("studio.add", json!({"run": run, "files": files}))?;
                return Ok(json!({"run": run, "kept": true, "repeated": true, "project": r["project"], "revision": r["revision"]}));
            }
            return Err(if was == "not_kept" {
                refuse(Category::Conflict, "not_kept", "this was made and handed over, but there was no way to keep it; add the pictures you were given")
            } else {
                refuse(Category::Conflict, "maybe_paid", "this may have been made and paid for, but it never arrived; ask again under a new key to pay for another")
            });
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
    let mut order = json!({"prompt": i["prompt"]});
    for k in ["model", "size", "count"] {
        if !i[k].is_null() {
            order[k] = i[k].clone();
        }
    }
    let from: Result<Vec<Value>> = i["from"].as_array().into_iter().flatten().map(|f| read(cx, f)).collect();
    let made = from.map_err(|e| charged(e, json!(false))).and_then(|from| {
        order["from"] = json!(from);
        cx.import("pictures", "pictures.make", order)
    });
    let made = match made {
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
        let rev = json!({"type": "object", "required": ["id", "project", "n", "files", "origin", "created"], "properties": {"id": id, "project": id, "n": {"type": "integer"}, "parent": id, "files": files, "from": {"type": "array", "items": id},
            "origin": {"type": "string", "enum": ["made", "added"]}, "prompt": {"type": "string"}, "model": {"type": "string"}, "size": {"type": "string"}, "cost": cost, "accepted": id, "created": {"type": "integer"}}});
        let mut whole = project.clone();
        whole["properties"]["revisions"] = json!({"type": "array", "items": rev});
        let asked = json!({"project": id, "title": title, "prompt": {"type": "string", "minLength": 1, "maxLength": 8000}, "model": {"type": "string", "maxLength": 300}, "size": {"type": "string", "maxLength": 40},
            "count": {"type": "integer", "minimum": 1, "maximum": 8}, "from": {"type": "array", "maxItems": 16, "items": id}, "parent": id});
        let key = json!({"type": "string", "maxLength": 200, "description": "One word for one picture: asked again under it, nothing is paid twice"});
        let mut ask = asked.clone();
        ask["key"] = key.clone();
        serde_json::from_value(json!({
            "id": "@nuah/picture-studio", "version": "0.1.0", "name": "Picture studio", "namespaces": ["studio"],
            "description": "Your pictures as projects and versions: made here or added, starred, chosen, never overwritten. The pictures themselves are your files",
            "imports": {
                "files": {"plugin": "@nuah/files", "version": ">=0.2, <1", "operations": ["files.info", "files.read", "files.list", "files.start", "files.append", "files.finish", "files.delete"]},
                "pictures": {"plugin": "@nuah/pictures", "version": ">=0.1, <1", "operations": ["pictures.make"], "optional": true}},
            "permissions": {"studio.use": {"description": "Keep your own pictures in projects", "default": ["admin", "member"]}},
            "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/studio.json")).expect("the schema file is JSON")},
            "operations": {
                "studio.list": {"kind": "query", "permission": "studio.use", "description": "Your projects, the newest work first; `q` looks in titles and in what was asked for",
                    "input": {"type": "object", "additionalProperties": false, "properties": {"q": {"type": "string", "maxLength": 200}, "favourites": {"type": "boolean"}, "after": {"type": "integer", "minimum": 0}, "limit": {"type": "integer", "minimum": 1, "maximum": 200}}},
                    "output": {"type": "object", "required": ["projects", "next"], "properties": {"projects": {"type": "array", "items": project}, "next": {"type": ["integer", "null"]}}}},
                "studio.get": {"kind": "query", "permission": "studio.use", "description": "One project with every version, the oldest first", "input": one, "output": whole},
                "studio.revision": {"kind": "query", "permission": "studio.use", "description": "One version", "input": one, "output": rev},
                "studio.runs": {"kind": "query", "permission": "studio.use", "description": "What you asked for that did not end as a version: still being made, lost on the way, perhaps paid for, or not kept",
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
                "studio.make": {"kind": "outbound", "permission": "studio.use", "description": "Make a picture, from words or from your own pictures, and keep it as a new version. With `kept: false`, `pictures` holds what was made and could not be kept, and `why`",
                    "input": {"type": "object", "required": ["prompt"], "additionalProperties": false, "properties": ask},
                    "output": {"type": "object", "required": ["run", "kept"], "properties": {"run": id, "kept": {"type": "boolean"}, "repeated": {"type": "boolean"}, "project": id, "revision": rev, "files": files, "pictures": {"type": "array", "items": picture}, "why": {"type": "string"}, "cost": cost, "left_out": {"type": "array"}}},
                    "effects": {"changes": "Adds a version to a project", "external": "Sends your words and pictures to the service that makes them", "cost": "What the service charges for a picture", "recovery": "irreversible", "retry": "with_key", "cancel": "finishes", "unknown_outcome": "studio.maybe_paid"},
                    "reasons": {"studio.no_maker": "Nothing here makes pictures", "studio.running": "This picture is still being made", "studio.key_used": "This key was used for another picture",
                        "studio.not_kept": "It was made and handed over but not kept", "studio.maybe_paid": "It may have been made and paid for, but it never arrived"}},
                "studio.begin": {"kind": "command", "permission": "studio.use", "description": "Write down that a picture is asked for, or say what became of it (a step of studio.make)",
                    "input": {"type": "object", "required": ["asked"], "additionalProperties": false, "properties": {"key": key, "asked": {"type": "object", "required": ["prompt"], "additionalProperties": false, "properties": asked}}},
                    "output": {"type": "object", "required": ["run", "state"], "properties": {"run": id, "state": {"type": "string"}}}},
                "studio.note": {"kind": "command", "permission": "studio.use", "description": "Write down how far a run came (a step of studio.make); `free` forgets one that cost nothing",
                    "input": {"type": "object", "required": ["run", "state"], "additionalProperties": false, "properties": {"run": id, "state": {"type": "string", "enum": ["answered", "not_kept", "maybe_paid", "free"]}, "why": {"type": "string", "maxLength": 300}, "model": {"type": "string", "maxLength": 300}, "cost": cost}},
                    "output": {"type": "object"}}
            }
        }))
        .expect("the studio manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("studio.list", |tx, i| {
            let mut q = Query::new().desc("updated");
            if i["favourites"] == true {
                q = q.eq("favourite", true);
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
            let p = find(tx, PROJECTS, text(&i, "id"), "project")?;
            let revs = all(tx, REVISIONS, Query::new().eq("project", p.id.as_str()).asc("n"))?;
            let mut v = summary(&p);
            v["revisions"] = json!(revs.iter().map(revision).collect::<Vec<_>>());
            Ok(v)
        });
        b.op("studio.revision", |tx, i| Ok(revision(&find(tx, REVISIONS, text(&i, "id"), "version")?)));
        b.op("studio.runs", |tx, _| {
            let now = tx.now();
            let open = tx.query(RUNS, &Query::new().is_in("state", ["running", "answered", "not_kept", "maybe_paid"].map(|s| json!(s)).to_vec()).desc("created").limit(200))?;
            Ok(json!({"runs": open.items.iter().map(|d| {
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
            let p = find(tx, PROJECTS, text(&i, "id"), "project")?;
            tx.delete(PROJECTS, &p.id)?;
            Ok(json!({}))
        });
        b.op("studio.add", |tx, i| add(tx, &i));
        b.op("studio.begin", |tx, i| begin(tx, &i));
        b.op("studio.note", |tx, i| {
            let mut d = find(tx, RUNS, text(&i, "run"), "run")?;
            if i["state"] == "free" {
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
        b.outbound("studio.make", |cx, i| make(cx, &i));
    }
}
