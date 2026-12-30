// SPDX-License-Identifier: Apache-2.0
//! `docs`: the documents of a project. A document has a kind, drafts and versions. A kind that binds (a decision, say) counts only when a
//! draft was approved, and the approval is for exactly the draft that was shown; any other kind counts as soon as it is written.
//!
//! Which projects there are, who may see them, which kinds of document they have and whether they have documents at all is the product's to
//! say, at the point `docs.project`. This plugin keeps the texts and knows nothing of what they are about.
use nuah_kernel::*;
use serde_json::{json, Value};

const ITEMS: &str = "docs.items";
const VERSIONS: &str = "docs.versions";
const COUNTERS: &str = "docs.counters";
const POINT: &str = "docs.project";
const MAX_TEXT: usize = 100_000;
const MAX_DOCS: i64 = 2000;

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

fn binds(p: &Value, kind: &str) -> Option<bool> {
    p["kinds"].as_array()?.iter().find(|k| k["id"] == kind).map(|k| k["binding"] == true)
}

fn row(d: &Doc) -> Value {
    let b = &d.body;
    let mut out = json!({"id": d.id, "draft": b["draft"].is_object(), "draft_by_agent": b["draft"]["by_agent"] == true});
    for k in ["number", "kind", "title", "rev", "current", "archived", "replaced_by", "links", "created", "updated"] {
        out[k] = b[k].clone();
    }
    out
}

fn version(tx: &Tx, d: &Doc, n: i64) -> Result<Value> {
    let v = tx.get(VERSIONS, &format!("{}.{n}", d.id))?.map(|v| v.body);
    v.ok_or_else(|| Error::reason(Category::NotFound, "docs.no_version", "there is no such version"))
}

/// Makes `said` the version that counts.
fn count(tx: &mut Tx, d: &mut Doc, said: &Value, approved_by: Value) -> Result<()> {
    let n = d.body["current"].as_i64().unwrap_or(0) + 1;
    let mut v = said.clone();
    for (k, x) in [("project", d.body["project"].clone()), ("doc", json!(d.id)), ("version", json!(n)), ("approved_by", approved_by), ("at", json!(tx.now()))] {
        v[k] = x;
    }
    tx.put(VERSIONS, &format!("{}.{n}", d.id), v, Expect::Absent)?;
    d.body["current"] = json!(n);
    d.body["title"] = said["title"].clone();
    d.body["draft"] = Value::Null;
    Ok(())
}

/// Keeps a changed document, when nobody else changed it meanwhile.
fn keep(tx: &mut Tx, d: &mut Doc) -> Result<()> {
    d.body["updated"] = json!(tx.now());
    let done = tx.put(ITEMS, &d.id, d.body.clone(), Expect::Rev(d.rev)).map_err(|e| if e.reason.as_deref() == Some("kernel.stale_revision") { stale() } else { e })?;
    d.rev = done.rev;
    Ok(())
}

/// The same with the count that approvals and later writers name.
fn change(tx: &mut Tx, d: &mut Doc) -> Result<()> {
    d.body["rev"] = json!(d.body["rev"].as_i64().unwrap_or(0) + 1);
    keep(tx, d)
}

