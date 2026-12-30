// SPDX-License-Identifier: Apache-2.0
//! `templates`: a person's templates. A template is made once, with a description that says when to use it, the inputs it takes, an example and
//! a body; whoever uses it gives only the inputs and gets the same look each time.
//!
//! This plugin keeps the list, the drafts, the versions and the lock, and checks what is given. What a body is and how it is filled in is the
//! business of a kind: a plugin on the point `templates.kind`. A product brings templates that are there from the start on `templates.starter`.
//! A change is a draft until it is approved; only an approved version is ever filled: the locked one, or the newest when none is locked.
use nuah_kernel::*;
use serde_json::{json, Value};

pub mod inputs;

const ITEMS: &str = "templates.items";
const VERSIONS: &str = "templates.versions";
/// What belongs to the content of a template: a draft and each version hold all of it.
const CONTENT: [&str; 6] = ["name", "description", "kind", "inputs", "example", "body"];
const MAX_BODY: usize = 1_000_000;
/// What a template can be given, its example too.
const MAX_DATA: usize = 500_000;
const MAX_TEMPLATES: usize = 500;
/// The id of a ready template starts with this.
const STARTER: &str = "starter-";

pub struct Templates;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn refuse(reason: &str, why: &str) -> Error {
    Error::reason(Category::Conflict, reason, why)
}

fn none() -> Error {
    Error::reason(Category::NotFound, "templates.none", "there is no such template")
}

fn told(reason: &str, what: &str, problems: &[String]) -> Error {
    Error::reason(Category::Invalid, reason, &format!("{what}: {}", problems.join("; "))).with_params(json!({"problems": problems}))
}

fn content_of(v: &Value) -> Value {
    CONTENT.iter().map(|k| (k.to_string(), v[*k].clone())).collect::<serde_json::Map<_, _>>().into()
}

/// What each kind that is on answered; one that has nothing to say, or failed, is left out.
fn kinds(tx: &mut Tx, input: Value) -> Result<Vec<Value>> {
    let all = tx.extension_call("templates.kind", input)?;
    Ok(all.as_array().into_iter().flatten().filter(|a| a["ok"] == true && !a["output"].is_null()).map(|a| a["output"].clone()).collect())
}

fn kinds_on(tx: &mut Tx) -> Result<Vec<Value>> {
    kinds(tx, json!({"action": "about"}))
}

/// Ask the kind of this content; `None` when no plugin that is on brings it.
fn kind(tx: &mut Tx, action: &str, c: &Value, more: Value) -> Result<Option<Value>> {
    let mut input = json!({"action": action, "kind": c["kind"], "body": c["body"]});
    for (k, v) in more.as_object().into_iter().flatten() {
        input[k] = v.clone();
    }
    Ok(kinds(tx, input)?.into_iter().next())
}

fn off(c: &Value) -> Error {
    refuse("templates.kind_off", &format!("the plugin for templates of the kind {} is not on", s(c, "kind"))).with_params(json!({"kind": c["kind"]}))
}

/// What a product brings, by id: the content with its version.
fn starters(tx: &mut Tx) -> Result<Vec<(String, Value)>> {
    let all = tx.extension_call("templates.starter", json!({}))?;
    Ok(all.as_array().into_iter().flatten().filter(|a| a["ok"] == true).flat_map(|a| a["output"]["templates"].as_array().cloned().unwrap_or_default()).map(|t| (format!("{STARTER}{}", s(&t, "key")), t)).collect())
}

/// A template as this person has it: their own record, or a ready one nobody touched.
struct Item {
    id: String,
    body: Value,
    /// The ready content, while the person has no record of it.
    ready: Option<Value>,
}

impl Item {
    fn untouched(id: String, t: Value) -> Item {
        Item { id, body: json!({"newest": t["version"], "locked": null, "draft": null, "created": 0, "updated": 0, "starter": true}), ready: Some(t) }
    }

    fn find(tx: &mut Tx, id: &str) -> Result<Item> {
        if let Some(d) = tx.get(ITEMS, id)?.filter(|d| !d.deleted) {
            return if d.body["removed"] == true { Err(none()) } else { Ok(Item { id: d.id, body: d.body, ready: None }) };
        }
        if !id.starts_with(STARTER) {
            return Err(none());
        }
        starters(tx)?.into_iter().find(|(k, _)| k == id).map(|(k, t)| Item::untouched(k, t)).ok_or_else(none)
    }

