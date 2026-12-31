// SPDX-License-Identifier: Apache-2.0
//! `docs`: the documents of a project. A document has a kind, drafts and versions. A kind that binds (a decision, say) counts only when a
//! draft was approved, and the approval is for exactly the draft that was shown; any other kind counts as soon as it is written.
//!
//! Which projects there are, who may see them, which kinds of document they have and whether they have documents at all is the product's to
//! say, at the point `docs.project`. This plugin keeps the texts and knows nothing of what they are about.
mod body;
mod edit;
mod kept;

use nuah_kernel::*;
use serde_json::{json, Value};

const ITEMS: &str = "docs.items";
/// What is being written, by the id of its document: the draft of what binds, and of anything else the document itself.
const DRAFTS: &str = "docs.drafts";
use kept::POINTS;
const VERSIONS: &str = "docs.versions";
const COUNTERS: &str = "docs.counters";
const POINT: &str = "docs.project";
const MAX_DOCS: i64 = 2000;
const MAX_LINKS: usize = 200;
/// How much of a document a search shows, in characters.
const EXCERPT: usize = 200;
/// The kind of item a document is, for who may see it and what happened to it.
const DOC: &str = "docs.doc";

pub struct Docs;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn refuse(reason: &str, why: &str) -> Error {
    Error::reason(Category::Conflict, reason, why)
}

fn none() -> Error {
    Error::reason(Category::NotFound, "docs.none", "there is no such document")
}

fn stale() -> Error {
    refuse("docs.stale", "the document was changed since it was read")
}

/// The project as its product sees it, also while its documents are off; refused when the caller may not read it (or change it, for `write`).
fn project_any(tx: &mut Tx, id: &str, write: bool) -> Result<Value> {
    let p = tx.extension_call(POINT, json!({"project": id, "write": write}))?;
    if p.is_null() { Err(Error::not_found("project")) } else { Ok(p) }
}

fn project(tx: &mut Tx, i: &Value, write: bool) -> Result<Value> {
    let p = project_any(tx, s(i, "project"), write)?;
    if p["off"] == true { Err(refuse("docs.off", "documents are switched off in this project")) } else { Ok(p) }
}

/// A document by its id, or by its number in the project.
fn find(tx: &Tx, i: &Value) -> Result<Doc> {
    let project = s(i, "project");
    let found = match i["number"].as_i64() {
        Some(n) => tx.query(ITEMS, &Query::new().eq("project", project).eq("number", n).limit(1))?.items.into_iter().next(),
        None => tx.get(ITEMS, s(i, "id"))?,
    };
    found.filter(|d| s(&d.body, "project") == project).ok_or_else(none)
}

/// Whether the caller is the person, by their own hand: no work under an approval, no key, no plugin in their name.
fn by_hand(tx: &Tx) -> bool {
    tx.who().via.is_none() && tx.who().acting_for.is_none()
}

/// What only the person does, unless the product lets anybody.
fn person_only(tx: &Tx, p: &Value) -> Result<()> {
    if p["approval"] == "anyone" || by_hand(tx) {
        return Ok(());
    }
    Err(Error::reason(Category::Denied, "docs.only_person", "only the person can do this, signed in themselves"))
}

/// Who may make a draft of this document count. Every way to a yes comes through here.
fn may_approve(tx: &Tx, p: &Value, _: &Doc) -> Result<()> {
    person_only(tx, p)
}

fn binds(p: &Value, kind: &str) -> Option<bool> {
    p["kinds"].as_array()?.iter().find(|k| k["id"] == kind).map(|k| k["binding"] == true)
}

/// The words a new document of this kind begins with.
fn starts<'a>(p: &'a Value, kind: &str) -> Option<&'a str> {
    p["kinds"].as_array()?.iter().find(|k| k["id"] == kind)?["start"].as_str().filter(|t| !t.trim().is_empty())
}

fn row(d: &Doc) -> Value {
    let b = &d.body;
    let mut out = json!({"id": d.id, "draft": b["draft"] == true, "draft_by_agent": b["draft_by_agent"] == true});
    for k in ["number", "kind", "title", "rev", "current", "archived", "replaced_by", "links", "created", "updated"] {
        out[k] = b[k].clone();
    }
    out
}

fn version(tx: &Tx, d: &Doc, n: i64) -> Result<Value> {
    let v = tx.get(VERSIONS, &format!("{}.{n}", d.id))?.map(|v| v.body);
    v.ok_or_else(|| Error::reason(Category::NotFound, "docs.no_version", "there is no such version"))
}

/// A version as something to write on. One from before the blocks is read from its words, with ids that stay the same each time; nothing
/// is kept of that until it is really changed. Every number is that of the version: whoever read an earlier draft has to read again.
fn from_version(d: &Doc, v: &Value) -> Value {
    let what = if v["body"].is_object() { v["body"].clone() } else { body::from_text(s(v, "text"), &format!("{}.{}", d.id, v["version"]), false) };
    let rev = v["rev"].as_i64().unwrap_or(0);
    let touched: serde_json::Map<String, Value> = body::blocks(&what).iter().map(|b| (body::id_of(b).to_string(), json!(rev))).collect();
    let mut out = json!({"project": d.body["project"], "doc": d.id, "body": what, "structure": rev, "head": rev, "touched": touched});
    for k in ["title", "why", "text", "by", "by_agent", "at"] {
        out[k] = v[k].clone();
    }
    out
}

/// What the next writer goes on from: what is being written, else the version that counts.
fn present(tx: &Tx, d: &Doc) -> Result<Value> {
    match tx.get(DRAFTS, &d.id)? {
        Some(r) => Ok(r.body),
        None => Ok(from_version(d, &version(tx, d, d.body["current"].as_i64().unwrap_or(0))?)),
    }
}

