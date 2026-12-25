// SPDX-License-Identifier: Apache-2.0
//! Comments on anything: a task, a page, a picture. An item is named by its kind and id (`tasks.task`, `t1`), as the index of entities
//! names it. This plugin keeps the comments and their answers (one level) and knows nothing about the item. Who may read, write and look
//! after them is who may see, change and manage the item, as `@nuah/access` says; whoever keeps the item answers the point `comments.item`
//! with who hears of them. An item nobody answers for has no comments.

#![recursion_limit = "256"]

use nuah_access::Rights;
use nuah_kernel::*;
use nuah_richtext as richtext;
use serde_json::{json, Value};

pub const COMMENTS: &str = "comments.comments";
const ID: &str = "@nuah/comments";
const POINT: &str = "comments.item";
/// How many people an answered comment names.
const NAMED: usize = 10;

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

fn or_null(v: &Value, k: &str) -> Value {
    v.get(k).cloned().unwrap_or(Value::Null)
}

fn key(on: &Value) -> String {
    format!("{}:{}", text(on, "type"), text(on, "id"))
}

/// A kind is a word, a dot and a word, and never holds what parts it from the id in a key.
fn check_kind(on: &Value) -> Result<()> {
    let ok = text(on, "type").split_once('.').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty()) && !text(on, "type").contains(':');
    ok.then_some(()).ok_or_else(|| Error::invalid("on", "names the kind of an item as plugin.kind"))
}

fn view(d: &Doc) -> Value {
    let b = &d.body;
    let (kind, id) = text(b, "on").split_once(':').unwrap_or_default();
    json!({"id": d.id, "rev": d.rev, "on": {"type": kind, "id": id}, "place": or_null(b, "place"), "kind": b["kind"], "parent": or_null(b, "parent"), "body": b["body"],
           "author": b["author"], "author_display": or_null(b, "author_display"), "at": b["at"], "reply_count": b["reply_count"], "last_reply_at": or_null(b, "last_reply_at"),
           "participants": b["participants"]})
}

/// Every document that matches, however many there are.
fn all(tx: &Tx, q: Query) -> Result<Vec<Doc>> {
    let (mut out, mut from) = (vec![], 0);
    loop {
        let page = tx.query(COMMENTS, &q.clone().limit(1000).offset(from))?;
        out.extend(page.items);
        match page.next {
            Some(n) => from = n,
            None => return Ok(out),
        }
    }
}

/// An item this person may see, and what its keeper says of the comments on it.
struct Item {
    audience: Audience,
    about: Value,
    rights: Rights,
}

/// What the keeper says of comments on an item. None on one that takes no comments, whatever this person may do with it.
fn said(tx: &mut Tx, on: &Value, rights: Option<Rights>) -> Result<Option<Item>> {
    let Some(rights) = rights else { return Ok(None) };
    let got = tx.extension_call(POINT, json!({"on": on}))?;
    if got.is_null() {
        return Ok(None);
    }
    let audience = serde_json::from_value(got["audience"].clone()).map_err(|e| Error::internal(format!("{POINT}: the audience: {e}")))?;
    Ok(Some(Item { audience, about: got["about"].clone(), rights }))
}

fn item(tx: &mut Tx, on: &Value) -> Result<Item> {
    check_kind(on)?;
    let rights = nuah_access::may(tx, on)?;
    said(tx, on, rights)?.ok_or_else(|| Error::not_found("item"))
}

fn writable(tx: &mut Tx, on: &Value) -> Result<Item> {
    let it = item(tx, on)?;
    if !it.rights.may("change") {
        return Err(Error::reason(Category::Denied, "comments.read_only", "You may read the comments here, not write any"));
    }
    Ok(it)
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
}

fn check_body(v: &Value) -> Result<()> {
    match v {
        Value::String(s) if !s.trim().is_empty() && s.len() <= 5000 => Ok(()),
        Value::Object(_) if v.to_string().len() <= 100_000 => richtext::check("body", v),
        _ => Err(Error::invalid("body", "write some text (up to 5000 characters) or give a rich-text document")),
    }
}

