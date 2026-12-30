// SPDX-License-Identifier: Apache-2.0
//! `proposals`: ideas of a project that somebody decides about. One is written as a draft and asks for nothing until it is handed in.
//! Handing in makes a version that never changes, and the answer is for exactly that version. A yes says "go on with this": what follows
//! from it is not known here.
//!
//! Which projects there are, who may see them and who answers is the product's to say, at the point `proposals.project`.
use nuah_kernel::*;
use serde_json::{json, Value};

const ITEMS: &str = "proposals.items";
const VERSIONS: &str = "proposals.versions";
const ANSWERS: &str = "proposals.answers";
const COUNTERS: &str = "proposals.counters";
const POINT: &str = "proposals.project";
const MAX_TEXT: usize = 50_000;
const MAX_PROPOSALS: usize = 1000;
const MAX_VERSIONS: usize = 50;
const MAX_LINKS: usize = 20;
/// How much of a proposal a search shows, in characters.
const EXCERPT: usize = 200;
/// The kind of item a proposal is, for who may see it and what happened to it.
const PROPOSAL: &str = "proposals.proposal";
/// What a proposal says; the rest of a draft or a version is who wrote it and when.
const SAYS: [&str; 4] = ["title", "text", "choices", "recommends"];

pub struct Proposals;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn refuse(reason: &str, why: &str) -> Error {
    Error::reason(Category::Conflict, reason, why)
}

fn none() -> Error {
    Error::reason(Category::NotFound, "proposals.none", "there is no such proposal")
}

fn stale() -> Error {
    refuse("proposals.stale", "the proposal was changed since it was read")
}

fn not_waiting() -> Error {
    refuse("proposals.not_waiting", "it does not wait for an answer")
}

/// The project as its product sees it, also while its proposals are off; refused when the caller may not read it (or change it, for `write`).
fn project_any(tx: &mut Tx, id: &str, write: bool) -> Result<Value> {
    let p = tx.extension_call(POINT, json!({"project": id, "write": write}))?;
    if p.is_null() { Err(Error::not_found("project")) } else { Ok(p) }
}

fn project(tx: &mut Tx, i: &Value, write: bool) -> Result<Value> {
    let p = project_any(tx, s(i, "project"), write)?;
    if p["off"] == true { Err(refuse("proposals.off", "proposals are switched off in this project")) } else { Ok(p) }
}

/// A proposal by its id, or by its number in the project.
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

/// Who answers: the one place that decides it. Only the person, unless the product lets anybody.
fn may_answer(tx: &Tx, p: &Value, _d: &Doc) -> Result<()> {
    if p["answers"] == "anyone" || by_hand(tx) {
        return Ok(());
    }
    Err(Error::reason(Category::Denied, "proposals.only_person", "only the person can do this, signed in themselves"))
}

fn version(tx: &Tx, d: &Doc, n: &Value) -> Result<Value> {
    let v = tx.get(VERSIONS, &format!("{}.{n}", d.id))?.map(|v| v.body);
    v.ok_or_else(|| Error::reason(Category::NotFound, "proposals.no_version", "there is no such version"))
}

fn same(a: &Value, b: &Value) -> bool {
    SAYS.iter().all(|k| a[k] == b[k])
}

/// What is read of a proposal without asking for a version: what waits, else what was answered, else the draft.
fn standing(tx: &Tx, d: &Doc) -> Result<(&'static str, Value)> {
    let b = &d.body;
    Ok(if !b["waiting"].is_null() {
        ("waiting", version(tx, d, &b["waiting"])?)
    } else if b["answered"].is_object() {
        ("answered", version(tx, d, &b["answered"]["version"])?)
    } else {
        ("draft", b["draft"].clone())
    })
}

fn row(d: &Doc) -> Value {
    let mut out = json!({"id": d.id});
    for k in ["number", "state", "rev", "waiting", "answered", "asked", "changed", "links", "created", "updated"] {
        out[k] = d.body[k].clone();
    }
    for k in ["title", "choices", "recommends", "by_agent", "author"] {
        out[k] = d.body["shown"][k].clone();
    }
    out
}

