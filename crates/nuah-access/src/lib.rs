// SPDX-License-Identifier: Apache-2.0
//! One question for every plugin: may this person see, change, share or manage this item now, and what does it belong to? Whoever keeps an
//! item answers it at the point `access.item`. This plugin passes the question on and checks the answers. It keeps nothing and has no rule
//! of its own: whatever it cannot find out, nobody may.
//!
//! A plugin asks with [`may`] or [`may_each`] about the person who is calling, and with [`may_for`] about one who is not there.

use nuah_kernel::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const ID: &str = "@nuah/access";
/// Answered by whoever keeps items.
pub const ITEM: &str = "access.item";
/// Asked by plugins about somebody who is not there. It is a point and no Operation, because an Operation runs with the rights of whoever
/// calls, and then either a person could ask it too or a plugin could not ask it for a visitor.
pub const FOR: &str = "access.may_for";
/// Items one question may hold.
pub const MOST: usize = 200;
const RIGHTS: [&str; 4] = ["see", "change", "share", "manage"];

/// What somebody may do with an item they may see.
#[derive(Debug, Clone, PartialEq)]
pub struct Rights(Value);
impl Rights {
    /// `see`, `change`, `share` or `manage`.
    pub fn may(&self, what: &str) -> bool {
        self.0["can"].as_array().is_some_and(|c| c.iter().any(|x| x == what))
    }
    /// The item it belongs to.
    pub fn within(&self) -> Option<&Value> {
        self.0.get("in")
    }
}

fn rights(got: Value) -> Vec<Option<Rights>> {
    let all = got["items"].as_array().cloned().unwrap_or_default();
    all.into_iter().map(|x| x.is_object().then_some(Rights(x))).collect()
}

/// What the person calling may do with each of these items (`{type, id}`), however many; `None` for one that is missing or not for them.
/// The plugin asking needs `call:@nuah/access:access.may`.
pub fn may_each(tx: &mut Tx, items: &[Value]) -> Result<Vec<Option<Rights>>> {
    let mut out = vec![];
    for some in items.chunks(MOST) {
        out.extend(rights(tx.call("access.may", json!({"items": some}))?));
    }
    Ok(out)
}

/// The same for one item.
pub fn may(tx: &mut Tx, item: &Value) -> Result<Option<Rights>> {
    Ok(may_each(tx, std::slice::from_ref(item))?.pop().flatten())
}

/// What somebody who is not there may do with an item now. The plugin asking requires the point [`FOR`]. Whoever set this off may be a
/// visitor, so a failure is an internal error: which plugin it was stays in the log.
pub fn may_for(tx: &mut Tx, who: &str, item: &Value) -> Result<Option<Rights>> {
    let got = tx.extension_call(FOR, json!({"who": who, "items": [item]})).map_err(|e| Error::internal(format!("{FOR}: {}", e.message)))?;
    Ok(rights(got).pop().flatten())
}

fn failed(kind: &str, keeper: &str) -> Error {
    Error::reason(Category::Internal, "access.keeper_failed", &format!("{keeper} could not say who may do what with {kind}")).with_params(json!({"type": kind, "plugins": [keeper]}))
}

/// An answer the point allows: nothing, or some of the four rights with `see` among them.
fn sound(x: &Value) -> bool {
    x.is_null() || x["can"].as_array().is_some_and(|c| c.iter().any(|r| r == "see"))
}

/// Asks each keeper once for all of its items of a type. A type nobody keeps is answered like an item that is not there. One that two plugins
/// keep, or whose keeper fails, stops the whole question: no answer must look like a yes, and none like "not there".
fn ask(tx: &mut Tx, i: &Value) -> Result<Value> {
    let items = i["items"].as_array().cloned().unwrap_or_default();
    let mut keepers: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for p in tx.provided(ITEM)? {
        for kind in p["data"]["types"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            let of = keepers.entry(kind.into()).or_default();
            let plugin = p["plugin"].as_str().unwrap_or_default().to_string();
            if !of.contains(&plugin) {
                of.push(plugin);
            }
        }
    }
    let mut kinds: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (n, x) in items.iter().enumerate() {
        kinds.entry(x["type"].as_str().unwrap_or_default()).or_default().push(n);
    }
    let mut out = vec![Value::Null; items.len()];
    for (kind, places) in kinds {
        let keeper = match keepers.get(kind).map(Vec::as_slice) {
            None | Some([]) => continue,
            Some([one]) => one,
            Some(more) => {
                return Err(Error::reason(Category::Conflict, "access.two_keepers", &format!("{} all say they keep {kind}, so nobody can say who may do what with it", more.join(" and ")))
                    .with_params(json!({"type": kind, "plugins": more})))
            }
        };
        let mut question = json!({"items": places.iter().map(|n| &items[*n]).collect::<Vec<_>>()});
        if i["who"].is_string() {
            question["who"] = i["who"].clone();
        }
        // everybody at the point hears the question; only the keeper's word counts
        let said = tx.extension_call(ITEM, question)?;
        let said = said.as_array().into_iter().flatten().find(|a| a["provider"] == keeper.as_str() && a["ok"] == true);
        let answers = said.and_then(|a| a["output"]["items"].as_array()).filter(|a| a.len() == places.len() && a.iter().all(sound)).ok_or_else(|| failed(kind, keeper))?;
        for (n, x) in places.into_iter().zip(answers) {
            out[n] = x.clone();
        }
    }
    Ok(json!({"items": out}))
}