/// Gives `said` its numbers as `rev` of the document: what is as it was in `before` keeps those it had.
fn number(said: &mut Value, before: Option<&Value>, rev: i64) {
    let none = Value::Null;
    let old = before.unwrap_or(&none);
    let had: std::collections::HashMap<&str, &Value> = body::blocks(&old["body"]).iter().map(|b| (body::id_of(b), b)).collect();
    let touched: serde_json::Map<String, Value> = body::blocks(&said["body"])
        .iter()
        .map(|b| {
            let id = body::id_of(b);
            let kept = had.get(id).filter(|o| body::same(o, b)).and_then(|_| old["touched"].get(id));
            (id.to_string(), kept.cloned().unwrap_or(json!(rev)))
        })
        .collect();
    let order = |b: &Value| body::blocks(b).iter().map(|b| body::id_of(b).to_string()).collect::<Vec<_>>();
    said["structure"] = if before.is_some() && order(&old["body"]) == order(&said["body"]) { old["structure"].clone() } else { json!(rev) };
    said["head"] = if before.is_some() && old["title"] == said["title"] && old["why"] == said["why"] { old["head"].clone() } else { json!(rev) };
    said["touched"] = Value::Object(touched);
}

/// Makes `said`, which is the document at `rev`, the version that counts: by somebody's yes, or by itself.
fn count(tx: &mut Tx, d: &mut Doc, said: &Value, rev: i64, yes: Option<&str>) -> Result<()> {
    let n = d.body["current"].as_i64().unwrap_or(0) + 1;
    let v = as_version(d, said, n, rev, yes, if yes.is_some() { json!(tx.now()) } else { said["at"].clone() });
    tx.put(VERSIONS, &format!("{}.{n}", d.id), v, Expect::Absent).map_err(no_picture)?;
    d.body["current"] = json!(n);
    d.body["title"] = said["title"].clone();
    Ok(())
}

fn as_version(d: &Doc, said: &Value, n: i64, rev: i64, yes: Option<&str>, at: Value) -> Value {
    let mut v = json!({"project": d.body["project"], "doc": d.id, "version": n, "approved_by": yes, "at": at, "rev": rev, "auto": yes.is_none(), "digest": body::digest(s(&d.body, "kind"), said)});
    for k in ["title", "text", "why", "body", "by", "by_agent"] {
        v[k] = said[k].clone();
    }
    v
}

/// A picture the writer cannot reach, or that is not there, said in the words of this plugin.
fn no_picture(e: Error) -> Error {
    if e.reason.as_deref() != Some("kernel.reference_missing") {
        return e;
    }
    Error::reason(Category::Invalid, "docs.no_picture", "it shows a picture that is not among your files")
}

/// No draft any more: what it said has become a version, or goes.
fn undraft(tx: &mut Tx, d: &mut Doc) -> Result<()> {
    tx.delete(DRAFTS, &d.id)?;
    d.body["draft"] = json!(false);
    d.body["draft_by_agent"] = json!(false);
    Ok(())
}

/// Keeps a changed document, when nobody else changed it meanwhile.
fn keep(tx: &mut Tx, d: &mut Doc) -> Result<()> {
    let done = tx.put(ITEMS, &d.id, d.body.clone(), Expect::Rev(d.rev)).map_err(|e| if e.reason.as_deref() == Some("kernel.stale_revision") { stale() } else { e })?;
    d.rev = done.rev;
    Ok(())
}

/// The same with the count that approvals and later writers name.
fn change(tx: &mut Tx, d: &mut Doc) -> Result<()> {
    d.body["rev"] = json!(d.body["rev"].as_i64().unwrap_or(0) + 1);
    d.body["updated"] = json!(tx.now());
    keep(tx, d)
}

/// Says that something happened to a document: which one, never what is in it.
fn tell(tx: &mut Tx, p: &Value, d: &Doc, what: &str) -> Result<()> {
    let to = serde_json::from_value(p["audience"].clone()).unwrap_or_else(|_| Audience::subject(&tx.who().subject));
    tx.emit(what, to, json!({"project": d.body["project"], "doc": d.id, "kind": d.body["kind"], "version": d.body["current"]}))
}

/// Deletes everything of `coll` whose `field` is `is`; how many there were.
fn clear(tx: &mut Tx, coll: &str, field: &str, is: &str) -> Result<usize> {
    let mut n = 0;
    loop {
        let page = tx.query(coll, &Query::new().eq(field, is).limit(200))?;
        if page.items.is_empty() {
            return Ok(n);
        }
        for d in page.items {
            tx.delete(coll, &d.id)?;
            n += 1;
        }
    }
}

/// Small letters, and for each of their bytes the character of `text` it comes from: some letters grow when they are made small.
fn small(text: &str) -> (String, Vec<usize>) {
    let (mut low, mut at) = (String::with_capacity(text.len()), vec![]);
    for (n, c) in text.chars().enumerate() {
        for l in c.to_lowercase() {
            low.push(l);
            at.resize(low.len(), n);
        }
    }
    (low, at)
}

/// Whether every word is in the title or the text, and then whether one is in the title, and the piece of the text around the first word in it.
fn hit(said: &Value, words: &[String]) -> Option<(bool, String)> {
    let ((title, _), (low, at)) = (small(s(said, "title")), small(s(said, "text")));
    if !words.iter().all(|w| title.contains(w.as_str()) || low.contains(w.as_str())) {
        return None;
    }
    let first = words.iter().filter_map(|w| low.find(w.as_str())).min().map_or(0, |b| at[b]);
    let piece: String = s(said, "text").chars().skip(first.saturating_sub(EXCERPT / 4)).take(EXCERPT).collect();
    Some((words.iter().any(|w| title.contains(w.as_str())), piece.split_whitespace().collect::<Vec<_>>().join(" ")))
}

/// Takes a document out of the list or puts it back.
fn shelve(tx: &mut Tx, i: &Value, away: bool) -> Result<Value> {
    let p = project(tx, i, true)?;
    let mut d = find(tx, i)?;
    person_only(tx, &p)?;
    if let Some(n) = i["replaced_by"].as_i64() {
        find(tx, &json!({"project": i["project"], "number": n}))?;
    }
    if (d.body["archived"] == true) != away {
        d.body["archived"] = json!(away);
        d.body["replaced_by"] = i["replaced_by"].clone();
        d.body["updated"] = json!(tx.now());
        keep(tx, &mut d)?;
        tell(tx, &p, &d, if away { "docs.archived" } else { "docs.restored" })?;
    }
    Ok(row(&d))
}

