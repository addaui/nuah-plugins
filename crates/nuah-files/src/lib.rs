// SPDX-License-Identifier: Apache-2.0
//! `@nuah/files`: a person's own files, of any type (harness ADR 0188, from Madar ADR 0025). The record is here; the bytes
//! live in pieces behind the Extension point `files.store` (one provider), so where they are kept (the database now, a disk
//! or a bucket later) is a deployment choice. Every collection is per person: nobody else can read a file, an administrator
//! included. A file larger than one piece is started, appended to and finished, and is not there until finished.
mod db;
mod types;

pub use db::FilesDb;
pub use types::KINDS;

use base64::{engine::general_purpose::STANDARD, Engine};
use nuah_kernel::*;
use serde_json::{json, Value};

const FILES: &str = "files.files";
const USAGE: &str = "files.usage";
const LIMITS: &str = "files.limits";
/// The most one call carries, before base64.
pub const CHUNK_BYTES: usize = 4 * 1024 * 1024;
const DEFAULT_FILE_MB: u64 = 50;
const DEFAULT_TOTAL_MB: u64 = 1024;
/// An upload nobody finished is removed after this long.
const STALE_MS: i64 = 24 * 60 * 60 * 1000;
/// A file as a search or a reference names it.
const KIND: &str = "files.file";
/// How many files from before a person's are told of when they keep or delete one, and when they ask for it.
const ALONG: usize = 50;
const AT_ONCE: usize = 200;

fn refuse(code: &str, message: &str) -> Error {
    Error::reason(Category::Invalid, code, message)
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}

/// Only a name, never a path.
fn clean_name(said: &str) -> String {
    let base = said.rsplit(['/', '\\']).next().unwrap_or("").trim();
    let name: String = base.chars().filter(|c| !c.is_control()).take(200).collect();
    if name.is_empty() || name == "." || name == ".." {
        "file".into()
    } else {
        name
    }
}

fn limit_bytes(tx: &Tx, key: &str, default_mb: u64) -> u64 {
    tx.settings()[key].as_u64().filter(|v| *v > 0).unwrap_or(default_mb) * 1024 * 1024
}

/// How much room the caller has, in bytes; `None` is no limit. An administrator's own limit, when one was set for a
/// person, wins; with none, an administrator has no limit and everybody else has the instance's room for each person.
fn room(tx: &Tx) -> Result<Option<u64>> {
    let subject = tx.who().subject.clone();
    if let Some(d) = tx.get(LIMITS, &limit_id(&subject))?.filter(|d| !d.deleted) {
        return Ok(d.body["mb"].as_u64().map(|mb| mb * 1024 * 1024));
    }
    if tx.who().roles.iter().any(|r| r == "admin") {
        return Ok(None);
    }
    Ok(Some(limit_bytes(tx, "max_total_mb", DEFAULT_TOTAL_MB)))
}

fn limit_id(subject: &str) -> String {
    format!("limit-{subject}")
}

fn limit_view(d: &Doc) -> Value {
    json!({"subject": d.body["subject"], "mb": d.body["mb"], "unlimited": d.body["mb"].is_null(), "updated": d.body["updated"]})
}

/// What a person's files take up. One record per person, so nothing is counted by reading every file.
struct Usage {
    id: String,
    bytes: u64,
    kinds: [u64; 5],
}

impl Usage {
    fn read(tx: &Tx) -> Result<Usage> {
        let id = format!("usage-{}", tx.who().subject);
        let body = tx.get(USAGE, &id)?.filter(|d| !d.deleted).map(|d| d.body).unwrap_or(Value::Null);
        let mut kinds = [0; 5];
        for (n, kind) in KINDS.iter().enumerate() {
            kinds[n] = body["kinds"][*kind].as_u64().unwrap_or(0);
        }
        Ok(Usage { id, bytes: body["bytes"].as_u64().unwrap_or(0), kinds })
    }
    fn count(&mut self, kind: &str, by: i64) {
        if let Some(n) = KINDS.iter().position(|k| *k == kind) {
            self.kinds[n] = self.kinds[n].saturating_add_signed(by);
        }
    }
    fn kinds_view(&self) -> Value {
        Value::Object(KINDS.iter().zip(self.kinds).map(|(k, n)| (k.to_string(), json!(n))).collect())
    }
    fn write(&self, tx: &mut Tx) -> Result<()> {
        tx.put(USAGE, &self.id, json!({"bytes": self.bytes, "kinds": self.kinds_view()}), Expect::Any)?;
        Ok(())
    }
}

