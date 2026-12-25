// SPDX-License-Identifier: Apache-2.0
//! Any item as one document, with everything the plugins keep about it. This plugin keeps nothing and knows no item: each plugin hands over
//! its own part at the point `exports.part`, and only what the person asking may read, so a new plugin is in the export by itself.
//!
//! A part may hold items of its own (the tasks of a project). Every plugin is asked about those too, many at a time, so what is said on a task comes
//! with its project, and neither of the two plugins knows of the other. Nothing is asked about an item this person may not see (`@nuah/access`).
//! It is no backup: nothing here can be loaded again.

use nuah_kernel::*;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const POINT: &str = "exports.part";
const ALLOW: &str = "exports.allow";
/// Items a plugin is asked for at a time.
const PAGE: usize = 500;
/// The most one export holds, which a setting can only make less: the Core refuses an answer of 64 MiB, and a caller may wrap this one.
const MAX_BYTES: u64 = 60 << 20;

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

/// Items of one type still to be asked about, and what holds them.
struct Asked {
    on: Vec<Value>,
    within: Vec<Value>,
}

/// The names of the parts of each plugin, as it declares them.
struct Names(BTreeMap<String, Vec<String>>);
impl Names {
    /// What a part is called in the export: its name, with the plugin's where two plugins have one of the same name.
    fn shown(&self, plugin: &str, name: &str) -> String {
        let twice = self.0.values().filter(|names| names.iter().any(|n| n == name)).count() > 1;
        if twice { format!("{plugin}:{name}") } else { name.into() }
    }
    /// Those of a plugin that `done` does not hold.
    fn missing<'a>(&'a self, plugin: &'a str, done: &'a [String]) -> impl Iterator<Item = String> + 'a {
        self.0.get(plugin).into_iter().flatten().filter(|n| !done.contains(n)).map(|n| self.shown(plugin, n))
    }
}

struct Made {
    parts: Map<String, Value>,
    incomplete: BTreeSet<String>,
    left: u64,
}
impl Made {
    /// Takes in what fits; false when something did not.
    fn take(&mut self, part: &str, items: &[Value]) -> bool {
        let to = self.parts.entry(part).or_insert_with(|| json!([])).as_array_mut().expect("a list");
        for x in items {
            let size = x.to_string().len() as u64 + 1;
            if size > self.left {
                return false;
            }
            self.left -= size;
            to.push(x.clone());
        }
        true
    }
}

fn answers(tx: &mut Tx, ask: Value) -> Result<Vec<Value>> {
    Ok(tx.extension_call(POINT, ask)?.as_array().cloned().unwrap_or_default())
}

pub struct Export;