    /// The version that is used.
    fn used(&self) -> Option<i64> {
        self.body["locked"].as_i64().or_else(|| self.body["newest"].as_i64())
    }

    fn version(&self, tx: &mut Tx, n: i64) -> Result<Value> {
        if let Some(t) = self.ready.as_ref().filter(|t| t["version"] == n) {
            return Ok(content_of(t));
        }
        let d = tx.get(VERSIONS, &format!("{}.{n}", self.id))?.filter(|d| !d.deleted);
        d.map(|d| d.body).ok_or_else(|| Error::reason(Category::NotFound, "templates.no_version", "there is no such version"))
    }

    /// What it is called and says now: the version in use, else its draft.
    fn shown(&self, tx: &mut Tx) -> Result<Value> {
        match self.used() {
            Some(n) => self.version(tx, n),
            None => Ok(self.body["draft"].clone()),
        }
    }

    /// Keeps it. A ready one becomes the person's own: the version they had is kept beside their change, whatever the product brings later.
    fn keep(&mut self, tx: &mut Tx) -> Result<()> {
        if let Some(t) = self.ready.take() {
            let n = t["version"].as_i64().unwrap_or(1);
            keep_version(tx, &self.id, n, &content_of(&t))?;
            self.body["created"] = json!(tx.now());
        }
        self.body["updated"] = json!(tx.now());
        tx.put(ITEMS, &self.id, self.body.clone(), Expect::Any).map(|_| ())
    }
}

fn keep_version(tx: &mut Tx, id: &str, n: i64, content: &Value) -> Result<()> {
    let mut v = content_of(content);
    v["template"] = json!(id);
    v["version"] = json!(n);
    v["at"] = json!(tx.now());
    tx.put(VERSIONS, &format!("{id}.{n}"), v, Expect::Any).map(|_| ())
}

fn versions(tx: &mut Tx, id: &str) -> Result<Vec<Doc>> {
    Ok(tx.query(VERSIONS, &Query::new().eq("template", id).desc("version").limit(1000))?.items)
}

fn words(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|p| p.as_str()).map(String::from).collect()
}

fn too_big(data: &Value) -> bool {
    data.to_string().len() > MAX_DATA
}

/// Everything wrong with a content: its inputs, its example, and what its kind says of its body.
fn wrong(tx: &mut Tx, c: &Value) -> Result<Vec<String>> {
    let mut out = inputs::schema_problems(&c["inputs"]);
    if out.is_empty() {
        out.extend(inputs::problems(&c["inputs"], &c["example"]).into_iter().map(|p| format!("the example: {p}")));
    }
    for k in ["name", "description"] {
        if s(c, k).trim().is_empty() {
            out.push(format!("{k} is missing"));
        }
    }
    if too_big(&c["example"]) {
        out.push("the example is too long".into());
    }
    let said = kind(tx, "check", c, json!({}))?.ok_or_else(|| off(c))?;
    out.extend(words(&said["problems"]));
    if out.is_empty() {
        // what it makes of its own example has to be good too
        let made = kind(tx, "fill", c, json!({"data": c["example"], "template": null}))?.ok_or_else(|| off(c))?;
        out.extend(words(&made["problems"]).into_iter().map(|p| format!("filled with the example: {p}")));
    }
    Ok(out)
}

fn fill(tx: &mut Tx, c: &Value, data: &Value, template: Value) -> Result<Value> {
    if too_big(data) {
        return Err(told("templates.inputs", "the inputs do not fit", &["they are too long".into()]));
    }
    let bad = inputs::problems(&c["inputs"], data);
    if !bad.is_empty() {
        return Err(told("templates.inputs", "the inputs do not fit", &bad));
    }
    let made = kind(tx, "fill", c, json!({"data": data, "template": template}))?.ok_or_else(|| off(c))?;
    let bad = words(&made["problems"]);
    if !bad.is_empty() {
        return Err(told("templates.inputs", "the inputs do not fit", &bad));
    }
    Ok(json!({"text": made["text"], "type": made["type"], "extension": made["extension"], "template": template}))
}