/// The next number of a document in a project, never used again. The audience is kept beside it: once the project is gone, it says whose it was.
fn next_number(tx: &mut Tx, project: &str, p: &Value) -> Result<i64> {
    let cur = tx.get(COUNTERS, project)?;
    let n = cur.as_ref().and_then(|d| d.body["next"].as_i64()).unwrap_or(1);
    tx.put(COUNTERS, project, json!({"next": n + 1, "audience": p["audience"]}), cur.map_or(Expect::Absent, |d| Expect::Rev(d.rev)))?;
    Ok(n)
}

/// All documents of a project, the newest change first.
fn all(tx: &Tx, project: &str) -> Result<Vec<Doc>> {
    let (mut out, mut from) = (vec![], Some(0));
    while let Some(n) = from {
        let page = tx.query(ITEMS, &Query::new().eq("project", project).desc("updated").limit(200).offset(n))?;
        out.extend(page.items);
        from = page.next;
    }
    Ok(out)
}

fn write(tx: &mut Tx, i: &Value) -> Result<Value> {
    let p = project(tx, i, true)?;
    let old = if i["number"].is_null() && i["id"].is_null() { None } else { Some(find(tx, i)?) };
    let kind = match (&old, i["kind"].as_str()) {
        (Some(d), Some(k)) if k != s(&d.body, "kind") => return Err(refuse("docs.kind_fixed", "the kind of a document does not change")),
        (Some(d), _) => s(&d.body, "kind").to_string(),
        (None, k) => k.unwrap_or("").to_string(),
    };
    let binding = binds(&p, &kind).ok_or_else(|| Error::reason(Category::Invalid, "docs.bad_kind", "this project has no such kind of document").with_params(json!({"kinds": p["kinds"]})))?;
    let before = match &old {
        Some(d) if d.body["archived"] == true => return Err(refuse("docs.archived", "it is in the archive: bring it back first")),
        Some(d) if i["base"] != d.body["rev"] => return Err(stale()),
        Some(d) => Some(present(tx, d)?),
        None => None,
    };
    let hand = by_hand(tx);
    let mut said = json!({"project": i["project"], "by": tx.who().subject, "by_agent": !hand, "at": tx.now()});
    for k in ["title", "why"] {
        let x = i[k].as_str().or(before.as_ref().and_then(|b| b[k].as_str())).unwrap_or("");
        said[k] = json!(if k == "title" { x.trim() } else { x });
    }
    if s(&said, "title").is_empty() {
        return Err(Error::invalid("title", "is missing"));
    }
    let was = before.as_ref().map(|b| &b["body"]);
    said["body"] = match (i["text"].as_str(), &i["body"], was) {
        (Some(_), Value::Object(_), _) => return Err(Error::invalid("body", "goes in place of the text, not beside it")),
        (Some(text), ..) if !text.trim().is_empty() => {
            let mut b = body::from_text(text, &tx.new_id(), true);
            was.into_iter().for_each(|w| body::keep_ids(&mut b, w));
            body::measure(&b, was)?;
            b
        }
        (None, b @ Value::Object(_), _) => body::accept(b, was, tx)?,
        (None, _, Some(w)) => w.clone(),
        (None, _, None) if starts(&p, &kind).is_some() => body::from_text(starts(&p, &kind).unwrap_or(""), &tx.new_id(), true),
        _ => return Err(Error::invalid("text", "is missing")),
    };
    if !hand && body::says_nothing(&said["body"]) {
        return Err(Error::invalid("body", "says nothing"));
    }
    // words nobody touched stay as they are, to the letter
    said["text"] = match &before {
        Some(b) if b["body"] == said["body"] => b["text"].clone(),
        _ => json!(body::text_of(&said["body"])),
    };
    let mut d = match old {
        Some(d) => d,
        None => {
            if tx.query(ITEMS, &Query::new().eq("project", s(i, "project")).limit(1).offset(MAX_DOCS as usize - 1))?.items.len() == 1 {
                return Err(refuse("docs.too_many", "this project has the most documents allowed"));
            }
            let number = next_number(tx, s(i, "project"), &p)?;
            tx.create(ITEMS, json!({"project": i["project"], "number": number, "kind": kind, "title": said["title"], "rev": 0, "current": null, "draft": false, "draft_by_agent": false, "archived": false, "replaced_by": null, "links": [], "created": tx.now(), "updated": tx.now()}))?
        }
    };
    let whole = !i["text"].is_null() || i["body"].is_object();
    save(tx, &p, &mut d, said, before.as_ref(), binding, whole.then_some("replaced"))?;
    Ok(row(&d))
}

/// Keeps what was written: as the draft of a kind that binds, else as the document itself. Returns it with its numbers. `why` is said when
/// what stood there has to be kept whatever else.
fn save(tx: &mut Tx, p: &Value, d: &mut Doc, mut said: Value, before: Option<&Value>, binding: bool, why: Option<&str>) -> Result<Value> {
    let rev = d.body["rev"].as_i64().unwrap_or(0) + 1;
    said["doc"] = json!(d.id);
    number(&mut said, before, rev);
    kept::before(tx, d, binding, &said, why)?;
    if binding {
        if d.body["current"].is_null() {
            d.body["title"] = said["title"].clone();
        }
        d.body["draft"] = json!(true);
        d.body["draft_by_agent"] = said["by_agent"].clone();
    } else if d.body["current"].is_null() {
        count(tx, d, &said, rev, None)?;
    }
    if !binding {
        d.body["title"] = said["title"].clone();
    }
    tx.put(DRAFTS, &d.id, said.clone(), Expect::Any).map_err(no_picture)?;
    change(tx, d)?;
    tell(tx, p, d, if binding { "docs.drafted" } else { "docs.saved" })?;
    Ok(said)
}