fn view(d: &Doc) -> Value {
    let b = &d.body;
    let source = match text(b, "source").split_once(':') {
        Some((kind, id)) => json!({"kind": kind, "id": id}),
        None => Value::Null,
    };
    json!({"id": d.id, "name": b["name"], "type": b["type"], "kind": b["kind"], "size": b["size"], "space": b["space"], "source": source, "created_at": b["created_at"]})
}

/// `kind:id`, the one form a source is stored and looked up in.
fn source_key(source: &Value) -> Result<String> {
    if source.is_null() {
        return Ok(String::new());
    }
    let (kind, id) = (text(source, "kind"), text(source, "id"));
    if kind.is_empty() || kind.contains(':') {
        return Err(Error::invalid("source", "has a kind without a colon"));
    }
    Ok(format!("{kind}:{id}"))
}

/// A file of the person's. A ready one unless `pending` is asked for.
fn file(tx: &Tx, id: &str, state: &str) -> Result<Doc> {
    let d = tx.get(FILES, id)?.filter(|d| !d.deleted).ok_or_else(|| Error::not_found("file"))?;
    if d.body["state"] != state {
        return Err(if state == "pending" { refuse("files.state", "that upload is already finished") } else { Error::not_found("file") });
    }
    Ok(d)
}

fn piece_id(file: &str, index: u64) -> String {
    format!("{file}.{index}")
}

fn decode(data: &str) -> Result<Vec<u8>> {
    let bytes = STANDARD.decode(data).map_err(|_| Error::invalid("data", "is not valid base64"))?;
    if bytes.len() > CHUNK_BYTES {
        return Err(refuse("files.too_big", "one piece of a file is at most 4 MB"));
    }
    Ok(bytes)
}

/// Makes the record of a new file, empty and pending.
fn begin(tx: &mut Tx, i: &Value) -> Result<Doc> {
    let source = source_key(&i["source"])?;
    let now = tx.now();
    tx.create(
        FILES,
        json!({"name": clean_name(text(i, "name")), "declared": text(i, "type"), "type": types::UNKNOWN, "kind": "other", "size": 0, "pieces": 0,
            "state": "pending", "space": text(i, "space"), "source": source, "origin": text(i, "origin"), "created_at": now}),
    )
}

/// Adds the next piece to a pending file, within the limits.
fn add(tx: &mut Tx, doc: &Doc, data: &str) -> Result<Doc> {
    let bytes = decode(data)?;
    let mut body = doc.body.clone();
    let (pieces, size) = (body["pieces"].as_u64().unwrap_or(0), body["size"].as_u64().unwrap_or(0));
    let after = size + bytes.len() as u64;
    if after > limit_bytes(tx, "max_file_mb", DEFAULT_FILE_MB) {
        return Err(refuse("files.too_big", "that file is larger than this instance allows"));
    }
    let mut usage = Usage::read(tx)?;
    usage.bytes += bytes.len() as u64;
    if room(tx)?.is_some_and(|room| usage.bytes > room) {
        return Err(refuse("files.full", "your files take up all the room you have"));
    }
    if pieces == 0 {
        let mime = types::detect(text(&body, "name"), text(&body, "declared"), &bytes);
        body["kind"] = json!(types::kind(&mime));
        body["type"] = json!(mime);
    }
    body["pieces"] = json!(pieces + 1);
    body["size"] = json!(after);
    body["last"] = json!(bytes.len());
    tx.extension_call("files.store", json!({"action": "put", "id": piece_id(&doc.id, pieces), "data": data}))?;
    usage.write(tx)?;
    tx.put(FILES, &doc.id, body, Expect::Rev(doc.rev))
}

fn finish(tx: &mut Tx, doc: &Doc) -> Result<Doc> {
    let mut body = doc.body.clone();
    body["state"] = json!("ready");
    let mut usage = Usage::read(tx)?;
    usage.count(text(&body, "kind"), 1);
    usage.write(tx)?;
    let done = tx.put(FILES, &doc.id, body, Expect::Rev(doc.rev))?;
    announce(tx, ALONG)?;
    Ok(done)
}