/// What an Event tells: the item's own words first, so they never stand in for this plugin's.
fn told(about: &Value, ours: Value) -> Value {
    let mut out = about.as_object().cloned().unwrap_or_default();
    out.extend(ours.as_object().cloned().unwrap_or_default());
    Value::Object(out)
}

fn plain(body: &Value) -> String {
    body.as_str().map(String::from).unwrap_or_else(|| richtext::text_of(body))
}

fn mentions(id: &str, body: &Value) -> Value {
    richtext::refs_for("comments.comment", id, "", body)
}

/// A comment goes because what it belongs to does. What its text mentioned is let go of too.
fn goes_along(tx: &mut Tx, d: &Doc) -> Result<()> {
    tx.delete(COMMENTS, &d.id)?;
    if d.body["body"].is_object() {
        let to = serde_json::from_value(d.body["audience"].clone()).unwrap_or_else(|_| Audience::subject(text(&d.body, "author")));
        tx.emit("comments.removed", to, told(&d.body["about"], json!({"on": view(d)["on"], "comment": d.id, "cascade": true, "refs": mentions(&d.id, &Value::Null)})))?;
    }
    Ok(())
}

fn place_of(q: String) -> Result<(i64, String)> {
    q.split_once(':').and_then(|(at, id)| Some((at.parse().ok()?, id.to_string()))).ok_or_else(|| Error::invalid("after", "is not a place in this list"))
}

/// Nothing for one who may not read here: a plugin that asks learns no more than that.
fn open(got: Result<Value>) -> Result<Option<Value>> {
    match got {
        Err(e) if matches!(e.category, Category::NotFound | Category::Denied) => Ok(None),
        got => got.map(Some),
    }
}

/// The comments on an item this person may see, a page of them.
fn listed(tx: &Tx, it: &Item, i: &Value) -> Result<Value> {
    let limit = i["limit"].as_u64().unwrap_or(200) as usize;
    let mut q = Query::new().eq("on", key(&i["on"]).as_str());
    if i["roots"] == true {
        q = q.eq("parent", Value::Null);
    }
    for k in ["parent", "place"] {
        if let Some(v) = i[k].as_str() {
            q = q.eq(k, v);
        }
    }
    // the rest of the moment the page before stopped in, then what lies beyond it
    let mut rows: Vec<Doc> = vec![];
    let mut moment = |tx: &Tx, q: &Query, at: i64, id: &str| -> Result<()> {
        rows = all(tx, q.clone().eq("at", at))?;
        rows.retain(|d| d.id.as_str() > id);
        rows.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(())
    };
    let mut next = Value::Null;
    if i["newest"] == true {
        let before = i["before"].as_i64().unwrap_or(i64::MAX);
        if let Some(tie) = i["tie"].as_str() {
            moment(tx, &q, before, tie)?;
        }
        rows.extend(tx.query(COMMENTS, &q.lt("at", before).desc("at").limit(limit))?.items);
    } else {
        if let Some(b) = i["before"].as_i64() {
            q = q.lt("at", b);
        }
        if let Some(c) = i["after"].as_str() {
            let (at, id) = place_of(c.into())?;
            moment(tx, &q, at, &id)?;
            q = q.gt("at", at);
        }
        rows.extend(tx.query(COMMENTS, &q.asc("at").limit(limit + 1))?.items);
        if rows.len() > limit {
            next = json!(format!("{}:{}", rows[limit - 1].body["at"].as_i64().unwrap_or(0), rows[limit - 1].id));
        }
    }
    rows.truncate(limit);
    let me = tx.who().subject.clone();
    Ok(json!({"next": next, "comments": rows.iter().map(|d| {
        let mut v = view(d);
        v["can_remove"] = json!(it.rights.may("change") && (it.rights.may("manage") || text(&d.body, "author") == me));
        v
    }).collect::<Vec<_>>()}))
}

pub struct Comments;