/// Changes single blocks, the title or the reason: each when it is still what the writer read.
fn edit(tx: &mut Tx, i: &Value) -> Result<Value> {
    let p = project(tx, i, true)?;
    let mut d = find(tx, i)?;
    if d.body["archived"] == true {
        return Err(refuse("docs.archived", "it is in the archive: bring it back first"));
    }
    let binding = binds(&p, s(&d.body, "kind")).ok_or_else(|| Error::reason(Category::Invalid, "docs.bad_kind", "this project has no such kind of document"))?;
    let changes = i["changes"].as_array().map_or(&[][..], Vec::as_slice);
    let names = !i["title"].is_null() || !i["why"].is_null();
    if changes.is_empty() && !names {
        return Err(Error::invalid("changes", "says nothing to change"));
    }
    let before = present(tx, &d)?;
    if names && i["head"] != before["head"] {
        return Err(stale().with_params(json!({"head": before["head"]})));
    }
    let mut said = before.clone();
    for k in ["title", "why"] {
        if let Some(x) = i[k].as_str() {
            said[k] = json!(if k == "title" { x.trim() } else { x });
        }
    }
    if s(&said, "title").is_empty() {
        return Err(Error::invalid("title", "is missing"));
    }
    let made = edit::apply(&mut said, &i["structure"], changes, || tx.new_id())?;
    if !changes.is_empty() {
        body::measure(&said["body"], Some(&before["body"]))?;
        said["text"] = json!(body::text_of(&said["body"]));
    }
    said["by"] = json!(tx.who().subject);
    said["by_agent"] = json!(!by_hand(tx));
    said["at"] = json!(tx.now());
    let said = save(tx, &p, &mut d, said, Some(&before), binding, None)?;
    let mut out = row(&d);
    out["touched"] = said["touched"].as_object().into_iter().flatten().filter(|(_, r)| **r == d.body["rev"]).map(|(k, r)| (k.clone(), r.clone())).collect::<serde_json::Map<_, _>>().into();
    out["structure"] = said["structure"].clone();
    out["head"] = said["head"].clone();
    out["made"] = json!(made);
    out["digest"] = json!(body::digest(s(&d.body, "kind"), &said));
    Ok(out)
}

/// Writes again what a point or a version says: as a draft, or for a kind that does not bind as the document.
fn bring_back(tx: &mut Tx, i: &Value) -> Result<Value> {
    let p = project(tx, i, true)?;
    let mut d = find(tx, i)?;
    if d.body["archived"] == true {
        return Err(refuse("docs.archived", "it is in the archive: bring it back first"));
    }
    let binding = binds(&p, s(&d.body, "kind")).ok_or_else(|| Error::reason(Category::Invalid, "docs.bad_kind", "this project has no such kind of document"))?;
    if i["base"] != d.body["rev"] {
        return Err(stale());
    }
    let mut said = match (i["point"].as_str(), i["version"].as_i64()) {
        (Some(id), None) => kept::get(tx, &d, id)?,
        (None, Some(n)) => from_version(&d, &version(tx, &d, n)?),
        _ => return Err(Error::invalid("point", "or a version: exactly one of them is brought back")),
    };
    for k in ["reason", "rev"] {
        said.as_object_mut().and_then(|o| o.remove(k));
    }
    said["by"] = json!(tx.who().subject);
    said["by_agent"] = json!(!by_hand(tx));
    said["at"] = json!(tx.now());
    let before = present(tx, &d)?;
    save(tx, &p, &mut d, said, Some(&before), binding, Some("brought_back"))?;
    Ok(row(&d))
}

/// What a reader asked for: a version, the draft, or what counts now. With it which of them it is.
fn shown(tx: &Tx, d: &Doc, i: &Value) -> Result<(Value, &'static str)> {
    let written = tx.get(DRAFTS, &d.id)?.map(|r| r.body);
    // what is written of a kind that binds is a draft; of any other it is the document
    let is_draft = d.body["draft"] == true;
    match (i["version"].as_i64(), i["draft"] == true, d.body["current"].as_i64(), written) {
        (Some(n), ..) => Ok((version(tx, d, n)?, "version")),
        (None, false, Some(n), Some(mut r)) if !is_draft => {
            r["version"] = json!(n);
            Ok((r, "current"))
        }
        (None, false, Some(n), _) => Ok((version(tx, d, n)?, "current")),
        (None, _, _, Some(r)) if is_draft => Ok((r, "draft")),
        _ => Err(refuse("docs.no_draft", "it has no draft")),
    }
}