/// Tells the owner's Audience about a file, in the words of the index of entities: its name and type, never what is in it. False when this
/// plugin was not granted `emit`: files are kept all the same, and nothing finds them by name.
fn tell(tx: &mut Tx, event: &str, id: &str, entity: Value) -> bool {
    let me = Audience::subject(&tx.who().subject);
    match tx.emit(event, me, json!({"file": id, "entity": entity})) {
        Ok(()) => true,
        Err(e) => {
            tx.log(Level::Debug, "files.not_told", json!({"error": e.message}));
            false
        }
    }
}

fn untold() -> Query {
    Query::new().eq("state", "ready").eq("announced", Value::Null)
}

/// Tells of the caller's files that nobody was told of yet: a new one, and those kept before anybody was told.
fn announce(tx: &mut Tx, most: usize) -> Result<usize> {
    let mut told = 0;
    for d in tx.query(FILES, &untold().desc("created_at").limit(most))?.items {
        let entity = json!({"kind": KIND, "id": d.id, "title": d.body["name"], "context": {"type": d.body["type"]}});
        if !tell(tx, "files.announced", &d.id, entity) {
            break;
        }
        let mut body = d.body.clone();
        body["announced"] = json!(true);
        tx.put(FILES, &d.id, body, Expect::Rev(d.rev))?;
        told += 1;
    }
    Ok(told)
}

/// Deletes a file; false when something else still needs it, and then nothing of it is touched. The record goes first: only that can be
/// refused, and pieces kept outside the database do not come back.
fn remove(tx: &mut Tx, doc: &Doc) -> Result<bool> {
    match tx.delete(FILES, &doc.id) {
        Err(e) if matches!(e.reason.as_deref(), Some("kernel.still_used" | "kernel.on_hold" | "kernel.kept")) => return Ok(false),
        done => done?,
    };
    for n in 0..doc.body["pieces"].as_u64().unwrap_or(0) {
        tx.extension_call("files.store", json!({"action": "delete", "id": piece_id(&doc.id, n)}))?;
    }
    let mut usage = Usage::read(tx)?;
    usage.bytes = usage.bytes.saturating_sub(doc.body["size"].as_u64().unwrap_or(0));
    if doc.body["state"] == "ready" {
        usage.count(text(&doc.body, "kind"), -1);
    }
    usage.write(tx)?;
    if doc.body["announced"] == true {
        tell(tx, "files.removed", &doc.id, json!({"kind": KIND, "id": doc.id, "removed": true}));
    }
    Ok(true)
}

impl Files {
    fn schema() -> Value {
        json!({"version": 3, "collections": {
            "files.files": {"type": "object", "per_subject": true, "required": ["name", "type", "kind", "size", "pieces", "state", "created_at"], "properties": {
                "name": {"type": "string"}, "declared": {"type": "string"}, "type": {"type": "string"}, "kind": {"type": "string", "index": true},
                "size": {"type": "integer", "minimum": 0}, "pieces": {"type": "integer", "minimum": 0}, "last": {"type": "integer"},
                "state": {"type": "string", "index": true}, "space": {"type": "string", "index": true}, "source": {"type": "string", "index": true},
                "origin": {"type": "string", "index": true}, "created_at": {"type": "integer", "index": true},
                "announced": {"type": "boolean", "index": true, "description": "The index of entities was told of it"}}},
            "files.usage": {"type": "object", "per_subject": true, "properties": {"bytes": {"type": "integer", "minimum": 0}, "kinds": {"type": "object"}}},
            "files.limits": {"type": "object", "required": ["subject", "updated"], "properties": {"subject": {"type": "string", "index": true},
                "mb": {"type": ["integer", "null"], "minimum": 1}, "updated": {"type": "integer"}}}
        }})
    }
}

pub struct Files;