impl Plugin for Comments {
    fn manifest(&self) -> Manifest {
        let id = json!({"type": "string", "minLength": 1, "maxLength": 200});
        let on = json!({"type": "object", "required": ["type", "id"], "additionalProperties": false, "description": "The item: its kind and id",
            "properties": {"type": {"type": "string", "minLength": 3, "maxLength": 80}, "id": id}});
        let place = json!({"type": "string", "minLength": 1, "maxLength": 80, "description": "A part of the item, for example one block of a page"});
        let maybe = |t: &str| json!({"type": [t, "null"]});
        let one = json!({"type": "object", "required": ["id", "on", "body", "author", "at", "reply_count"], "properties": {"id": id, "rev": {"type": "integer"}, "on": on, "place": maybe("string"), "kind": {"type": "string"}, "parent": maybe("string"),
            "body": {"type": ["string", "object"]}, "author": {"type": "string"}, "author_display": maybe("string"), "at": {"type": "integer"}, "reply_count": {"type": "integer"}, "last_reply_at": maybe("integer"),
            "participants": {"type": "array", "items": {"type": "string"}}, "can_remove": {"type": "boolean"}}});
        serde_json::from_value(json!({
            "id": ID, "version": "0.1.0", "name": "Comments", "namespaces": ["comments"],
            "description": "Comments and answers on anything: a task, a page, a picture. Who may see the item reads them, and who may change it writes them",
            "requires": {"plugins": [nuah_access::ID], "capabilities": ["emit", "call:@nuah/access:access.may"], "extension_points": ["comments.item@^1"]},
            "defines": {"extension_points": {"comments.item": {"policy": "first", "version": "1.0.0",
                "description": "The comments on an item, from the plugin that keeps it: `audience` hears of every one, and `about` is told with it. Null for an item of another plugin and for one that takes no comments now. Who may read, write or look after them is not asked here: that is who may see, change or manage the item (`access.item`), and it was asked before",
                "input": {"type": "object", "required": ["on"], "properties": {"on": on}},
                "output": {"type": ["object", "null"], "required": ["audience"], "additionalProperties": false, "properties": {"audience": {"type": "object"}, "about": {"type": "object"}}}}}},
            "provides": [{"extension_point": "activity.source", "optional": true}, {"extension_point": "exports.part", "optional": true, "data": {"parts": ["comments"]}}, {"extension_point": "triggers.event", "optional": true, "data": {"events": [{"id": "comments.added", "kind": "comments.added", "title": "A comment is added", "icon": "comment",
                "fields": [{"name": "comment", "title": "Comment", "path": "text"}, {"name": "by", "title": "Written by", "path": "comment.author_display"}]}]}}],
            "permissions": {
                "comments.read": {"description": "Read the comments on what you can see", "default": ["admin", "member"]},
                "comments.write": {"description": "Comment on what you may change", "default": ["admin", "member"]},
                "comments.import": {"description": "Bring in comments written elsewhere, with their writers and times: whoever holds this can write in anyone's name", "default": []}},
            "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/comments.json")).expect("the schema file is JSON")},
            "events": {"comments.added": {}, "comments.removed": {}, "comments.imported": {}},
            "listeners": [{"id": "comments.follow", "on": ["*"], "handler": "comments.follow"}],
            "operations": {
                "comments.add": {"kind": "command", "permission": "comments.write", "description": "Comment on an item, or answer a comment with `parent`",
                    "reasons": {"comments.bad_parent": "An answer goes to a comment of the same item that is not an answer itself", "comments.read_only": "You may read the comments here, not write any"},
                    "input": {"type": "object", "required": ["on", "body"], "additionalProperties": false, "properties": {"on": on, "place": place, "body": {"type": ["string", "object"]}, "kind": {"type": "string", "enum": ["comment", "update"]}, "parent": maybe("string")}},
                    "output": one},
                "comments.list": {"kind": "query", "permission": "comments.read", "description": "The comments on an item, oldest first; only those that are not answers with roots=true, or the answers to one with `parent`. Newest first with newest=true: go on with `before` (and `tie`, the last id of that moment)",
                    "input": {"type": "object", "required": ["on"], "additionalProperties": false, "properties": {"on": on, "place": place, "roots": {"type": "boolean"}, "parent": id, "newest": {"type": "boolean"}, "before": {"type": "integer"}, "tie": id,
                        "after": {"type": "string", "maxLength": 300, "description": "`next` of the page before"}, "limit": {"type": "integer", "minimum": 1, "maximum": 500}}},
                    "output": {"type": "object", "required": ["comments"], "properties": {"comments": {"type": "array", "items": one}, "next": maybe("string")}}},
                "comments.each": {"kind": "query", "permission": "comments.read", "description": "The comments on several items, one item after the other and oldest first. An item you cannot see, or that takes none, is passed over; `known` when there was one that is not",
                    "input": {"type": "object", "required": ["on"], "additionalProperties": false, "properties": {"on": {"type": "array", "minItems": 1, "maxItems": 500, "items": on}, "after": {"type": "string", "maxLength": 300, "description": "`next` of the page before"}, "limit": {"type": "integer", "minimum": 1, "maximum": 500}}},
                    "output": {"type": "object", "required": ["comments", "known"], "properties": {"comments": {"type": "array", "items": one}, "known": {"type": "boolean"}, "next": maybe("string")}}},
                "comments.counts": {"kind": "query", "permission": "comments.read", "description": "How many comments, without their answers, each part of an item has",
                    "input": {"type": "object", "required": ["on"], "additionalProperties": false, "properties": {"on": on}}, "output": {"type": "object", "required": ["counts"], "properties": {"counts": {"type": "object"}}}},
                "comments.remove": {"kind": "command", "permission": "comments.write", "description": "Remove a comment and its answers (whoever wrote it, or whoever looks after the item)", "output": {"type": "object", "required": ["on"], "properties": {"on": on}},
                    "reasons": {"comments.not_yours": "Only who wrote it, or who looks after the item, can remove a comment", "comments.read_only": "You may read the comments here, not write any"},
                    "input": {"type": "object", "required": ["id"], "additionalProperties": false, "properties": {"id": id, "on": on}}},
                "comments.import": {"kind": "command", "permission": "comments.import", "description": "Bring in comments written elsewhere as they are: id, writer, time and answers. One that is already here is left alone, so it is safe to repeat",
                    "input": {"type": "object", "required": ["comments"], "additionalProperties": false, "properties": {"comments": {"type": "array", "maxItems": 2000, "items": {"type": "object", "required": ["id", "on", "body", "author", "at", "audience"], "additionalProperties": false, "properties": {
                        "id": id, "on": on, "place": maybe("string"), "kind": {"type": "string"}, "parent": maybe("string"), "body": {"type": ["string", "object"]}, "author": {"type": "string"}, "author_display": maybe("string"), "at": {"type": "integer"},
                        "reply_count": {"type": "integer", "minimum": 0}, "last_reply_at": maybe("integer"), "participants": {"type": "array", "items": {"type": "string"}}, "about": {"type": "object"}, "audience": {"type": "object"}}}}}},
                    "output": {"type": "object", "required": ["imported"], "properties": {"imported": {"type": "integer"}}}}
            }
        }))
        .expect("a valid manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.provide("triggers.event", |_, _| Ok(json!({})));
        b.op("comments.add", |tx, i| {
            let it = writable(tx, &i["on"])?;
            check_body(&i["body"])?;
            let (on, place) = (key(&i["on"]), or_null(&i, "place"));
            let mut root = None;
            if let Some(p) = i["parent"].as_str() {
                root = tx.get(COMMENTS, p)?.filter(|c| c.body["on"] == on.as_str() && or_null(&c.body, "parent").is_null() && or_null(&c.body, "place") == place);
                if root.is_none() {
                    return Err(Error::reason(Category::Invalid, "comments.bad_parent", "An answer goes to a comment of the same item that is not an answer itself"));
                }
            }
            let (me, now) = (tx.who().clone(), tx.now());
            let d = tx.create(COMMENTS, json!({"on": on, "place": place, "kind": i["kind"].as_str().unwrap_or("comment"), "parent": or_null(&i, "parent"), "body": i["body"], "author": me.subject, "author_display": me.display,
                "at": now, "reply_count": 0, "participants": [], "about": if it.about.is_object() { it.about.clone() } else { json!({}) }, "audience": it.audience}))?;
            if let Some(r) = root {
                let mut b = r.body;
                b["reply_count"] = json!(b["reply_count"].as_u64().unwrap_or(0) + 1);
                b["last_reply_at"] = json!(now);
                let mut who = strings(&b["participants"]);
                if !who.contains(&me.subject) && who.len() < NAMED {
                    who.push(me.subject);
                }
                b["participants"] = json!(who);
                tx.put(COMMENTS, &r.id, b, Expect::Rev(r.rev))?;
            }
            tx.emit("comments.added", it.audience, told(&it.about, json!({"on": i["on"], "comment": view(&d), "text": plain(&i["body"]), "refs": mentions(&d.id, &i["body"])})))?;
            Ok(view(&d))
        });
        b.op("comments.list", |tx, i| {
            let it = item(tx, &i["on"])?;
            listed(tx, &it, &i)
        });
        // Everybody's right is asked for all the items together: a project of a thousand tasks is one question for every two hundred.
        b.op("comments.each", |tx, i| {
            let on = i["on"].as_array().cloned().unwrap_or_default();
            on.iter().try_for_each(check_kind)?;
            // where the page before stopped: at which of the items, and how far into its comments
            let (from, mut after) = match i["after"].as_str() {
                Some(c) => c.split_once('|').and_then(|(n, c)| Some((n.parse::<usize>().ok()?, Some(c.to_string()).filter(|c| !c.is_empty())))).ok_or_else(|| Error::invalid("after", "is not a place in this list"))?,
                None => (0, None),
            };
            let limit = i["limit"].as_u64().unwrap_or(500) as usize;
            let (mut out, mut known) = (vec![], false);
            let rest = on.get(from..).unwrap_or_default();
            let rights = if rest.is_empty() { vec![] } else { nuah_access::may_each(tx, rest)? };
            for (n, (on, rights)) in rest.iter().zip(rights).enumerate() {
                let page = |out: Vec<Value>, c: &str| Ok(json!({"comments": out, "known": true, "next": format!("{}|{c}", from + n)}));
                if out.len() == limit {
                    return page(out, "");
                }
                let after = after.take(); // belongs to this item only, also when it was closed since
                let Some(it) = said(tx, on, rights)? else { continue };
                known = true;
                let got = listed(tx, &it, &json!({"on": on, "limit": limit - out.len(), "after": after}))?;
                out.extend(got["comments"].as_array().into_iter().flatten().cloned());
                if let Some(c) = got["next"].as_str() {
                    return page(out, c);
                }
            }
            Ok(json!({"comments": out, "known": known, "next": null}))
        });
        // The comments on an item, for a feed about it: the answers to one are told by how many there are.
        b.provide("activity.source", |tx, i| {
            let mut ask = json!({"on": i["on"], "roots": true, "newest": true, "limit": i["limit"]});
            for k in ["before", "tie"] {
                if !i[k].is_null() {
                    ask[k] = i[k].clone();
                }
            }
            let Some(got) = open(tx.call("comments.list", ask))? else { return Ok(Value::Null) };
            let about = item(tx, &i["on"])?.about;
            Ok(json!({"items": got["comments"].as_array().into_iter().flatten().map(|c| json!({"at": c["at"], "source": "comments", "kind": c["kind"], "id": c["id"], "actor": c["author"], "actor_display": c["author_display"],
                "on": c["on"], "place": c["place"], "about": about, "body": c["body"], "reply_count": c["reply_count"], "participants": c["participants"]})).collect::<Vec<_>>()}))
        });
        // The comments and answers on an item, oldest first, to be taken out of the product: as they are kept, not what the reader may do with them.
        b.provide("exports.part", |tx, i| {
            if i["of"].as_str().is_some_and(|p| p != ID) {
                return Ok(Value::Null);
            }
            let mut ask = json!({"on": i["on"], "limit": i["limit"].as_u64().unwrap_or(500).clamp(1, 500)});
            if i["after"].is_string() {
                ask["after"] = i["after"].clone();
            }
            let Some(got) = open(tx.call("comments.each", ask))? else { return Ok(Value::Null) };
            if got["known"] != true && !i["after"].is_string() {
                return Ok(Value::Null);
            }
            let mut items = got["comments"].as_array().cloned().unwrap_or_default();
            items.iter_mut().filter_map(Value::as_object_mut).for_each(|c| {
                c.remove("can_remove");
            });
            Ok(json!({"name": "comments", "items": items, "next": got["next"]}))
        });
        b.op("comments.counts", |tx, i| {
            item(tx, &i["on"])?;
            let mut counts = serde_json::Map::new();
            for d in all(tx, Query::new().eq("on", key(&i["on"]).as_str()).eq("parent", Value::Null))? {
                if let Some(p) = d.body["place"].as_str() {
                    let n = counts.get(p).and_then(|n| n.as_u64()).unwrap_or(0) + 1;
                    counts.insert(p.into(), json!(n));
                }
            }
            Ok(json!({"counts": counts}))
        });
        b.op("comments.remove", |tx, i| {
            let gone = || Error::not_found("comment");
            let c = tx.get(COMMENTS, text(&i, "id"))?.filter(|c| i["on"].is_null() || c.body["on"] == key(&i["on"]).as_str()).ok_or_else(gone)?;
            // one on an item this person cannot see is one they cannot see
            let it = writable(tx, &view(&c)["on"]).map_err(|e| if e.category == Category::NotFound { gone() } else { e })?;
            if !it.rights.may("manage") && text(&c.body, "author") != tx.who().subject {
                return Err(Error::reason(Category::Denied, "comments.not_yours", "Only who wrote it, or who looks after the item, can remove a comment"));
            }
            for r in all(tx, Query::new().eq("parent", c.id.as_str()))? {
                goes_along(tx, &r)?;
            }
            if let Some(mut root) = c.body["parent"].as_str().map(|p| tx.get(COMMENTS, p)).transpose()?.flatten() {
                root.body["reply_count"] = json!(root.body["reply_count"].as_u64().unwrap_or(1).saturating_sub(1));
                tx.put(COMMENTS, &root.id, root.body, Expect::Rev(root.rev))?;
            }
            tx.delete(COMMENTS, &c.id)?;
            tx.emit("comments.removed", it.audience, told(&it.about, json!({"on": view(&c)["on"], "comment": c.id, "refs": mentions(&c.id, &Value::Null)})))?;
            Ok(json!({"on": view(&c)["on"]}))
        });
        b.op("comments.import", |tx, i| {
            let mut items: Vec<&Value> = i["comments"].as_array().into_iter().flatten().collect();
            // a comment before its answers
            items.sort_by_key(|c| !or_null(c, "parent").is_null());
            let mut n = 0;
            for c in items {
                let id = text(c, "id");
                check_kind(&c["on"])?;
                if tx.get(COMMENTS, id)?.is_some() {
                    continue;
                }
                let audience: Audience = serde_json::from_value(c["audience"].clone()).map_err(|e| Error::invalid("audience", &e.to_string()))?;
                let mut body = json!({"on": key(&c["on"]), "kind": c["kind"].as_str().unwrap_or("comment"), "reply_count": 0, "participants": [], "about": {}});
                for (k, v) in c.as_object().into_iter().flatten().filter(|(k, v)| !matches!(k.as_str(), "id" | "on") && !v.is_null()) {
                    body[k] = v.clone();
                }
                for k in ["place", "parent"] {
                    body[k] = or_null(c, k);
                }
                tx.put(COMMENTS, id, body, Expect::Any)?;
                tx.emit("comments.imported", audience, told(&c["about"], json!({"on": c["on"], "comment": id, "refs": mentions(id, &c["body"])})))?;
                n += 1;
            }
            Ok(json!({"imported": n}))
        });
        // An Event that something was removed names what is gone, as it does for the index of entities. Only such an Event counts: an item
        // that merely leaves the index (a task put in the archive) keeps its comments.
        b.listener("comments.follow", |tx, d| {
            if !d.event.kind.ends_with(".removed") {
                return Ok(());
            }
            let e = &d.event.data;
            for gone in e["entities"].as_array().into_iter().flatten().chain([&e["entity"]]).filter(|x| x["removed"] == true) {
                // a plugin speaks for its own items only
                if text(gone, "kind").split('.').next() != d.event.kind.split('.').next() {
                    continue;
                }
                for c in all(tx, Query::new().eq("on", format!("{}:{}", text(gone, "kind"), text(gone, "id")).as_str()))? {
                    goes_along(tx, &c)?;
                }
            }
            Ok(())
        });
    }
}