impl Plugin for Docs {
    fn manifest(&self) -> Manifest {
        let one = |more: Value, required: &[&str]| {
            let mut p = json!({"project": {"type": "string", "maxLength": 200}, "id": {"type": "string", "maxLength": 200}, "number": {"type": "integer", "minimum": 1}});
            p.as_object_mut().into_iter().for_each(|o| o.extend(more.as_object().cloned().unwrap_or_default()));
            let need: Vec<&str> = ["project"].iter().chain(required).copied().collect();
            json!({"type": "object", "required": need, "properties": p, "additionalProperties": false})
        };
        let of = |more: Value, required: &[&str]| {
            let mut v = one(more, required);
            v["properties"].as_object_mut().into_iter().for_each(|o| {
                o.remove("id");
                o.remove("number");
            });
            v
        };
        let rev = json!({"type": "integer", "minimum": 0, "description": "`rev` of the document as it was read"});
        let known = json!({"docs.none": "There is no such document", "docs.off": "Documents are switched off in this project", "docs.stale": "The document was changed since it was read", "docs.no_draft": "It has no draft",
            "docs.no_version": "There is no such version", "docs.no_point": "There is no such point", "docs.only_person": "Only the person can do this, signed in themselves", "docs.bad_kind": "This project has no such kind of document", "docs.kind_fixed": "The kind of a document does not change",
            "docs.too_many": "This project has the most documents allowed", "docs.archived": "It is in the archive", "docs.many_links": "It has the most links allowed", "docs.empty": "It says nothing yet",
            "docs.too_big": "It is larger than a document may be", "docs.bad_body": "Its blocks are not in a form that is known here", "docs.no_picture": "It shows a picture that is not among your files",
            "docs.no_block": "There is no such block", "docs.bad_change": "A change does not say what to do", "docs.twice": "The same block is changed twice in one edit", "docs.not_found_once": "The words to find do not stand in the block exactly once",
            "docs.one_block": "One block stays one block", "docs.shorter": "It would lose more than half of its items or rows", "docs.only_whole": "It can only be moved or removed", "docs.project_exists": "That project is still there"});
        let link = json!({"type": "array", "maxItems": MAX_LINKS, "items": {"type": "object", "required": ["type", "id"], "additionalProperties": false, "properties": {"type": {"type": "string", "minLength": 3, "maxLength": 80}, "id": {"type": "string", "minLength": 1, "maxLength": 200}}}});
        let change = json!({"type": "object", "required": ["op"], "additionalProperties": false, "properties": {
            "op": {"enum": ["replace", "change", "insert", "move", "remove"]}, "id": {"type": "string", "maxLength": 40}, "rev": {"type": "integer", "minimum": 0, "description": "`rev` of the block as it was read"},
            "node": {"type": "object"}, "nodes": {"type": "array", "maxItems": body::MAX_BLOCKS, "items": {"type": "object"}}, "text": {"type": "string", "maxLength": body::MAX_TEXT},
            "find": {"type": "string", "maxLength": body::MAX_TEXT}, "put": {"type": "string", "maxLength": body::MAX_TEXT}, "shorter": {"type": "boolean", "description": "Yes, it loses more than half of its items or rows"},
            "after": {"type": "string", "maxLength": 40, "description": "A block's id, or `start`"}, "before": {"type": "string", "maxLength": 40, "description": "A block's id, or `end`"}}});
        let why = |names: &[&str]| -> Value { names.iter().map(|n| (format!("docs.{n}"), known[format!("docs.{n}")].clone())).collect::<serde_json::Map<_, _>>().into() };
        serde_json::from_value(json!({
            "id": "@nuah/docs", "version": "0.2.0", "name": "Documents", "namespaces": ["docs"],
            "description": "Documents of a project, with drafts and versions. What binds counts only once a person approved exactly that draft",
            "requires": {"extension_points": ["docs.project@^1"], "capabilities": ["emit"]},
            "defines": {"extension_points": {POINT: {"version": "1.0.0", "policy": "single",
                "description": "The project documents belong to. Answers {id, name, audience, kinds [{id, title, binding}]} or refuses one the caller may not read (or change, for write). `off`: it has no documents for now. `approval`: `person` (as when left out) or `anyone`. `type`: what kind of item the project is",
                "input": {"type": "object", "required": ["project"], "properties": {"project": {"type": "string"}, "write": {"type": "boolean"}}}}}},
            "provides": [{"extension_point": "access.item", "optional": true, "data": {"types": [DOC]}}],
            "events": {"docs.drafted": {}, "docs.saved": {}, "docs.approved": {}, "docs.archived": {}, "docs.restored": {}, "docs.removed": {}},
            "permissions": {"docs.read": {"description": "Read the documents of projects you can see", "default": ["admin", "member"]},
                "docs.write": {"description": "Write the documents of projects you can change", "default": ["admin", "member"]}},
            "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/docs.json")).expect("the docs schema")},
            "operations": {
                "docs.list": {"kind": "query", "permission": "docs.read", "description": "The documents of a project without their texts, the newest change first",
                    "input": of(json!({"kind": {"type": "string", "maxLength": 40}, "state": {"enum": ["draft", "approved"]}, "archived": {"type": "boolean"}}), &[]), "reasons": why(&["off"])},
                "docs.get": {"kind": "query", "permission": "docs.read", "description": "One document whole: what counts now (its draft when nothing does yet), a version, or its draft. With `blocks` also its blocks, their numbers and the digest an approval names",
                    "input": one(json!({"version": {"type": "integer", "minimum": 1}, "draft": {"type": "boolean"}, "blocks": {"type": "boolean"}}), &[]), "reasons": why(&["off", "none", "no_version", "no_draft"])},
                "docs.versions": {"kind": "query", "permission": "docs.read", "description": "The versions of a document, newest first", "input": one(json!({}), &[]), "reasons": why(&["off", "none"])},
                "docs.write": {"kind": "command", "permission": "docs.write", "description": "Write a new document, or change one read at `base`, with its words as Markdown (`text`) or its blocks (`body`). What binds is kept as a draft; anything else counts at once",
                    "input": one(json!({"kind": {"type": "string", "maxLength": 40}, "title": {"type": "string", "minLength": 1, "maxLength": 200}, "text": {"type": "string", "minLength": 1, "maxLength": body::MAX_TEXT}, "body": {"type": "object"}, "why": {"type": "string", "maxLength": 2000}, "base": rev}), &[]),
                    "reasons": why(&["off", "none", "stale", "bad_kind", "kind_fixed", "too_many", "archived", "too_big", "bad_body", "no_picture"])},
                "docs.edit": {"kind": "command", "permission": "docs.write", "description": "Change single blocks, with words (`text`) or as blocks (`node`): replace or change one read at its `rev`, insert, move or remove with the `structure` that was read, or give another title or reason with `head`. All of it or nothing",
                    "input": one(json!({"changes": {"type": "array", "maxItems": 200, "items": change}, "structure": {"type": "integer", "minimum": 0}, "title": {"type": "string", "maxLength": 200}, "why": {"type": "string", "maxLength": 2000}, "head": {"type": "integer", "minimum": 0}}), &[]),
                    "reasons": why(&["off", "none", "stale", "archived", "bad_kind", "too_big", "bad_body", "no_picture", "no_block", "bad_change", "twice", "not_found_once", "one_block", "shorter", "only_whole"])},
                "docs.blocks": {"kind": "query", "permission": "docs.read", "description": "The blocks of a document as words, each with its id and number: as many whole ones as there is `room` for. Go on with `next` as `after`. `outline` gives the headings alone, `section` what stands under one of them. One larger than the room comes alone, without its words; `from` reads it in slices",
                    "input": one(json!({"version": {"type": "integer", "minimum": 1}, "draft": {"type": "boolean"}, "rev": rev, "outline": {"type": "boolean"}, "section": {"type": "string", "maxLength": 40}, "ids": {"type": "array", "maxItems": 200, "items": {"type": "string", "maxLength": 40}},
                        "after": {"type": "string", "maxLength": 40}, "room": {"type": "integer", "minimum": 100, "maximum": 200000}, "from": {"type": "integer", "minimum": 0}}), &[]), "reasons": why(&["off", "none", "no_version", "no_draft", "stale", "no_block"])},
                "docs.approve": {"kind": "command", "permission": "docs.write", "description": "Make the draft that was read at `rev`, and has this `digest`, what counts", "input": one(json!({"rev": rev, "digest": {"type": "string", "maxLength": 100, "description": "As it was given with the blocks that were shown"}}), &["rev", "digest"]), "reasons": why(&["off", "none", "stale", "no_draft", "only_person", "archived", "empty"])},
                "docs.settle": {"kind": "command", "permission": "docs.write", "description": "Make what a document that does not bind says now a version, when it is not one yet", "input": one(json!({}), &[]), "reasons": why(&["off", "none", "bad_kind"])},
                "docs.points": {"kind": "query", "permission": "docs.read", "description": "What a draft said before it was replaced, thrown away or written on by somebody else, the newest first", "input": one(json!({}), &[]), "reasons": why(&["off", "none"])},
                "docs.point": {"kind": "query", "permission": "docs.read", "description": "One of these whole", "input": one(json!({"point": {"type": "string", "maxLength": 240}}), &["point"]), "reasons": why(&["off", "none", "no_point"])},
                "docs.bring_back": {"kind": "command", "permission": "docs.write", "description": "Write again what a `point` or a `version` says, on the document as it was read at `base`: what binds becomes a draft and waits for its yes",
                    "input": one(json!({"base": rev, "point": {"type": "string", "maxLength": 240}, "version": {"type": "integer", "minimum": 1}}), &["base"]), "reasons": why(&["off", "none", "stale", "archived", "bad_kind", "no_version", "no_point", "no_picture"])},
                "docs.draft.drop": {"kind": "command", "permission": "docs.write", "description": "Throw a draft away: it stays among the points. A document that never counted goes with it, whole", "input": one(json!({"rev": rev}), &["rev"]), "reasons": why(&["off", "none", "stale", "no_draft", "only_person", "archived"])},
                "docs.search": {"kind": "query", "permission": "docs.read", "description": "The documents of a project that hold every one of some words, as they are written: a word in a title first. With `drafts` also those whose draft does",
                    "input": of(json!({"words": {"type": "string", "minLength": 1, "maxLength": 200}, "drafts": {"type": "boolean"}, "limit": {"type": "integer", "minimum": 1, "maximum": 50}}), &["words"]), "reasons": why(&["off"])},
                "docs.link": {"kind": "command", "permission": "docs.write", "description": "Connect a document with other items (`type` and `id`), or part them. It does not change what the document says",
                    "input": one(json!({"add": link, "remove": link}), &[]), "reasons": why(&["off", "none", "archived", "many_links"])},
                "docs.archive": {"kind": "command", "permission": "docs.write", "description": "Take a document out of the list; `replaced_by` names the number of the one that took its place", "input": one(json!({"replaced_by": {"type": "integer", "minimum": 1}}), &[]), "reasons": why(&["off", "none", "only_person"])},
                "docs.restore": {"kind": "command", "permission": "docs.write", "description": "Bring a document back from the archive", "input": one(json!({}), &[]), "reasons": why(&["off", "none", "only_person"])},
                "docs.remove": {"kind": "command", "permission": "docs.write", "description": "Delete a document with its draft and every version. With `rev`, only while it is still as it was then", "input": one(json!({"rev": rev}), &[]), "reasons": why(&["off", "none", "stale", "only_person"])},
                "docs.project_gone": {"kind": "command", "permission": "docs.write", "description": "For a product that deleted a project: removes its documents (refused while the project is still there)", "input": of(json!({}), &[]), "reasons": why(&["project_exists"])},
                "docs.export": {"kind": "query", "permission": "docs.read", "description": "The documents of a project with every text of theirs, to be taken out of the product: also while documents are switched off. Go on with `next` as `after`",
                    "input": of(json!({"after": {"type": "integer", "minimum": 0}}), &[])}
            }
        }))
        .expect("the docs manifest")
    }

    /// A draft or a version needs the pictures it shows for as long as it is there.
    fn references(&self, _: &str, said: &Value) -> Vec<Reference> {
        nuah_richtext::pictures_of(body::blocks(&said["body"])).iter().map(|f| Reference::retains("files.files", f)).collect()
    }

    /// Data version 2: a draft leaves its document's record, and what it says becomes blocks too. Its words stay to the letter.
    fn upgrade(&self, to: u32, collection: &str, batch: &mut Vec<(String, Value)>, tx: &mut Tx) -> Result<()> {
        if to != 2 || collection != ITEMS {
            return Ok(());
        }
        for (id, item) in batch {
            let draft = item["draft"].take();
            item["draft"] = json!(draft.is_object());
            item["draft_by_agent"] = json!(draft["by_agent"] == true);
            if !draft.is_object() {
                continue;
            }
            let mut said = json!({"project": item["project"], "doc": id, "body": body::from_text(s(&draft, "text"), &format!("{id}.draft.{}", item["rev"]), false)});
            for k in ["title", "why", "text", "by", "by_agent", "at"] {
                said[k] = draft[k].clone();
            }
            number(&mut said, None, item["rev"].as_i64().unwrap_or(0));
            tx.put(DRAFTS, id, said, Expect::Any)?;
        }
        Ok(())
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("docs.write", |tx, i| write(tx, &i));
        b.op("docs.edit", |tx, i| edit(tx, &i));
        b.op("docs.bring_back", |tx, i| bring_back(tx, &i));
        b.op("docs.settle", |tx, i| {
            let p = project(tx, &i, true)?;
            let mut d = find(tx, &i)?;
            let binding = binds(&p, s(&d.body, "kind")).ok_or_else(|| Error::reason(Category::Invalid, "docs.bad_kind", "this project has no such kind of document"))?;
            if let Some(now) = tx.get(DRAFTS, &d.id)?.filter(|_| !binding) {
                let had = d.body["current"].clone();
                kept::settle(tx, &mut d, &now.body)?;
                if d.body["current"] != had {
                    keep(tx, &mut d)?;
                }
            }
            Ok(row(&d))
        });
        b.op("docs.points", |tx, i| {
            project(tx, &i, false)?;
            kept::list(tx, &find(tx, &i)?)
        });
        b.op("docs.point", |tx, i| {
            project(tx, &i, false)?;
            let d = find(tx, &i)?;
            let mut out = kept::get(tx, &d, s(&i, "point"))?;
            out["id"] = i["point"].clone();
            out.as_object_mut().into_iter().for_each(|o| o.retain(|k, _| k != "project" && k != "doc"));
            Ok(out)
        });
        b.op("docs.blocks", |tx, i| {
            project(tx, &i, false)?;
            let d = find(tx, &i)?;
            if !i["rev"].is_null() && i["rev"] != d.body["rev"] {
                return Err(stale().with_params(json!({"rev": d.body["rev"]})));
            }
            let (mut said, shown) = shown(tx, &d, &i)?;
            if !said["touched"].is_object() {
                said = from_version(&d, &said);
            }
            let mut out = edit::pages(&said, &i)?;
            out.as_object_mut().into_iter().for_each(|o| o.extend(row(&d).as_object().cloned().unwrap_or_default()));
            for (k, v) in [("title", &said["title"]), ("why", &said["why"]), ("structure", &said["structure"]), ("head", &said["head"]), ("shown", &json!(shown))] {
                out[k] = v.clone();
            }
            Ok(out)
        });
        b.op("docs.list", |tx, i| {
            let p = project(tx, &i, false)?;
            let wanted = |d: &Doc| (d.body["archived"] == true) == (i["archived"] == true) && (i["kind"].is_null() || i["kind"] == d.body["kind"])
                && match i["state"].as_str() { Some("draft") => d.body["draft"] == true, Some(_) => !d.body["current"].is_null(), None => true };
            Ok(json!({"docs": all(tx, s(&i, "project"))?.iter().filter(|d| wanted(d)).map(row).collect::<Vec<_>>(), "kinds": p["kinds"]}))
        });
        b.op("docs.get", |tx, i| {
            project(tx, &i, false)?;
            let d = find(tx, &i)?;
            let (mut said, shown) = shown(tx, &d, &i)?;
            let mut out = row(&d);
            for k in ["title", "text", "why", "by", "by_agent", "approved_by", "at", "version"] {
                out[k] = said[k].clone();
            }
            if i["blocks"] == true {
                if !said["touched"].is_object() {
                    said = from_version(&d, &said);
                }
                for k in ["body", "structure", "head", "touched"] {
                    out[k] = said[k].clone();
                }
                out["digest"] = json!(body::digest(s(&d.body, "kind"), &said));
            }
            out["shown"] = json!(shown);
            Ok(out)
        });
        b.op("docs.versions", |tx, i| {
            project(tx, &i, false)?;
            let d = find(tx, &i)?;
            let (mut out, mut from) = (vec![], Some(0));
            while let Some(n) = from {
                let page = tx.query(VERSIONS, &Query::new().eq("doc", d.id.as_str()).desc("version").limit(200).offset(n))?;
                out.extend(page.items.iter().map(|v| ["version", "title", "at", "by", "by_agent", "approved_by"].iter().map(|k| (k.to_string(), v.body[*k].clone())).collect::<serde_json::Map<_, _>>()));
                from = page.next;
            }
            Ok(json!({"versions": out}))
        });
        b.op("docs.approve", |tx, i| {
            let p = project(tx, &i, true)?;
            let mut d = find(tx, &i)?;
            if d.body["archived"] == true {
                return Err(refuse("docs.archived", "it is in the archive: bring it back first"));
            }
            may_approve(tx, &p, &d)?;
            if d.body["draft"] != true {
                return Err(refuse("docs.no_draft", "it has no draft"));
            }
            if i["rev"] != d.body["rev"] {
                return Err(stale());
            }
            let draft = present(tx, &d)?;
            if i["digest"] != body::digest(s(&d.body, "kind"), &draft).as_str() {
                return Err(stale());
            }
            if body::says_nothing(&draft["body"]) {
                return Err(refuse("docs.empty", "it says nothing yet"));
            }
            let (me, rev) = (tx.who().subject.clone(), d.body["rev"].as_i64().unwrap_or(0));
            count(tx, &mut d, &draft, rev, Some(&me))?;
            undraft(tx, &mut d)?;
            change(tx, &mut d)?;
            tell(tx, &p, &d, "docs.approved")?;
            Ok(row(&d))
        });
        b.op("docs.draft.drop", |tx, i| {
            let p = project(tx, &i, true)?;
            let mut d = find(tx, &i)?;
            if d.body["archived"] == true {
                return Err(refuse("docs.archived", "it is in the archive: bring it back first"));
            }
            let first = d.body["current"].is_null();
            if !first {
                person_only(tx, &p)?;
            }
            if d.body["draft"] != true {
                return Err(refuse("docs.no_draft", "it has no draft"));
            }
            if i["rev"] != d.body["rev"] {
                return Err(stale());
            }
            if first {
                clear(tx, POINTS, "doc", &d.id)?;
            } else {
                let was = present(tx, &d)?;
                kept::point(tx, &d, was, "dropped")?;
            }
            undraft(tx, &mut d)?;
            if first {
                tx.delete(ITEMS, &d.id)?;
                tell(tx, &p, &d, "docs.removed")?;
            } else {
                change(tx, &mut d)?;
            }
            Ok(json!({"gone": first}))
        });
        b.op("docs.search", |tx, i| {
            project(tx, &i, false)?;
            let words: Vec<String> = s(&i, "words").split_whitespace().map(|w| small(w).0).collect();
            if words.is_empty() {
                return Err(Error::invalid("words", "names nothing to look for"));
            }
            let mut found = vec![];
            for d in all(tx, s(&i, "project"))?.iter().filter(|d| d.body["archived"] != true) {
                let is_draft = d.body["draft"] == true;
                let written = if is_draft && i["drafts"] != true { None } else { tx.get(DRAFTS, &d.id)?.map(|r| r.body) };
                let counts = match d.body["current"].as_i64() {
                    Some(n) if is_draft || written.is_none() => Some(version(tx, d, n)?),
                    _ => None,
                };
                let hits = if is_draft { [counts.as_ref(), written.as_ref()] } else { [written.as_ref().or(counts.as_ref()), None] };
                if let Some((draft, title, (first, piece))) = hits.iter().enumerate().find_map(|(n, said)| said.and_then(|x| hit(x, &words).map(|h| (n == 1, x["title"].clone(), h)))) {
                    found.push((!first, json!({"id": d.id, "number": d.body["number"], "kind": d.body["kind"], "title": title, "draft": draft, "excerpt": piece})));
                }
            }
            found.sort_by_key(|(later, _)| *later);
            Ok(json!({"found": found.into_iter().take(i["limit"].as_u64().unwrap_or(20) as usize).map(|(_, x)| x).collect::<Vec<_>>()}))
        });
        b.op("docs.link", |tx, i| {
            project(tx, &i, true)?;
            let mut d = find(tx, &i)?;
            if d.body["archived"] == true {
                return Err(refuse("docs.archived", "it is in the archive: bring it back first"));
            }
            let named = |k: &str| i[k].as_array().cloned().unwrap_or_default();
            let (mut links, away) = (d.body["links"].as_array().cloned().unwrap_or_default(), named("remove"));
            links.retain(|l| !away.contains(l));
            for l in named("add") {
                if !links.contains(&l) {
                    links.push(l);
                }
            }
            if links.len() > MAX_LINKS {
                return Err(refuse("docs.many_links", "it has the most links allowed"));
            }
            d.body["links"] = json!(links);
            keep(tx, &mut d)?;
            Ok(row(&d))
        });
        b.op("docs.archive", |tx, i| shelve(tx, &i, true));
        b.op("docs.restore", |tx, i| shelve(tx, &i, false));
        b.op("docs.remove", |tx, i| {
            let p = project(tx, &i, true)?;
            let d = find(tx, &i)?;
            person_only(tx, &p)?;
            if i["rev"].as_i64().is_some_and(|r| d.body["rev"] != r) {
                return Err(refuse("docs.stale", "it was changed meanwhile"));
            }
            clear(tx, VERSIONS, "doc", &d.id)?;
            clear(tx, POINTS, "doc", &d.id)?;
            tx.delete(DRAFTS, &d.id)?;
            tx.delete(ITEMS, &d.id)?;
            tell(tx, &p, &d, "docs.removed")?;
            Ok(json!({"removed": true}))
        });
        b.op("docs.project_gone", |tx, i| {
            let id = s(&i, "project");
            match project_any(tx, id, false) {
                Ok(_) => return Err(refuse("docs.project_exists", "that project is still there")),
                Err(e) if e.category != Category::NotFound => return Err(e),
                _ => {}
            }
            // to somebody else a project one keeps for oneself looks gone too: its documents are not theirs to clear away
            let of = tx.get(COUNTERS, id)?.map(|d| d.body["audience"].clone()).unwrap_or_default();
            if of["type"] == "subject" && of["subject"] != json!(tx.who().subject) {
                return Ok(json!({"removed": 0, "versions": 0}));
            }
            let versions = clear(tx, VERSIONS, "project", id)?;
            clear(tx, DRAFTS, "project", id)?;
            clear(tx, POINTS, "project", id)?;
            let removed = clear(tx, ITEMS, "project", id)?;
            if tx.get(COUNTERS, id)?.is_some() {
                tx.delete(COUNTERS, id)?;
            }
            Ok(json!({"removed": removed, "versions": versions}))
        });
        b.op("docs.export", |tx, i| {
            project_any(tx, s(&i, "project"), false)?;
            let mut page = tx.query(ITEMS, &Query::new().eq("project", s(&i, "project")).gt("number", i["after"].as_i64().unwrap_or(0)).asc("number").limit(21))?.items;
            let more = page.len() > 20;
            page.truncate(20);
            let mut docs = vec![];
            for d in &page {
                let mut out = row(d);
                let written = tx.get(DRAFTS, &d.id)?.map(|r| r.body);
                out["draft"] = match written.as_ref().filter(|_| d.body["draft"] == true) {
                    Some(r) => ["title", "text", "why", "body", "by", "by_agent", "at"].iter().map(|k| (k.to_string(), r[*k].clone())).collect::<serde_json::Map<_, _>>().into(),
                    None => Value::Null,
                };
                let (mut versions, mut from) = (vec![], Some(0));
                while let Some(n) = from {
                    let page = tx.query(VERSIONS, &Query::new().eq("doc", d.id.as_str()).asc("version").limit(100).offset(n))?;
                    versions.extend(page.items.into_iter().map(|v| v.body));
                    from = page.next;
                }
                // what a document that does not bind says now goes along as the version it will be
                if let Some(now) = written.filter(|_| d.body["draft"] != true) {
                    if kept::newer(tx, d, &now)? {
                        let n = d.body["current"].as_i64().unwrap_or(0) + 1;
                        versions.push(as_version(d, &now, n, d.body["rev"].as_i64().unwrap_or(0), None, now["at"].clone()));
                        out["current"] = json!(n);
                    }
                }
                versions.iter_mut().filter_map(Value::as_object_mut).for_each(|o| o.retain(|k, _| k != "project" && k != "doc"));
                out["versions"] = json!(versions);
                docs.push(out);
            }
            Ok(json!({"next": page.last().filter(|_| more).map(|d| d.body["number"].clone()), "docs": docs}))
        });
        // Who may see a document is whoever may read its project; who may change that one may do everything with it.
        b.provide("access.item", |tx, i| {
            let items = i["items"].as_array().cloned().unwrap_or_default();
            if items.iter().any(|x| x["type"] != DOC) {
                return Ok(Value::Null);
            }
            if i["who"].as_str().is_some_and(|w| w != tx.who().subject) {
                return Err(Error::reason(Category::Denied, "docs.only_own", "a project answers only for the person who asks"));
            }
            let mut said = vec![];
            for x in &items {
                let Some(d) = tx.get(ITEMS, s(x, "id"))? else {
                    said.push(Value::Null);
                    continue;
                };
                let id = s(&d.body, "project");
                let refused = |e: &Error| matches!(e.category, Category::NotFound | Category::Denied);
                let p = match project_any(tx, id, false) {
                    Err(e) if refused(&e) => {
                        said.push(Value::Null);
                        continue;
                    }
                    p => p?,
                };
                let can = match project_any(tx, id, true) {
                    Err(e) if refused(&e) => json!(["see"]),
                    p => p.map(|_| json!(["see", "change", "manage"]))?,
                };
                let mut may = json!({"can": can});
                if p["type"].is_string() {
                    may["in"] = json!({"type": p["type"], "id": id});
                }
                said.push(may);
            }
            Ok(json!({"items": said}))
        });
    }
}