impl Plugin for Files {
    fn manifest(&self) -> Manifest {
        let id = json!({"type": "object", "required": ["id"], "properties": {"id": {"type": "string"}}, "additionalProperties": false});
        let source = json!({"type": "object", "required": ["kind", "id"], "properties": {"kind": {"type": "string", "maxLength": 40}, "id": {"type": "string", "maxLength": 100}}, "additionalProperties": false});
        let about = json!({"name": {"type": "string", "minLength": 1, "maxLength": 400}, "type": {"type": "string", "maxLength": 100}, "space": {"type": "string", "maxLength": 100},
            "origin": {"type": "string", "maxLength": 100}, "source": source});
        let mut put = about.clone();
        put["data"] = json!({"type": "string", "maxLength": 5600000});
        let limits = json!({"files.too_big": "That file is larger than allowed", "files.full": "Your files take up all the room you have"});
        serde_json::from_value(json!({
            "id": "@nuah/files", "version": "0.4.0", "name": "Files", "namespaces": ["files"],
            "description": "Each person's own files of any type, in pieces kept by whichever plugin provides files.store",
            // `emit` only so that a search finds them
            "requires": {"extension_points": ["files.store@^1"], "capabilities": ["emit"], "optional": ["emit"]},
            "events": {"files.announced": {}, "files.removed": {}},
            "provides": [{"extension_point": "entities.shown", "optional": true, "data": {"kinds": [KIND]}}],
            "defines": {"extension_points": {"files.store": {"version": "1.0.0", "policy": "single",
                "description": "Keep and return one piece of a file. {action: put|get|delete, id, data (base64, for put)}; get answers {data}.",
                "input": {"type": "object", "required": ["action", "id"]}}}},
            "permissions": {"files.use": {"description": "Keep, read and delete your own files", "default": ["admin", "member"]},
                "files.limits": {"description": "Set how much room each person's files may take", "default": ["admin"]}},
            "settings_schema": {"type": "object", "properties": {
                "max_file_mb": {"type": "integer", "minimum": 1, "maximum": 2048, "default": DEFAULT_FILE_MB, "title": "Largest file, in MB", "x-tier": "operator", "x-apply": "live"},
                "max_total_mb": {"type": "integer", "minimum": 1, "maximum": 1048576, "default": DEFAULT_TOTAL_MB, "title": "Room for each person, in MB", "x-tier": "operator", "x-apply": "live"}}},
            "data": {"schema": Files::schema()},
            "operations": {
                "files.put": {"kind": "command", "permission": "files.use", "description": "Keep a file of at most one piece (4 MB)",
                    "input": {"type": "object", "required": ["name", "data"], "properties": put, "additionalProperties": false}, "reasons": limits},
                "files.start": {"kind": "command", "permission": "files.use", "description": "Begin keeping a file that arrives in pieces",
                    "input": {"type": "object", "required": ["name"], "properties": about, "additionalProperties": false}},
                "files.append": {"kind": "command", "permission": "files.use", "description": "Add the next piece (counted from 0; every piece but the last is full)",
                    "input": {"type": "object", "required": ["id", "index", "data"], "properties": {"id": {"type": "string"}, "index": {"type": "integer", "minimum": 0}, "data": {"type": "string", "maxLength": 5600000}}, "additionalProperties": false},
                    "reasons": {"files.too_big": "That file is larger than allowed", "files.full": "Your files take up all the room you have", "files.out_of_order": "That is not the next piece", "files.state": "That upload is already finished"}},
                "files.finish": {"kind": "command", "permission": "files.use", "description": "Close an upload: the file is there from now", "input": id,
                    "reasons": {"files.state": "That upload is already finished"}},
                "files.info": {"kind": "query", "permission": "files.use", "description": "A file's name, type, size and where it came from", "input": id},
                "files.read": {"kind": "query", "permission": "files.use", "description": "One piece of a file, base64, and how many there are",
                    "input": {"type": "object", "required": ["id", "index"], "properties": {"id": {"type": "string"}, "index": {"type": "integer", "minimum": 0}}, "additionalProperties": false}},
                "files.find": {"kind": "query", "permission": "files.use", "description": "The file that had this id before it was moved here",
                    "input": {"type": "object", "required": ["origin"], "properties": {"origin": {"type": "string", "minLength": 1}}, "additionalProperties": false}},
                "files.list": {"kind": "query", "permission": "files.use", "description": "Your files, newest first, optionally of one kind, space (with those of no space) or source",
                    "input": {"type": "object", "properties": {"kind": {"type": "string", "enum": KINDS}, "space": {"type": "string"}, "source": source, "after": {"type": "integer", "minimum": 0}, "limit": {"type": "integer", "minimum": 1, "maximum": 200}}, "additionalProperties": false}},
                "files.usage": {"kind": "query", "permission": "files.use", "description": "How much your files take up, how many of each kind, and the limits (limit null: no limit)"},
                "files.limits.list": {"kind": "query", "permission": "files.limits", "description": "The room set for each person, and the room everybody else has"},
                "files.limits.set": {"kind": "command", "permission": "files.limits", "description": "Set a person's room in MB, or no limit (unlimited), or clear it back to the default (mb and unlimited left out)",
                    "input": {"type": "object", "required": ["subject"], "properties": {"subject": {"type": "string", "minLength": 1, "maxLength": 200},
                        "mb": {"type": "integer", "minimum": 1, "maximum": 1048576}, "unlimited": {"type": "boolean"}}, "additionalProperties": false},
                    "reasons": {"files.limit_both": "Give a size or no limit, not both"}},
                "files.announce": {"kind": "command", "permission": "files.use", "description": "Make your files from before findable by name, some at a time: ask again while any are `left`, and stop when none were `announced`",
                    "input": {"type": "object", "additionalProperties": false}, "output": {"type": "object", "required": ["announced", "left"], "properties": {"announced": {"type": "integer"}, "left": {"type": "integer"}}}},
                "files.delete": {"kind": "command", "permission": "files.use", "description": "Delete a file, or drop an upload. One that something still shows stays", "input": id,
                    "reasons": {"files.in_use": "Something still shows that file"}},
                "files.delete_source": {"kind": "command", "permission": "files.use", "description": "Delete every file that came from one source (a chat, a task); those that something still shows are `kept`",
                    "input": {"type": "object", "required": ["source"], "properties": {"source": source}, "additionalProperties": false}}
            }
        }))
        .expect("the files manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("files.put", |tx, i| {
            let made = begin(tx, &i)?;
            let filled = add(tx, &made, text(&i, "data"))?;
            Ok(view(&finish(tx, &filled)?))
        });
        b.op("files.start", |tx, i| {
            let old = tx.now() - STALE_MS;
            let stale = tx.query(FILES, &Query::new().eq("state", "pending").limit(100))?.items;
            for d in stale.into_iter().filter(|d| d.body["created_at"].as_i64().unwrap_or(0) < old) {
                remove(tx, &d)?;
            }
            let made = begin(tx, &i)?;
            Ok(json!({"id": made.id, "piece_bytes": CHUNK_BYTES}))
        });
        b.op("files.append", |tx, i| {
            let doc = file(tx, text(&i, "id"), "pending")?;
            let pieces = doc.body["pieces"].as_u64().unwrap_or(0);
            let short = pieces > 0 && doc.body["last"].as_u64() != Some(CHUNK_BYTES as u64);
            if i["index"].as_u64() != Some(pieces) || short {
                return Err(refuse("files.out_of_order", "that is not the next piece"));
            }
            let doc = add(tx, &doc, text(&i, "data"))?;
            Ok(json!({"id": doc.id, "size": doc.body["size"]}))
        });
        b.op("files.finish", |tx, i| {
            let doc = file(tx, text(&i, "id"), "pending")?;
            Ok(view(&finish(tx, &doc)?))
        });
        b.op("files.info", |tx, i| Ok(view(&file(tx, text(&i, "id"), "ready")?)));
        b.op("files.read", |tx, i| {
            let doc = file(tx, text(&i, "id"), "ready")?;
            let (index, pieces) = (i["index"].as_u64().unwrap_or(0), doc.body["pieces"].as_u64().unwrap_or(0));
            if index >= pieces {
                return Err(Error::not_found("piece"));
            }
            let got = tx.extension_call("files.store", json!({"action": "get", "id": piece_id(&doc.id, index)}))?;
            let mut out = view(&doc);
            out["data"] = got["data"].clone();
            out["pieces"] = json!(pieces);
            Ok(out)
        });
        b.op("files.find", |tx, i| {
            let found = tx.query(FILES, &Query::new().eq("origin", text(&i, "origin")).eq("state", "ready").limit(1))?.items;
            found.first().map(view).ok_or_else(|| Error::not_found("file"))
        });
        b.op("files.list", |tx, i| {
            let mut q = Query::new().eq("state", "ready");
            if let Some(v) = i["kind"].as_str() {
                q = q.eq("kind", v);
            }
            // a file made outside any space is listed in every one
            if let Some(v) = i["space"].as_str() {
                q = q.is_in("space", vec![json!(v), json!("")]);
            }
            if !i["source"].is_null() {
                q = q.eq("source", source_key(&i["source"])?.as_str());
            }
            let limit = i["limit"].as_u64().unwrap_or(50) as usize;
            let after = i["after"].as_u64().unwrap_or(0) as usize;
            let page = tx.query(FILES, &q.desc("created_at").offset(after).limit(limit))?;
            Ok(json!({"files": page.items.iter().map(view).collect::<Vec<_>>(), "next": page.next}))
        });
        b.op("files.usage", |tx, _| {
            let usage = Usage::read(tx)?;
            Ok(json!({"bytes": usage.bytes, "count": usage.kinds.iter().sum::<u64>(), "kinds": usage.kinds_view(),
                "limit": room(tx)?, "file_limit": limit_bytes(tx, "max_file_mb", DEFAULT_FILE_MB)}))
        });
        b.op("files.limits.list", |tx, _| {
            let set = tx.query(LIMITS, &Query::new().limit(500))?.items;
            Ok(json!({"limits": set.iter().map(limit_view).collect::<Vec<_>>(), "default_mb": limit_bytes(tx, "max_total_mb", DEFAULT_TOTAL_MB) / (1024 * 1024),
                "admins_unlimited": true}))
        });
        b.op("files.limits.set", |tx, i| {
            let subject = text(&i, "subject").to_string();
            let unlimited = i["unlimited"].as_bool().unwrap_or(false);
            if unlimited && !i["mb"].is_null() {
                return Err(refuse("files.limit_both", "give a size or no limit, not both"));
            }
            let id = limit_id(&subject);
            if !unlimited && i["mb"].is_null() {
                if tx.get(LIMITS, &id)?.is_some_and(|d| !d.deleted) {
                    tx.delete(LIMITS, &id)?;
                }
                return Ok(json!({"subject": subject, "mb": null, "unlimited": false, "default": true}));
            }
            let now = tx.now();
            let d = tx.put(LIMITS, &id, json!({"subject": subject, "mb": i["mb"], "updated": now}), Expect::Any)?;
            Ok(limit_view(&d))
        });
        b.op("files.announce", |tx, _| {
            let announced = announce(tx, AT_ONCE)?;
            Ok(json!({"announced": announced, "left": tx.count(FILES, &untold().conds)?}))
        });
        // whose file it is decides who sees it: the caller's own are all there is to look at
        b.provide("entities.shown", |tx, i| {
            let mut mine = vec![];
            for x in i["items"].as_array().into_iter().flatten().filter(|x| text(x, "type") == KIND) {
                match file(tx, text(x, "id"), "ready") {
                    Ok(d) => mine.push(json!({"type": KIND, "id": d.id, "label": d.body["name"]})),
                    Err(e) if e.category == Category::NotFound => {}
                    Err(e) => return Err(e),
                }
            }
            Ok(json!({"items": mine}))
        });
        b.op("files.delete", |tx, i| {
            let doc = tx.get(FILES, text(&i, "id"))?.filter(|d| !d.deleted).ok_or_else(|| Error::not_found("file"))?;
            if !remove(tx, &doc)? {
                return Err(Error::reason(Category::Conflict, "files.in_use", "something still shows that file"));
            }
            Ok(json!({}))
        });
        b.op("files.delete_source", |tx, i| {
            let key = source_key(&i["source"])?;
            let (mut removed, mut kept) = (0, 0);
            loop {
                let found = tx.query(FILES, &Query::new().eq("source", key.as_str()).asc("created_at").offset(kept).limit(100))?.items;
                if found.is_empty() {
                    break;
                }
                for d in found {
                    *if remove(tx, &d)? { &mut removed } else { &mut kept } += 1;
                }
            }
            Ok(json!({"removed": removed, "kept": kept}))
        });
    }
}