/// Keeps a changed proposal, when nobody else changed it meanwhile.
fn keep(tx: &mut Tx, d: &mut Doc) -> Result<()> {
    let done = tx.put(ITEMS, &d.id, d.body.clone(), Expect::Rev(d.rev)).map_err(|e| if e.reason.as_deref() == Some("kernel.stale_revision") { stale() } else { e })?;
    d.rev = done.rev;
    Ok(())
}

/// The same after what it says or how it stands changed.
fn change(tx: &mut Tx, d: &mut Doc) -> Result<()> {
    let (_, now) = standing(tx, d)?;
    d.body["shown"] = json!({"title": now["title"], "choices": now["choices"].as_array().map_or(0, Vec::len), "recommends": now["recommends"], "by_agent": now["by_agent"], "author": now["author"]});
    d.body["changed"] = json!(!same(&d.body["draft"], &now));
    d.body["rev"] = json!(d.body["rev"].as_i64().unwrap_or(0) + 1);
    d.body["updated"] = json!(tx.now());
    keep(tx, d)
}

/// Says that something happened to a proposal: which one, never what is in it.
fn tell(tx: &mut Tx, p: &Value, d: &Doc, what: &str, more: Value) -> Result<()> {
    let to = serde_json::from_value(p["audience"].clone()).unwrap_or_else(|_| Audience::subject(&tx.who().subject));
    let mut said = json!({"project": d.body["project"], "proposal": d.id});
    said.as_object_mut().into_iter().for_each(|o| o.extend(more.as_object().cloned().unwrap_or_default()));
    tx.emit(what, to, said)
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

/// The next number of a proposal in a project, never used again. The audience is kept beside it: once the project is gone, it says whose it was.
fn next_number(tx: &mut Tx, project: &str, p: &Value) -> Result<i64> {
    let cur = tx.get(COUNTERS, project)?;
    let n = cur.as_ref().and_then(|d| d.body["next"].as_i64()).unwrap_or(1);
    tx.put(COUNTERS, project, json!({"next": n + 1, "audience": p["audience"]}), cur.map_or(Expect::Absent, |d| Expect::Rev(d.rev)))?;
    Ok(n)
}

/// All proposals of a project, the newest change first.
fn all(tx: &Tx, project: &str) -> Result<Vec<Doc>> {
    let (mut out, mut from) = (vec![], Some(0));
    while let Some(n) = from {
        let page = tx.query(ITEMS, &Query::new().eq("project", project).desc("updated").limit(200).offset(n))?;
        out.extend(page.items);
        from = page.next;
    }
    Ok(out)
}

/// The answers of a proposal, the newest first.
fn answers(tx: &Tx, d: &Doc) -> Result<Vec<Value>> {
    let (mut out, mut from) = (vec![], Some(0));
    while let Some(n) = from {
        let page = tx.query(ANSWERS, &Query::new().eq("proposal", d.id.as_str()).desc("n").limit(200).offset(n))?;
        out.extend(page.items.into_iter().map(|a| {
            let mut a = a.body;
            a.as_object_mut().into_iter().for_each(|o| o.retain(|k, _| !["project", "proposal", "n"].contains(&k.as_str())));
            a
        }));
        from = page.next;
    }
    Ok(out)
}

fn bad_choices(why: &str) -> Error {
    Error::reason(Category::Invalid, "proposals.bad_choices", why)
}

/// None, or two to six that can be told apart; a recommended one is among them.
fn check_choices(said: &mut Value, named: bool) -> Result<()> {
    let ids: Vec<&str> = said["choices"].as_array().into_iter().flatten().map(|c| s(c, "id")).collect();
    if ids.len() == 1 {
        return Err(bad_choices("one choice is no choice: name two to six, or none"));
    }
    if ids.iter().enumerate().any(|(n, c)| ids[..n].contains(c)) {
        return Err(bad_choices("two choices have the same id"));
    }
    if said["choices"].as_array().into_iter().flatten().any(|c| s(c, "name").trim().is_empty() || s(c, "id").trim().is_empty()) {
        return Err(bad_choices("a choice has no name"));
    }
    if said["recommends"].as_str().is_some_and(|r| !ids.contains(&r)) {
        if named {
            return Err(bad_choices("the recommended choice is not among them"));
        }
        said["recommends"] = Value::Null;
    }
    Ok(())
}

fn write(tx: &mut Tx, i: &Value) -> Result<Value> {
    let p = project(tx, i, true)?;
    let old = if i["number"].is_null() && i["id"].is_null() { None } else { Some(find(tx, i)?) };
    if old.as_ref().is_some_and(|d| i["base"] != d.body["rev"]) {
        return Err(stale());
    }
    let mut said = old.as_ref().map_or_else(|| json!({"choices": [], "recommends": null}), |d| d.body["draft"].clone());
    for k in ["title", "text"] {
        if let Some(x) = i[k].as_str() {
            said[k] = json!(if k == "title" { x.trim() } else { x });
        }
        if s(&said, k).trim().is_empty() {
            return Err(Error::invalid(k, "is missing"));
        }
    }
    for k in ["choices", "recommends"] {
        if let Some(x) = i.get(k) {
            said[k] = x.clone();
        }
    }
    check_choices(&mut said, i["recommends"].is_string())?;
    let hand = by_hand(tx);
    said["by"] = json!(tx.who().subject);
    said["by_agent"] = json!(!hand);
    // a name beside the person's own is only for what they did not write themselves
    said["author"] = if hand { Value::Null } else { i["author"].clone() };
    said["at"] = json!(tx.now());
    let mut d = match old {
        Some(d) => d,
        None => {
            if tx.query(ITEMS, &Query::new().eq("project", s(i, "project")).limit(1).offset(MAX_PROPOSALS - 1))?.items.len() == 1 {
                return Err(refuse("proposals.too_many", "this project has the most proposals allowed"));
            }
            let number = next_number(tx, s(i, "project"), &p)?;
            tx.create(ITEMS, json!({"project": i["project"], "number": number, "state": "draft", "rev": 0, "draft": said, "made": 0, "waiting": null, "waits_by_agent": false, "answered": null, "last": null, "asked": null, "answers": 0, "links": [], "created": tx.now(), "updated": tx.now()}))?
        }
    };
    d.body["draft"] = said;
    change(tx, &mut d)?;
    Ok(row(&d))
}

fn hand_in(tx: &mut Tx, i: &Value) -> Result<Value> {
    let p = project(tx, i, true)?;
    let mut d = find(tx, i)?;
    if i["rev"] != d.body["rev"] {
        return Err(stale());
    }
    let draft = d.body["draft"].clone();
    // what waits already is not handed in a second time
    if !d.body["waiting"].is_null() && d.body["changed"] == false {
        return Ok(row(&d));
    }
    if !d.body["last"].is_null() && same(&draft, &version(tx, &d, &d.body["last"])?) {
        return Err(refuse("proposals.same", "exactly this was answered already"));
    }
    let hand = by_hand(tx);
    if let (false, false, Some(most)) = (hand, d.body["waits_by_agent"] == true, p["waiting_max"].as_u64()) {
        let waits = tx.query(ITEMS, &Query::new().eq("project", s(i, "project")).eq("waits_by_agent", true).limit(1).offset((most as usize).saturating_sub(1)))?;
        if most == 0 || !waits.items.is_empty() {
            return Err(refuse("proposals.waiting_full", "as many wait for an answer as may").with_params(json!({"most": most})));
        }
    }
    if tx.query(VERSIONS, &Query::new().eq("proposal", d.id.as_str()).limit(1).offset(MAX_VERSIONS - 1))?.items.len() == 1 {
        let old = tx.query(VERSIONS, &Query::new().eq("proposal", d.id.as_str()).eq("answered", false).asc("version").limit(1))?.items.into_iter().next();
        let Some(old) = old else { return Err(refuse("proposals.many_versions", "it has the most versions allowed")) };
        tx.delete(VERSIONS, &old.id)?;
    }
    let n = d.body["made"].as_i64().unwrap_or(0) + 1;
    let mut v = draft;
    for (k, x) in [("project", d.body["project"].clone()), ("proposal", json!(d.id)), ("version", json!(n)), ("answered", json!(false)), ("at", json!(tx.now()))] {
        v[k] = x;
    }
    tx.put(VERSIONS, &format!("{}.{n}", d.id), v, Expect::Absent)?;
    for (k, x) in [("made", json!(n)), ("waiting", json!(n)), ("waits_by_agent", json!(!hand)), ("state", json!("waiting")), ("asked", Value::Null)] {
        d.body[k] = x;
    }
    change(tx, &mut d)?;
    tell(tx, &p, &d, "proposals.handed_in", json!({"version": n}))?;
    Ok(row(&d))
}

fn answer(tx: &mut Tx, i: &Value) -> Result<Value> {
    let p = project(tx, i, true)?;
    let mut d = find(tx, i)?;
    may_answer(tx, &p, &d)?;
    if d.body["waiting"].is_null() {
        return Err(not_waiting());
    }
    if i["version"] != d.body["waiting"] {
        return Err(stale());
    }
    let (kind, said, n) = (s(i, "answer"), s(i, "said").trim(), d.body["waiting"].clone());
    let v = version(tx, &d, &n)?;
    let choices = v["choices"].as_array().cloned().unwrap_or_default();
    let picked = choices.iter().find(|c| c["id"] == i["choice"]);
    if !i["choice"].is_null() && (picked.is_none() || kind != "accept") {
        return Err(Error::reason(Category::Invalid, "proposals.no_choice", "there is no such choice to accept"));
    }
    if kind == "accept" && picked.is_none() && !choices.is_empty() {
        return Err(Error::reason(Category::Invalid, "proposals.needs_choice", "it has choices: accepting names one"));
    }
    if kind == "changes" && said.is_empty() {
        return Err(Error::reason(Category::Invalid, "proposals.needs_words", "say what should change"));
    }
    let (k, at) = (d.body["answers"].as_i64().unwrap_or(0) + 1, tx.now());
    tx.put(ANSWERS, &format!("{}.{k}", d.id), json!({"project": d.body["project"], "proposal": d.id, "n": k, "version": n, "answer": kind, "choice": i["choice"], "choice_name": picked.map(|c| c["name"].clone()), "said": said, "by": tx.who().subject, "at": at}), Expect::Absent)?;
    let mut done = v;
    done["answered"] = json!(true);
    tx.put(VERSIONS, &format!("{}.{n}", d.id), done, Expect::Any)?;
    let back = kind == "changes";
    for (k, x) in [("answers", json!(k)), ("last", n.clone()), ("waiting", Value::Null), ("waits_by_agent", json!(false)), ("asked", if back { json!(said) } else { Value::Null }),
        ("state", json!(match kind { "changes" => "draft", "accept" => "accepted", other => other })),
        ("answered", if back { Value::Null } else { json!({"version": n, "answer": kind, "choice": i["choice"], "said": said, "at": at}) })] {
        d.body[k] = x;
    }
    change(tx, &mut d)?;
    tell(tx, &p, &d, "proposals.answered", json!({"version": n, "answer": kind}))?;
    Ok(row(&d))
}

impl Plugin for Proposals {
    fn manifest(&self) -> Manifest {
        let of = |more: Value, required: &[&str]| {
            let mut p = json!({"project": {"type": "string", "maxLength": 200}});
            p.as_object_mut().into_iter().for_each(|o| o.extend(more.as_object().cloned().unwrap_or_default()));
            let need: Vec<&str> = ["project"].iter().chain(required).copied().collect();
            json!({"type": "object", "required": need, "properties": p, "additionalProperties": false})
        };
        let one = |more: Value, required: &[&str]| {
            let mut v = of(more, required);
            v["properties"]["id"] = json!({"type": "string", "maxLength": 200});
            v["properties"]["number"] = json!({"type": "integer", "minimum": 1});
            v
        };
        let rev = json!({"type": "integer", "minimum": 0, "description": "`rev` of the proposal as it was read"});
        let ver = json!({"type": "integer", "minimum": 1});
        let link = json!({"type": "array", "maxItems": MAX_LINKS, "items": {"type": "object", "required": ["type", "id"], "additionalProperties": false, "properties": {"type": {"type": "string", "minLength": 3, "maxLength": 80}, "id": {"type": "string", "minLength": 1, "maxLength": 200}}}});
        let choices = json!({"type": "array", "maxItems": 6, "description": "None, or two to six ways to choose between", "items": {"type": "object", "required": ["id", "name"], "additionalProperties": false,
            "properties": {"id": {"type": "string", "minLength": 1, "maxLength": 20}, "name": {"type": "string", "minLength": 1, "maxLength": 100}, "text": {"type": "string", "maxLength": 2000}}}});
        let known = json!({"none": "There is no such proposal", "off": "Proposals are switched off in this project", "stale": "The proposal was changed since it was read", "too_many": "This project has the most proposals allowed",
            "bad_choices": "The choices do not fit together", "same": "Exactly this was answered already", "not_waiting": "It does not wait for an answer", "waiting_full": "As many wait for an answer as may",
            "many_versions": "It has the most versions allowed", "no_version": "There is no such version", "only_person": "Only the person can do this, signed in themselves", "needs_choice": "Accepting names one of its choices",
            "no_choice": "There is no such choice to accept", "needs_words": "Say what should change", "not_answered": "It has no answer to look at again", "many_links": "It has the most links allowed", "project_exists": "That project is still there"});
        let why = |names: &[&str]| -> Value { names.iter().map(|n| (format!("proposals.{n}"), known[n].clone())).collect::<serde_json::Map<_, _>>().into() };
        serde_json::from_value(json!({
            "id": "@nuah/proposals", "version": "0.1.0", "name": "Proposals", "namespaces": ["proposals"],
            "description": "Ideas of a project that a person decides about. An answer is for exactly the text that was handed in, and starts nothing by itself",
            "requires": {"extension_points": ["proposals.project@^1"], "capabilities": ["emit"]},
            "defines": {"extension_points": {POINT: {"version": "1.0.0", "policy": "single",
                "description": "The project proposals belong to. Answers {id, name, audience} or refuses one the caller may not read (or change, for write). `off`: it has no proposals for now. `answers`: `person` (as when left out) or `anyone`. `waiting_max`: how many handed in by others than the person may wait at once. `type`: what kind of item the project is",
                "input": {"type": "object", "required": ["project"], "properties": {"project": {"type": "string"}, "write": {"type": "boolean"}}}}}},
            "provides": [{"extension_point": "access.item", "optional": true, "data": {"types": [PROPOSAL]}}],
            "events": {"proposals.handed_in": {}, "proposals.taken_back": {}, "proposals.answered": {}, "proposals.reopened": {}, "proposals.removed": {}},
            "permissions": {"proposals.read": {"description": "Read the proposals of projects you can see", "default": ["admin", "member"]},
                "proposals.write": {"description": "Write and answer the proposals of projects you can change", "default": ["admin", "member"]}},
            "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/proposals.json")).expect("the proposals schema")},
            "operations": {
                "proposals.list": {"kind": "query", "permission": "proposals.read", "description": "The proposals of a project without their texts, the newest change first", "input": of(json!({"state": {"enum": ["draft", "waiting", "accepted", "later", "no"]}}), &[]), "reasons": why(&["off"])},
                "proposals.get": {"kind": "query", "permission": "proposals.read", "description": "One proposal whole: what waits, else what was answered, else its draft; or a version, or its draft", "input": one(json!({"version": ver, "draft": {"type": "boolean"}}), &[]), "reasons": why(&["off", "none", "no_version"])},
                "proposals.answers": {"kind": "query", "permission": "proposals.read", "description": "Every answer a proposal was given, newest first", "input": one(json!({}), &[]), "reasons": why(&["off", "none"])},
                "proposals.search": {"kind": "query", "permission": "proposals.read", "description": "The proposals of a project that hold every one of some words: a word in a title first. draft: the words stand only in a draft that changes it, which nobody answered", "input": of(json!({"words": {"type": "string", "minLength": 1, "maxLength": 200}, "limit": {"type": "integer", "minimum": 1, "maximum": 50}}), &["words"]), "reasons": why(&["off"])},
                "proposals.write": {"kind": "command", "permission": "proposals.write", "description": "Write a new proposal, or change one read at `base`. It is a draft and asks for nothing. `author` names who wrote it when that was not the person's own hand",
                    "input": one(json!({"title": {"type": "string", "minLength": 1, "maxLength": 200}, "text": {"type": "string", "minLength": 1, "maxLength": MAX_TEXT}, "choices": choices, "recommends": {"type": ["string", "null"], "maxLength": 20}, "author": {"type": "string", "maxLength": 100}, "base": rev}), &[]),
                    "reasons": why(&["off", "none", "stale", "too_many", "bad_choices"])},
                "proposals.hand_in": {"kind": "command", "permission": "proposals.write", "description": "Ask for an answer to the draft that was read at `rev`: it becomes a version that never changes", "input": one(json!({"rev": rev}), &["rev"]), "reasons": why(&["off", "none", "stale", "same", "waiting_full", "many_versions"])},
                "proposals.take_back": {"kind": "command", "permission": "proposals.write", "description": "Ask no more for an answer to a version: it is again what it was before", "input": one(json!({"version": ver}), &["version"]), "reasons": why(&["off", "none", "stale", "not_waiting"])},
                "proposals.answer": {"kind": "command", "permission": "proposals.write", "description": "Answer the version that waits: accept (with one of its choices), later, no, or changes (with words)",
                    "input": one(json!({"version": ver, "answer": {"enum": ["accept", "later", "no", "changes"]}, "choice": {"type": "string", "maxLength": 20}, "said": {"type": "string", "maxLength": 2000}}), &["version", "answer"]),
                    "reasons": why(&["off", "none", "stale", "not_waiting", "only_person", "needs_choice", "no_choice", "needs_words"])},
                "proposals.reopen": {"kind": "command", "permission": "proposals.write", "description": "Let what was answered wait once more, as it was handed in", "input": one(json!({}), &[]), "reasons": why(&["off", "none", "only_person", "not_answered"])},
                "proposals.link": {"kind": "command", "permission": "proposals.write", "description": "Connect a proposal with other items (`type` and `id`), or part them. It does not change what the proposal says", "input": one(json!({"add": link, "remove": link}), &[]), "reasons": why(&["off", "none", "many_links"])},
                "proposals.remove": {"kind": "command", "permission": "proposals.write", "description": "Delete a proposal with every version and answer", "input": one(json!({}), &[]), "reasons": why(&["off", "none", "only_person"])},
                "proposals.project_gone": {"kind": "command", "permission": "proposals.write", "description": "For a product that deleted a project: removes its proposals (refused while the project is still there)", "input": of(json!({}), &[]), "reasons": why(&["project_exists"])},
                "proposals.export": {"kind": "query", "permission": "proposals.read", "description": "The proposals of a project with what they say, which version that is and their answers, to be taken out of the product: also while they are switched off. Go on with `next` as `after`", "input": of(json!({"after": {"type": "integer", "minimum": 0}}), &[])}
            }
        }))
        .expect("the proposals manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("proposals.write", |tx, i| write(tx, &i));
        b.op("proposals.hand_in", |tx, i| hand_in(tx, &i));
        b.op("proposals.answer", |tx, i| answer(tx, &i));
        b.op("proposals.list", |tx, i| {
            project(tx, &i, false)?;
            let found = all(tx, s(&i, "project"))?;
            Ok(json!({"proposals": found.iter().filter(|d| i["state"].is_null() || d.body["state"] == i["state"]).map(row).collect::<Vec<_>>()}))
        });
        b.op("proposals.get", |tx, i| {
            project(tx, &i, false)?;
            let d = find(tx, &i)?;
            let (shown, said) = if !i["version"].is_null() {
                ("version", version(tx, &d, &i["version"])?)
            } else if i["draft"] == true {
                ("draft", d.body["draft"].clone())
            } else {
                standing(tx, &d)?
            };
            let mut out = row(&d);
            for k in SAYS.iter().chain(&["by", "by_agent", "author", "at", "version"]) {
                out[k] = said[k].clone();
            }
            out["shown"] = json!(shown);
            Ok(out)
        });
        b.op("proposals.answers", |tx, i| {
            project(tx, &i, false)?;
            let d = find(tx, &i)?;
            Ok(json!({"answers": answers(tx, &d)?}))
        });
        b.op("proposals.take_back", |tx, i| {
            let p = project(tx, &i, true)?;
            let mut d = find(tx, &i)?;
            if d.body["waiting"].is_null() {
                return Err(not_waiting());
            }
            if i["version"] != d.body["waiting"] {
                return Err(stale());
            }
            d.body["waiting"] = Value::Null;
            d.body["waits_by_agent"] = json!(false);
            d.body["state"] = json!(match s(&d.body["answered"], "answer") { "" => "draft", "accept" => "accepted", other => other });
            change(tx, &mut d)?;
            tell(tx, &p, &d, "proposals.taken_back", json!({"version": i["version"]}))?;
            Ok(row(&d))
        });
        b.op("proposals.reopen", |tx, i| {
            let p = project(tx, &i, true)?;
            let mut d = find(tx, &i)?;
            may_answer(tx, &p, &d)?;
            if !d.body["waiting"].is_null() || !d.body["answered"].is_object() {
                return Err(refuse("proposals.not_answered", "it has no answer to look at again"));
            }
            let n = d.body["answered"]["version"].clone();
            d.body["waiting"] = n.clone();
            d.body["state"] = json!("waiting");
            change(tx, &mut d)?;
            tell(tx, &p, &d, "proposals.reopened", json!({"version": n}))?;
            Ok(row(&d))
        });
        b.op("proposals.search", |tx, i| {
            project(tx, &i, false)?;
            let words: Vec<String> = s(&i, "words").split_whitespace().map(|w| small(w).0).collect();
            if words.is_empty() {
                return Err(Error::invalid("words", "names nothing to look for"));
            }
            let mut found = vec![];
            for d in all(tx, s(&i, "project"))? {
                let now = standing(tx, &d)?.1;
                // words that stand only in a draft were not answered, whatever the proposal's state says
                if let Some((draft, (first, piece))) = hit(&now, &words).map(|h| (false, h)).or_else(|| hit(&d.body["draft"], &words).map(|h| (true, h))) {
                    found.push((!first, json!({"id": d.id, "number": d.body["number"], "title": now["title"], "state": d.body["state"], "draft": draft, "excerpt": piece})));
                }
            }
            found.sort_by_key(|(later, _)| *later);
            Ok(json!({"found": found.into_iter().take(i["limit"].as_u64().unwrap_or(20) as usize).map(|(_, x)| x).collect::<Vec<_>>()}))
        });
        b.op("proposals.link", |tx, i| {
            project(tx, &i, true)?;
            let mut d = find(tx, &i)?;
            let named = |k: &str| i[k].as_array().cloned().unwrap_or_default();
            let (mut links, away) = (d.body["links"].as_array().cloned().unwrap_or_default(), named("remove"));
            links.retain(|l| !away.contains(l));
            for l in named("add") {
                if !links.contains(&l) {
                    links.push(l);
                }
            }
            if links.len() > MAX_LINKS {
                return Err(refuse("proposals.many_links", "it has the most links allowed"));
            }
            d.body["links"] = json!(links);
            keep(tx, &mut d)?;
            Ok(row(&d))
        });
        b.op("proposals.remove", |tx, i| {
            let p = project(tx, &i, true)?;
            let d = find(tx, &i)?;
            may_answer(tx, &p, &d)?;
            clear(tx, VERSIONS, "proposal", &d.id)?;
            clear(tx, ANSWERS, "proposal", &d.id)?;
            tx.delete(ITEMS, &d.id)?;
            tell(tx, &p, &d, "proposals.removed", json!({}))?;
            Ok(json!({"removed": true}))
        });
        b.op("proposals.project_gone", |tx, i| {
            let id = s(&i, "project");
            match project_any(tx, id, false) {
                Ok(_) => return Err(refuse("proposals.project_exists", "that project is still there")),
                Err(e) if e.category != Category::NotFound => return Err(e),
                _ => {}
            }
            // to somebody else a project one keeps for oneself looks gone too: its proposals are not theirs to clear away
            let of = tx.get(COUNTERS, id)?.map(|d| d.body["audience"].clone()).unwrap_or_default();
            if of["type"] == "subject" && of["subject"] != json!(tx.who().subject) {
                return Ok(json!({"removed": 0, "versions": 0, "answers": 0}));
            }
            let (versions, answers, removed) = (clear(tx, VERSIONS, "project", id)?, clear(tx, ANSWERS, "project", id)?, clear(tx, ITEMS, "project", id)?);
            if tx.get(COUNTERS, id)?.is_some() {
                tx.delete(COUNTERS, id)?;
            }
            Ok(json!({"removed": removed, "versions": versions, "answers": answers}))
        });
        b.op("proposals.export", |tx, i| {
            project_any(tx, s(&i, "project"), false)?;
            let mut page = tx.query(ITEMS, &Query::new().eq("project", s(&i, "project")).gt("number", i["after"].as_i64().unwrap_or(0)).asc("number").limit(21))?.items;
            let more = page.len() > 20;
            page.truncate(20);
            let mut said = vec![];
            for d in &page {
                let mut out = row(d);
                let (shown, now) = standing(tx, d)?;
                // the version these words are: an answer to another one was not given to them
                out["version"] = match shown {
                    "waiting" => d.body["waiting"].clone(),
                    "answered" => d.body["answered"]["version"].clone(),
                    _ if !d.body["last"].is_null() && same(&now, &version(tx, d, &d.body["last"])?) => d.body["last"].clone(),
                    _ => Value::Null,
                };
                for k in SAYS {
                    out[k] = now[k].clone();
                }
                if d.body["changed"] == true {
                    out["draft"] = d.body["draft"].clone();
                }
                out["answers"] = json!(answers(tx, d)?);
                said.push(out);
            }
            Ok(json!({"next": page.last().filter(|_| more).map(|d| d.body["number"].clone()), "proposals": said}))
        });
        // Who may see a proposal is whoever may read its project; who may change that one may do everything with it.
        b.provide("access.item", |tx, i| {
            let items = i["items"].as_array().cloned().unwrap_or_default();
            if items.iter().any(|x| x["type"] != PROPOSAL) {
                return Ok(Value::Null);
            }
            if i["who"].as_str().is_some_and(|w| w != tx.who().subject) {
                return Err(Error::reason(Category::Denied, "proposals.only_own", "a project answers only for the person who asks"));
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