impl Plugin for Templates {
    fn manifest(&self) -> Manifest {
        let content = json!({
            "name": {"type": "string", "minLength": 1, "maxLength": 80}, "description": {"type": "string", "minLength": 1, "maxLength": 400, "description": "When to use it"},
            "kind": {"type": "string", "maxLength": 40}, "inputs": {"type": "object", "description": "A JSON Schema: object, array, string, number, integer, boolean, with title, description, required, enum, maxLength, maxItems"},
            "example": {"type": "object"}, "body": {"type": "string", "minLength": 1, "maxLength": MAX_BODY}});
        let object = |required: Value, properties: Value| json!({"type": "object", "required": required, "properties": properties, "additionalProperties": false});
        let id = json!({"type": "string", "maxLength": 200});
        let number = json!({"type": "integer", "minimum": 1});
        let mut saved = content.clone();
        saved["id"] = id.clone();
        let mut version = content.clone();
        version["template"] = json!({"type": "string", "index": true});
        version["version"] = json!({"type": "integer", "index": true});
        version["at"] = json!({"type": "integer"});
        let gone = json!({"templates.none": "There is no such template"});
        let off = "The plugin for this kind of template is not on";
        let problems = "The template has problems, listed in `problems`";
        let missing = "There is no such version";
        serde_json::from_value(json!({
            "id": "@nuah/templates", "version": "0.1.1", "name": "Templates", "namespaces": ["templates"],
            "description": "A person's templates: made once, filled in with words and numbers, with drafts, versions and a lock",
            "requires": {"extension_points": ["templates.kind@^1", "templates.starter@^1"]},
            "defines": {"extension_points": {
                "templates.kind": {"policy": "many", "version": "1.0.0", "on_failure": "report",
                    "description": "A kind of template. {action: \"about\"} answers {kind, title}. For {action: \"check\", kind, body}, {problems: [words]}. For {action: \"fill\", kind, body, data, template: {id, name, version} or null}, {text, type, extension}, and `problems` (words) when what was given makes nothing good. A plugin answers null for a kind that is not its own",
                    "input": object(json!(["action"]), json!({"action": {"type": "string", "enum": ["about", "check", "fill"]}, "kind": {"type": "string"}, "body": {"type": "string"}, "data": {"type": "object"}, "template": {"type": ["object", "null"]}}))},
                "templates.starter": {"policy": "many", "version": "1.0.0", "on_failure": "report",
                    "description": "Templates that are there from the start: {templates: [{key, version, name, description, kind, inputs, example, body}]}. `version` rises when the content changes; a person who changed theirs keeps it",
                    "input": {"type": "object"}}}},
            "permissions": {"templates.use": {"description": "Keep and use your own templates", "default": ["admin", "member"]}},
            "data": {"schema": {"version": 1, "collections": {
                ITEMS: {"type": "object", "per_subject": true, "required": ["updated"], "properties": {"newest": {"type": ["integer", "null"]}, "locked": {"type": ["integer", "null"]}, "draft": {"type": ["object", "null"]},
                    "starter": {"type": "boolean"}, "removed": {"type": "boolean"}, "created": {"type": "integer"}, "updated": {"type": "integer", "index": true}}},
                VERSIONS: {"type": "object", "per_subject": true, "required": ["template", "version", "at"], "properties": version}}}},
            "operations": {
                "templates.list": {"kind": "query", "permission": "templates.use", "description": "Your templates; with `usable`, only those that can be filled now",
                    "input": object(json!([]), json!({"usable": {"type": "boolean"}}))},
                "templates.get": {"kind": "query", "permission": "templates.use", "description": "One template whole: the version in use, a named one, or its draft",
                    "input": object(json!(["id"]), json!({"id": id, "version": number, "draft": {"type": "boolean"}})), "reasons": {"templates.none": "There is no such template", "templates.no_version": missing, "templates.no_draft": "It has no draft"}},
                "templates.versions": {"kind": "query", "permission": "templates.use", "description": "The versions of a template, newest first", "input": object(json!(["id"]), json!({"id": id})), "reasons": gone},
                "templates.try": {"kind": "query", "permission": "templates.use", "description": "Check a template and fill it with its example, keeping nothing",
                    "input": object(json!(CONTENT), content), "reasons": {"templates.kind_off": off}},
                "templates.save": {"kind": "command", "permission": "templates.use", "description": "Keep a new template, or a change to one, as a draft. A draft is never filled",
                    "input": object(json!(CONTENT), saved), "reasons": {"templates.none": "There is no such template", "templates.kind_off": off, "templates.problems": problems, "templates.many": "You have the most templates allowed"}},
                "templates.draft.drop": {"kind": "command", "permission": "templates.use", "description": "Throw a draft away; a template that never had a version goes with it", "input": object(json!(["id"]), json!({"id": id})), "reasons": gone},
                "templates.approve": {"kind": "command", "permission": "templates.use", "description": "Make the draft the next version. A lock stays where it is", "input": object(json!(["id"]), json!({"id": id})),
                    "reasons": {"templates.none": "There is no such template", "templates.no_draft": "It has no draft", "templates.kind_off": off, "templates.problems": problems}},
                "templates.lock": {"kind": "command", "permission": "templates.use", "description": "Use this version until the lock is taken off (null)",
                    "input": object(json!(["id", "version"]), json!({"id": id, "version": {"type": ["integer", "null"], "minimum": 1}})), "reasons": {"templates.none": "There is no such template", "templates.no_version": missing}},
                "templates.fork": {"kind": "command", "permission": "templates.use", "description": "Make a separate template from a version", "input": object(json!(["id"]), json!({"id": id, "version": number, "name": {"type": "string", "minLength": 1, "maxLength": 80}})),
                    "reasons": {"templates.none": "There is no such template", "templates.no_version": missing, "templates.not_approved": "It has no approved version", "templates.many": "You have the most templates allowed"}},
                "templates.remove": {"kind": "command", "permission": "templates.use", "description": "Remove a template and its versions. What was made with it stays", "input": object(json!(["id"]), json!({"id": id})), "reasons": gone},
                "templates.fill": {"kind": "query", "permission": "templates.use", "description": "Fill a template in: the text of the whole file, its type, and which version made it",
                    "input": object(json!(["id", "data"]), json!({"id": id, "data": {"type": "object"}, "version": number})),
                    "reasons": {"templates.none": "There is no such template", "templates.no_version": missing, "templates.not_approved": "It has no approved version", "templates.kind_off": off, "templates.inputs": "The inputs do not fit, listed in `problems`"}}
            }
        }))
        .expect("the templates manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("templates.list", |tx, i| {
            let on = kinds_on(tx)?;
            let mut items: Vec<Item> = vec![];
            let mut known = vec![];
            for d in tx.query(ITEMS, &Query::new().desc("updated").limit(1000))?.items {
                known.push(d.id.clone());
                if d.body["removed"] != true {
                    items.push(Item { id: d.id, body: d.body, ready: None });
                }
            }
            items.extend(starters(tx)?.into_iter().filter(|(k, _)| !known.contains(k)).map(|(k, t)| Item::untouched(k, t)));
            let mut out = vec![];
            for it in items {
                let (c, used) = (it.shown(tx)?, it.used());
                let kind = on.iter().find(|k| k["kind"] == c["kind"]);
                if i["usable"] == true && (used.is_none() || kind.is_none()) {
                    continue;
                }
                out.push(json!({"id": it.id, "name": c["name"], "description": c["description"], "kind": c["kind"], "kind_title": kind.map(|k| k["title"].clone()), "available": kind.is_some(),
                    "version": used, "newest": it.body["newest"], "locked": it.body["locked"].is_i64(), "draft": it.body["draft"].is_object(), "starter": it.body["starter"] == true, "updated": it.body["updated"]}));
            }
            Ok(json!({"templates": out}))
        });
        b.op("templates.get", |tx, i| {
            let it = Item::find(tx, s(&i, "id"))?;
            let (mut c, n) = if i["draft"] == true {
                let d = it.body["draft"].clone();
                if !d.is_object() {
                    return Err(refuse("templates.no_draft", "it has no draft"));
                }
                (d, None)
            } else {
                match i["version"].as_i64().or_else(|| it.used()) {
                    Some(n) => (content_of(&it.version(tx, n)?), Some(n)),
                    None => (it.shown(tx)?, None),
                }
            };
            c["id"] = json!(it.id);
            c["version"] = json!(n);
            Ok(c)
        });
        b.op("templates.versions", |tx, i| {
            let it = Item::find(tx, s(&i, "id"))?;
            let used = it.used();
            let one = |n: &Value, at: &Value| json!({"version": n, "at": at, "used": n.as_i64() == used});
            let all: Vec<Value> = match &it.ready {
                Some(t) => vec![one(&t["version"], &Value::Null)],
                None => versions(tx, &it.id)?.iter().map(|d| one(&d.body["version"], &d.body["at"])).collect(),
            };
            Ok(json!({"versions": all, "locked": it.body["locked"]}))
        });
        b.op("templates.try", |tx, i| {
            let bad = wrong(tx, &i)?;
            if !bad.is_empty() {
                return Ok(json!({"problems": bad, "text": null}));
            }
            let mut out = fill(tx, &i, &i["example"], Value::Null)?;
            out["problems"] = json!([]);
            Ok(out)
        });
        b.op("templates.save", |tx, i| {
            let bad = wrong(tx, &i)?;
            if !bad.is_empty() {
                return Err(told("templates.problems", "the template was not kept", &bad));
            }
            let mut it = match i["id"].as_str() {
                Some(id) => Item::find(tx, id)?,
                None => fresh(tx)?,
            };
            it.body["draft"] = content_of(&i);
            it.keep(tx)?;
            Ok(json!({"id": it.id}))
        });
        b.op("templates.draft.drop", |tx, i| {
            let mut it = Item::find(tx, s(&i, "id"))?;
            if it.body["draft"].is_object() {
                if it.body["newest"].is_null() {
                    tx.delete(ITEMS, &it.id)?;
                } else {
                    it.body["draft"] = Value::Null;
                    it.keep(tx)?;
                }
            }
            Ok(json!({"id": it.id}))
        });
        b.op("templates.approve", |tx, i| {
            let mut it = Item::find(tx, s(&i, "id"))?;
            let draft = it.body["draft"].take();
            if !draft.is_object() {
                return Err(refuse("templates.no_draft", "it has no draft"));
            }
            // its kind may ask for more than on the day it was written
            let bad = wrong(tx, &draft)?;
            if !bad.is_empty() {
                return Err(told("templates.problems", "the draft was not approved", &bad));
            }
            let n = it.body["newest"].as_i64().unwrap_or(0) + 1;
            keep_version(tx, &it.id, n, &draft)?;
            it.body["newest"] = json!(n);
            it.keep(tx)?;
            Ok(json!({"id": it.id, "version": n, "used": it.used()}))
        });
        b.op("templates.lock", |tx, i| {
            let mut it = Item::find(tx, s(&i, "id"))?;
            if let Some(n) = i["version"].as_i64() {
                it.version(tx, n)?;
            }
            it.body["locked"] = i["version"].clone();
            it.keep(tx)?;
            Ok(json!({"id": it.id, "used": it.used()}))
        });
        b.op("templates.fork", |tx, i| {
            let from = Item::find(tx, s(&i, "id"))?;
            let n = i["version"].as_i64().or_else(|| from.used()).ok_or_else(|| refuse("templates.not_approved", "it has no approved version"))?;
            let mut c = from.version(tx, n)?;
            if let Some(name) = i["name"].as_str() {
                c["name"] = json!(name);
            }
            let mut it = fresh(tx)?;
            keep_version(tx, &it.id, 1, &c)?;
            it.body["newest"] = json!(1);
            it.keep(tx)?;
            Ok(json!({"id": it.id, "version": 1}))
        });
        b.op("templates.remove", |tx, i| {
            let it = Item::find(tx, s(&i, "id"))?;
            for d in versions(tx, &it.id)? {
                tx.delete(VERSIONS, &d.id)?;
            }
            if it.id.starts_with(STARTER) {
                // the product brings it to everyone: that this person does not want it is kept
                tx.put(ITEMS, &it.id, json!({"removed": true, "updated": tx.now()}), Expect::Any)?;
            } else {
                tx.delete(ITEMS, &it.id)?;
            }
            Ok(json!({"id": it.id}))
        });
        b.op("templates.fill", |tx, i| {
            let it = Item::find(tx, s(&i, "id"))?;
            let n = i["version"].as_i64().or_else(|| it.used()).ok_or_else(|| refuse("templates.not_approved", "it has no approved version yet"))?;
            let c = it.version(tx, n)?;
            fill(tx, &c, &i["data"], json!({"id": it.id, "name": c["name"], "version": n}))
        });
    }
}

/// A new template of this person, not kept yet.
fn fresh(tx: &mut Tx) -> Result<Item> {
    if tx.query(ITEMS, &Query::new().limit(MAX_TEMPLATES))?.items.len() >= MAX_TEMPLATES {
        return Err(refuse("templates.many", "you have the most templates allowed: remove one first"));
    }
    Ok(Item { id: tx.new_id(), body: json!({"newest": null, "locked": null, "draft": null, "created": tx.now(), "updated": 0, "starter": false}), ready: None })
}