fn next_number(tx: &mut Tx, project: &str) -> Result<i64> {
    let cur = tx.get(COUNTERS, project)?;
    let n = cur.as_ref().and_then(|d| d.body["next"].as_i64()).unwrap_or(1);
    tx.put(COUNTERS, project, json!({"next": n + 1}), cur.map_or(Expect::Absent, |d| Expect::Rev(d.rev)))?;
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
    let mut said = match &old {
        Some(d) if d.body["archived"] == true => return Err(refuse("docs.archived", "it is in the archive: bring it back first")),
        Some(d) if i["base"] != d.body["rev"] => return Err(stale()),
        Some(d) if d.body["draft"].is_object() => d.body["draft"].clone(),
        Some(d) => {
            let v = version(tx, d, d.body["current"].as_i64().unwrap_or(0))?;
            json!({"title": v["title"], "text": v["text"], "why": v["why"]})
        }
        None => json!({"why": ""}),
    };
    for k in ["title", "text", "why"] {
        if let Some(x) = i[k].as_str() {
            said[k] = json!(if k == "title" { x.trim() } else { x });
        }
        if k != "why" && s(&said, k).trim().is_empty() {
            return Err(Error::invalid(k, "is missing"));
        }
    }
    let hand = by_hand(tx);
    said["by"] = json!(tx.who().subject);
    said["by_agent"] = json!(!hand);
    said["at"] = json!(tx.now());
    let mut d = match old {
        Some(d) => d,
        None => {
            if tx.query(ITEMS, &Query::new().eq("project", s(i, "project")).limit(1).offset(MAX_DOCS as usize - 1))?.items.len() == 1 {
                return Err(refuse("docs.too_many", "this project has the most documents allowed"));
            }
            let number = next_number(tx, s(i, "project"))?;
            tx.create(ITEMS, json!({"project": i["project"], "number": number, "kind": kind, "title": said["title"], "rev": 0, "current": null, "draft": null, "archived": false, "replaced_by": null, "links": [], "created": tx.now(), "updated": tx.now()}))?
        }
    };
    if binding {
        if d.body["current"].is_null() {
            d.body["title"] = said["title"].clone();
        }
        d.body["draft"] = said;
    } else {
        count(tx, &mut d, &said, Value::Null)?;
    }
    change(tx, &mut d)?;
    Ok(row(&d))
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
            "docs.no_version": "There is no such version", "docs.only_person": "Only the person can do this, signed in themselves", "docs.bad_kind": "This project has no such kind of document", "docs.kind_fixed": "The kind of a document does not change",
            "docs.too_many": "This project has the most documents allowed", "docs.archived": "It is in the archive"});
        let why = |names: &[&str]| -> Value { names.iter().map(|n| (format!("docs.{n}"), known[format!("docs.{n}")].clone())).collect::<serde_json::Map<_, _>>().into() };
        serde_json::from_value(json!({
            "id": "@nuah/docs", "version": "0.1.0", "name": "Documents", "namespaces": ["docs"],
            "description": "Documents of a project, with drafts and versions. What binds counts only once a person approved exactly that draft",
            "requires": {"extension_points": ["docs.project@^1"], "capabilities": ["emit"]},
            "defines": {"extension_points": {POINT: {"version": "1.0.0", "policy": "single",
                "description": "The project documents belong to. Answers {id, name, audience, kinds [{id, title, binding}]} or refuses one the caller may not read (or change, for write). `off`: it has no documents for now. `approval`: `person` (as when left out) or `anyone`. `type`: what kind of item the project is",
                "input": {"type": "object", "required": ["project"], "properties": {"project": {"type": "string"}, "write": {"type": "boolean"}}}}}},
            "permissions": {"docs.read": {"description": "Read the documents of projects you can see", "default": ["admin", "member"]},
                "docs.write": {"description": "Write the documents of projects you can change", "default": ["admin", "member"]}},
            "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/docs.json")).expect("the docs schema")},
            "operations": {
                "docs.list": {"kind": "query", "permission": "docs.read", "description": "The documents of a project without their texts, the newest change first",
                    "input": of(json!({"kind": {"type": "string", "maxLength": 40}, "state": {"enum": ["draft", "approved"]}, "archived": {"type": "boolean"}}), &[]), "reasons": why(&["off"])},
                "docs.get": {"kind": "query", "permission": "docs.read", "description": "One document whole: what counts now (its draft when nothing does yet), a version, or its draft",
                    "input": one(json!({"version": {"type": "integer", "minimum": 1}, "draft": {"type": "boolean"}}), &[]), "reasons": why(&["off", "none", "no_version", "no_draft"])},
                "docs.versions": {"kind": "query", "permission": "docs.read", "description": "The versions of a document, newest first", "input": one(json!({}), &[]), "reasons": why(&["off", "none"])},
                "docs.write": {"kind": "command", "permission": "docs.write", "description": "Write a new document, or change one read at `base`. What binds is kept as a draft; anything else counts at once",
                    "input": one(json!({"kind": {"type": "string", "maxLength": 40}, "title": {"type": "string", "minLength": 1, "maxLength": 200}, "text": {"type": "string", "minLength": 1, "maxLength": MAX_TEXT}, "why": {"type": "string", "maxLength": 2000}, "base": rev}), &[]),
                    "reasons": why(&["off", "none", "stale", "bad_kind", "kind_fixed", "too_many", "archived"])},
                "docs.approve": {"kind": "command", "permission": "docs.write", "description": "Make the draft that was read at `rev` what counts", "input": one(json!({"rev": rev}), &["rev"]), "reasons": why(&["off", "none", "stale", "no_draft", "only_person", "archived"])},
                "docs.draft.drop": {"kind": "command", "permission": "docs.write", "description": "Throw a draft away; a document that never counted goes with it", "input": one(json!({"rev": rev}), &["rev"]), "reasons": why(&["off", "none", "stale", "no_draft", "only_person", "archived"])}
            }
        }))
        .expect("the docs manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("docs.write", |tx, i| write(tx, &i));
        b.op("docs.list", |tx, i| {
            let p = project(tx, &i, false)?;
            let wanted = |d: &Doc| (d.body["archived"] == true) == (i["archived"] == true) && (i["kind"].is_null() || i["kind"] == d.body["kind"])
                && match i["state"].as_str() { Some("draft") => d.body["draft"].is_object(), Some(_) => !d.body["current"].is_null(), None => true };
            Ok(json!({"docs": all(tx, s(&i, "project"))?.iter().filter(|d| wanted(d)).map(row).collect::<Vec<_>>(), "kinds": p["kinds"]}))
        });
        b.op("docs.get", |tx, i| {
            project(tx, &i, false)?;
            let d = find(tx, &i)?;
            let (said, shown) = match (i["version"].as_i64(), i["draft"] == true, d.body["current"].as_i64()) {
                (Some(n), ..) => (version(tx, &d, n)?, "version"),
                (None, false, Some(n)) => (version(tx, &d, n)?, "current"),
                _ if d.body["draft"].is_object() => (d.body["draft"].clone(), "draft"),
                _ => return Err(refuse("docs.no_draft", "it has no draft")),
            };
            let mut out = row(&d);
            for k in ["title", "text", "why", "by", "by_agent", "approved_by", "at", "version"] {
                out[k] = said[k].clone();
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
            person_only(tx, &p)?;
            let draft = d.body["draft"].clone();
            if !draft.is_object() {
                return Err(refuse("docs.no_draft", "it has no draft"));
            }
            if i["rev"] != d.body["rev"] {
                return Err(stale());
            }
            let me = json!(tx.who().subject);
            count(tx, &mut d, &draft, me)?;
            change(tx, &mut d)?;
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
            if !d.body["draft"].is_object() {
                return Err(refuse("docs.no_draft", "it has no draft"));
            }
            if i["rev"] != d.body["rev"] {
                return Err(stale());
            }
            if first {
                tx.delete(ITEMS, &d.id)?;
            } else {
                d.body["draft"] = Value::Null;
                change(tx, &mut d)?;
            }
            Ok(json!({"gone": first}))
        });
    }
}