impl Plugin for Export {
    fn manifest(&self) -> Manifest {
        let item = json!({"type": "object", "required": ["type", "id"], "additionalProperties": false, "properties": {"type": {"type": "string", "minLength": 3, "maxLength": 80}, "id": {"type": "string", "minLength": 1, "maxLength": 200}}});
        let name = json!({"type": "string", "minLength": 1, "maxLength": 80});
        serde_json::from_value(json!({
            "id": "@nuah/export", "version": "0.1.0", "name": "Export", "namespaces": ["exports"],
            "description": "Any item as one document, with what every plugin keeps about it",
            "requires": {"plugins": [nuah_access::ID], "capabilities": ["call:@nuah/access:access.may"], "extension_points": ["exports.part@^1", "exports.allow@^1"]},
            "defines": {"extension_points": {
                "exports.allow": {"policy": "many", "version": "1.0.0", "purpose": "constraint",
                    "description": "Whether an item may be exported at all, asked once for the item someone wants. A product that lets people switch exports off says so here. Passing gives nobody anything: each part is still only for who may read it",
                    "input": {"type": "object", "required": ["on"], "properties": {"on": item}}},
                "exports.part": {"policy": "many", "version": "1.0.0",
                "description": "What a plugin keeps about some items of one type, all together: item by item as `on` has them, a page at a time and in the same order each time. It declares the names of its parts in `data`: its namespace, or a word after it. It answers only with what the person asking may read, and null when there is none of them it knows of and may speak of. `next` is asked for again as `after`, together with `of`, the plugin it came from: any other answers null. The next page may be of the plugin's next part, and a part it has left is whole. `holds` says that every item of the page is one of that type, by its `id`, and others are then asked about them: `in` names what holds them, and a plugin leaves out what it told there already",
                "input": {"type": "object", "required": ["on", "limit"], "properties": {"on": {"type": "array", "minItems": 1, "maxItems": PAGE, "items": item}, "in": {"type": "array", "items": item}, "of": {"type": "string"}, "after": {"type": "string"}, "limit": {"type": "integer"}}},
                "output": {"type": ["object", "null"], "required": ["name", "items"], "properties": {"name": name, "items": {"type": "array"}, "next": {"type": ["string", "null"]}, "holds": {"type": "string"}}},
                "data": {"type": "object", "required": ["parts"], "additionalProperties": false, "properties": {"parts": {"type": "array", "minItems": 1, "maxItems": 20, "items": name}}}}}},
            "settings_schema": {"type": "object", "additionalProperties": false, "properties": {"max_bytes": {"type": "integer", "minimum": 1, "maximum": MAX_BYTES, "title": "Size of one export", "x-tier": "owner", "x-apply": "live", "description": "The most one export holds, in bytes"}}},
            "permissions": {"exports.read": {"description": "Export what you can see", "default": ["admin", "member"]}},
            "operations": {
                "exports.make": {"kind": "query", "permission": "exports.read", "description": "An item as one document: for each part, what a plugin keeps about it and about the items in it, as far as you may read it. `incomplete` names the parts that failed or did not fit. This is not a backup: it cannot be loaded again",
                    "input": {"type": "object", "required": ["on"], "additionalProperties": false, "properties": {"on": item}},
                    "output": {"type": "object", "required": ["exported_at", "on", "parts", "incomplete"], "properties": {"exported_at": {"type": "integer"}, "on": item, "parts": {"type": "object"}, "incomplete": {"type": "array", "items": {"type": "string"}}}}}
            }
        }))
        .expect("a valid manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("exports.make", |tx, i| {
            // before anybody speaks of the item: a refusal of theirs would tell that it is there
            if nuah_access::may(tx, &i["on"])?.is_none() {
                return Err(Error::not_found("item"));
            }
            tx.extension_call(ALLOW, json!({"on": i["on"]}))?;
            let names = Names(tx.provided(POINT)?.iter().map(|p| {
                let parts = p["data"]["parts"].as_array().into_iter().flatten().filter_map(|n| n.as_str().map(String::from)).collect();
                (text(p, "plugin").to_string(), parts)
            }).collect());
            let mut made = Made { parts: Map::new(), incomplete: BTreeSet::new(), left: tx.settings()["max_bytes"].as_u64().unwrap_or(MAX_BYTES) };
            let mut seen = BTreeSet::from([i["on"].to_string()]);
            let mut waiting = VecDeque::from([Asked { on: vec![i["on"].clone()], within: vec![] }]);
            // who had something to tell about the items of a type
            let mut tells: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
            let mut full = false;
            // items whose keeper could not say whether they may be seen
            let mut unknown = vec![];
            while let Some(Asked { on, within }) = (!full).then(|| waiting.pop_front()).flatten() {
                let mut ask = json!({"on": on, "limit": PAGE});
                if !within.is_empty() {
                    ask["in"] = json!(within);
                }
                let told = tells.entry(text(&on[0], "type").into()).or_default();
                for mut a in answers(tx, ask.clone())? {
                    let plugin = text(&a, "provider").to_string();
                    if a["ok"] == true && a["output"].is_null() {
                        continue;
                    }
                    told.insert(plugin.clone());
                    // the parts of this plugin that are whole, the one being read, and the places it was asked to go on from
                    let (mut done, mut now, mut places) = (vec![], String::new(), BTreeSet::new());
                    loop {
                        let page = &a["output"];
                        let name = text(page, "name").to_string();
                        let known = names.0.get(&plugin).is_some_and(|n| n.contains(&name)) && !done.contains(&name);
                        if full || a["ok"] != true || !known {
                            made.incomplete.extend(names.missing(&plugin, &done));
                            break;
                        }
                        if name != now && !now.is_empty() {
                            done.push(now);
                        }
                        now = name;
                        let mut items = page["items"].as_array().cloned().unwrap_or_default();
                        let mut held = vec![];
                        if let Some(kind) = page["holds"].as_str() {
                            items.retain(|x| x["id"].is_string());
                            let named: Vec<Value> = items.iter().map(|x| json!({"type": kind, "id": x["id"]})).collect();
                            match nuah_access::may_each(tx, &named) {
                                Ok(rights) => {
                                    let mut open = rights.iter().map(Option::is_some);
                                    items.retain(|_| open.next() == Some(true));
                                    held.extend(named.into_iter().zip(rights).filter(|(x, r)| r.is_some() && seen.insert(x.to_string())).map(|(x, _)| x));
                                }
                                Err(_) => {
                                    made.incomplete.extend(names.missing(&plugin, &done));
                                    unknown.push(Asked { on: named, within: vec![] });
                                    items.clear();
                                }
                            }
                        }
                        full = !made.take(&names.shown(&plugin, &now), &items);
                        waiting.extend(held.chunks(PAGE).map(|some| Asked { on: some.to_vec(), within: on.clone() }));
                        let next = page["next"].as_str().map(String::from);
                        if full {
                            continue;
                        }
                        let Some(next) = next else { break };
                        if !places.insert(next.clone()) {
                            made.incomplete.extend(names.missing(&plugin, &done));
                            break;
                        }
                        ask["of"] = json!(plugin);
                        ask["after"] = json!(next);
                        // no answer to its own `next` is a failure
                        a = answers(tx, ask.clone())?.into_iter().find(|x| x["provider"] == plugin.as_str()).unwrap_or_default();
                    }
                    if let Some(o) = ask.as_object_mut() {
                        o.remove("of");
                        o.remove("after");
                    }
                }
            }
            // items nobody was asked about: whoever had something on others of their type, or anybody where none was asked about yet
            for Asked { on, .. } in waiting.iter().chain(&unknown) {
                let of_type = tells.get(text(&on[0], "type"));
                for plugin in names.0.keys().filter(|p| of_type.is_none_or(|t| t.contains(*p))) {
                    made.incomplete.extend(names.missing(plugin, &[]));
                }
            }
            if made.parts.is_empty() {
                return Err(if made.incomplete.is_empty() { Error::not_found("item") } else { Error::internal("nothing about this item could be read now") });
            }
            Ok(json!({"exported_at": tx.now(), "on": i["on"], "parts": made.parts, "incomplete": made.incomplete}))
        });
    }
}