pub struct Access;

impl Plugin for Access {
    fn manifest(&self) -> Manifest {
        let kind = json!({"type": "string", "minLength": 3, "maxLength": 80});
        let id = json!({"type": "string", "minLength": 1, "maxLength": 200});
        let item = json!({"type": "object", "required": ["type", "id"], "additionalProperties": false, "description": "An item: its kind and id", "properties": {"type": kind, "id": id}});
        let items = json!({"type": "array", "minItems": 1, "maxItems": MOST, "items": item});
        let who = json!({"type": "string", "minLength": 1, "maxLength": 200, "description": "The stable id of a person"});
        let answer = json!({"type": ["object", "null"], "required": ["can"], "additionalProperties": false, "description": "Null when it is missing or not for this person, which are never told apart",
            "properties": {"can": {"type": "array", "minItems": 1, "items": {"type": "string", "enum": RIGHTS}}, "in": item}});
        let answers = json!({"type": "object", "required": ["items"], "additionalProperties": false, "properties": {"items": {"type": "array", "items": answer}}});
        let mut heard = answers.clone();
        heard["type"] = json!(["object", "null"]);
        let reasons = json!({
            "access.two_keepers": "Two plugins say they keep items of this kind, so nobody can say who may do what with them",
            "access.keeper_failed": "Whoever keeps these items could not answer now"});
        serde_json::from_value(json!({
            "id": ID, "version": "0.1.0", "name": "Access", "namespaces": ["access"],
            "description": "One question for every plugin: may this person see, change, share or manage this item now? Whoever keeps the item answers",
            "requires": {"extension_points": ["access.item@^1"]},
            "defines": {"extension_points": {
                ITEM: {"policy": "many", "version": "1.0.0", "on_failure": "report", "limits": {"ms": 3000},
                    "description": "Who may do what with an item, from the plugin that keeps it. `types` names the kinds it keeps: each kind has one keeper, and while two say they keep it nobody gets at its items. A question holds items of one kind; a plugin that does not keep that kind answers null. The keeper answers for each item in the same order: null when it is missing or not for this person, or `can`, which always holds `see`, with `change`, `share` (show it to others) and `manage` (look after it for everybody) as they may; and `in`, the item it belongs to, when they may see that. It is about the person asking, or about `who`, who is not there. A person's right is meant and nothing else: that something is switched off where the item is, others say for themselves. It costs one call of each plugin at this point for each kind asked about",
                    "input": {"type": "object", "required": ["items"], "additionalProperties": false, "properties": {"items": items, "who": who}},
                    "output": heard,
                    "data": {"type": "object", "required": ["types"], "additionalProperties": false, "properties": {"types": {"type": "array", "minItems": 1, "maxItems": 50, "items": kind}}}},
                FOR: {"policy": "single", "version": "1.0.0",
                    "description": "The same question about somebody who is not there, for a plugin that works in their name: a shared link, a schedule, a rule. Asked at every use, never only once. Null for everything when their account is closed. No person can ask it",
                    "input": {"type": "object", "required": ["who", "items"], "additionalProperties": false, "properties": {"who": who, "items": items}},
                    "output": answers}}},
            "provides": [{"extension_point": FOR}],
            "operations": {
                "access.may": {"kind": "query", "signed_in": true, "description": "What you may do with some items, in the order you name them: `see`, `change`, `share`, `manage`, and what each belongs to; null for one that is missing or not for you", "reasons": reasons,
                    "input": {"type": "object", "required": ["items"], "additionalProperties": false, "properties": {"items": items}}, "output": answers}
            }
        }))
        .expect("a valid manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("access.may", |tx, i| ask(tx, &i));
        b.provide(FOR, |tx, i| {
            if tx.is_active(i["who"].as_str().unwrap_or_default())? == Some(false) {
                return Ok(json!({"items": vec![Value::Null; i["items"].as_array().map_or(0, Vec::len)]}));
            }
            ask(tx, &i)
        });
    }
}
