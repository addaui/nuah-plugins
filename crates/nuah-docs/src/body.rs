// SPDX-License-Identifier: Apache-2.0
//! What a document says: a list of blocks, `{"format": 1, "blocks": [node..], "sources": {id: Markdown}}`. The words are always made from
//! the blocks. `sources` holds the exact Markdown of blocks that were read from it and would be written with other signs; it is ours alone,
//! and an entry goes when its block changes.
use nuah_kernel::*;
use nuah_richtext::markdown::{self, FORMAT};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};

pub const MAX_BLOCKS: usize = 2000;
pub const MAX_BYTES: usize = 1_000_000;
pub const MAX_TEXT: usize = 100_000;

pub fn blocks(body: &Value) -> &[Value] {
    body["blocks"].as_array().map_or(&[], Vec::as_slice)
}

pub fn id_of(node: &Value) -> &str {
    node["attrs"]["blockId"].as_str().unwrap_or("")
}

pub fn set_id(node: &mut Value, id: &str) {
    if !node["attrs"].is_object() {
        node["attrs"] = json!({});
    }
    node["attrs"]["blockId"] = json!(id);
}

/// A block's id as every editor makes it.
pub fn good_id(id: &str) -> bool {
    id.len() == 9 && id.starts_with('b') && id.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

fn bad(why: &str) -> Error {
    Error::reason(Category::Invalid, "docs.bad_body", why)
}

fn too_big(limit: &str, most: usize, is: usize) -> Error {
    Error::reason(Category::Invalid, "docs.too_big", &format!("a document has at most {most} {limit}; this one has {is}")).with_params(json!({"limit": limit, "most": most, "is": is}))
}

/// The blocks of a Markdown text. The same text and seed always give the same ids.
pub fn from_text(text: &str, seed: &str, pictures: bool) -> Value {
    let (mut list, mut sources) = (vec![], Map::new());
    for r in markdown::read(text, seed, pictures) {
        if let Some(s) = r.source {
            sources.insert(id_of(&r.node).to_string(), json!(s));
        }
        list.push(r.node);
    }
    json!({"format": FORMAT, "blocks": list, "sources": sources})
}

/// One block as Markdown.
pub fn text_of_block(body: &Value, node: &Value) -> String {
    match body["sources"][id_of(node)].as_str() {
        Some(s) => s.to_string(),
        None => markdown::write(node),
    }
}

pub fn text_of(body: &Value) -> String {
    blocks(body).iter().map(|b| text_of_block(body, b)).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n")
}

/// What a node says, without what an editor adds to every node and without its id.
fn bare(n: &Value) -> Value {
    let Some(o) = n.as_object() else { return n.clone() };
    let mut out = o.clone();
    let element = matches!(n["type"].as_str(), Some("element" | "elementInline"));
    if let Some(Value::Object(a)) = out.get_mut("attrs") {
        a.retain(|k, v| match k.as_str() {
            "blockId" | "copy" => false,
            "plugin" => element,
            "fallback" => !element,
            "v" => element,
            "colspan" | "rowspan" => *v != json!(1),
            _ => !v.is_null(),
        });
    }
    out.retain(|k, v| match k.as_str() {
        "attrs" => v.as_object().is_none_or(|a| !a.is_empty()),
        "content" | "marks" => v.as_array().is_none_or(|a| !a.is_empty()),
        _ => true,
    });
    if let Some(Value::Array(kids)) = out.get_mut("content") {
        kids.iter_mut().for_each(|k| *k = bare(k));
    }
    Value::Object(out)
}

pub fn same(a: &Value, b: &Value) -> bool {
    a == b || bare(a) == bare(b)
}

/// Every link must lead somewhere a link may lead.
fn links_ok(n: &Value) -> bool {
    let marks = n["marks"].as_array().is_none_or(|m| m.iter().filter(|m| m["type"] == "link").all(|m| m["attrs"]["href"].as_str().is_some_and(markdown::safe_url)));
    marks && n["content"].as_array().is_none_or(|k| k.iter().all(links_ok))
}

/// Whether one block may stand in a document.
pub fn node_ok(n: &Value) -> Result<()> {
    if !n.is_object() || matches!(n["type"].as_str(), None | Some("text" | "doc")) {
        return Err(bad("every block is a node of its own"));
    }
    if !links_ok(n) {
        return Err(bad("it has a link that may lead to a program"));
    }
    Ok(())
}

/// A body that was sent, made ready to be kept: checked, every block with an id of its own, and the exact sources of the blocks of `before`
/// that did not change.
pub fn accept(sent: &Value, before: Option<&Value>, tx: &Tx) -> Result<Value> {
    if sent["format"] != json!(FORMAT) {
        return Err(bad("this form of a body is not known here"));
    }
    let Some(list) = sent["blocks"].as_array() else { return Err(bad("it has no list of blocks")) };
    if list.len() > MAX_BLOCKS.max(before.map_or(0, |b| blocks(b).len())) {
        return Err(too_big("blocks", MAX_BLOCKS, list.len()));
    }
    list.iter().try_for_each(node_ok)?;
    let mut list = list.clone();
    let mut seen: HashSet<String> = HashSet::new();
    for n in &mut list {
        if !good_id(id_of(n)) || seen.contains(id_of(n)) {
            set_id(n, &fresh(tx, &seen));
        }
        seen.insert(id_of(n).to_string());
    }
    let mut body = json!({"format": FORMAT, "blocks": list, "sources": {}});
    if let Some(old) = before {
        body["sources"] = sources_left(&body, old);
    }
    measure(&body, before)?;
    Ok(body)
}

/// An id no block has.
pub fn fresh(tx: &Tx, seen: &HashSet<String>) -> String {
    loop {
        let id = markdown::new_id(&tx.new_id());
        if !seen.contains(&id) {
            return id;
        }
    }
}

/// The sources of `old` whose blocks are in `body` as they were.
fn sources_left(body: &Value, old: &Value) -> Value {
    let was: HashMap<&str, &Value> = blocks(old).iter().map(|b| (id_of(b), b)).collect();
    let left: Map<String, Value> = blocks(body).iter().filter_map(|b| Some((id_of(b).to_string(), old["sources"].get(id_of(b)).filter(|_| was.get(id_of(b)).is_some_and(|o| same(o, b)))?.clone()))).collect();
    Value::Object(left)
}

/// Refuses what is too big to be kept, and says by how much. A document from before these limits may be larger than they allow: it can still
/// be changed, as long as it does not grow (`was`: what it said before the change).
pub fn measure(body: &Value, was: Option<&Value>) -> Result<()> {
    let sizes: [(&str, usize, fn(&Value) -> usize); 3] =
        [("blocks", MAX_BLOCKS, |b| blocks(b).len()), ("bytes", MAX_BYTES, |b| b.to_string().len()), ("characters", MAX_TEXT, |b| text_of(b).chars().count())];
    for (name, most, size) in sizes {
        let is = size(body);
        if is > most && is > was.map_or(0, size) {
            return Err(too_big(name, most, is));
        }
    }
    nuah_richtext::check("body", &json!({"type": "doc", "content": body["blocks"]}))
}

/// Gives blocks that were made from words the ids they had in `old`. Only where there is no doubt: a block that is written exactly the same,
/// once in each of the two.
pub fn keep_ids(body: &mut Value, old: &Value) {
    fn once(body: &Value) -> HashMap<String, Option<usize>> {
        let mut at: HashMap<String, Option<usize>> = HashMap::new();
        for (n, b) in blocks(body).iter().enumerate() {
            at.entry(text_of_block(body, b)).and_modify(|x| *x = None).or_insert(Some(n));
        }
        at
    }
    let (had, now) = (once(old), once(body));
    let (mut list, mut sources) = (blocks(body).to_vec(), body["sources"].as_object().cloned().unwrap_or_default());
    for (text, n) in now {
        let (Some(n), Some(Some(o))) = (n, had.get(&text)) else { continue };
        let was = blocks(old)[*o].clone();
        if let Some(source) = sources.remove(id_of(&list[n])) {
            sources.insert(id_of(&was).to_string(), source);
        }
        list[n] = was;
    }
    body["blocks"] = Value::Array(list);
    body["sources"] = Value::Object(sources);
}

/// What a yes is for: the kind, the title, the reason and every block. Not the links to other items: they lead elsewhere and say nothing.
pub fn digest(kind: &str, said: &Value) -> String {
    fn sorted(v: &Value) -> Value {
        match v {
            Value::Object(o) => json!(o.iter().map(|(k, v)| (k.clone(), sorted(v))).collect::<BTreeMap<_, _>>()),
            Value::Array(a) => Value::Array(a.iter().map(sorted).collect()),
            v => v.clone(),
        }
    }
    let whole = json!([kind, said["title"], said["why"], sorted(&said["body"])]).to_string();
    Sha256::digest(whole.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// Whether there is anything in it to read or look at.
pub fn says_nothing(body: &Value) -> bool {
    fn nothing(n: &Value) -> bool {
        !matches!(n["type"].as_str(), Some("element" | "elementInline")) && n["text"].as_str().unwrap_or("").trim().is_empty() && n["content"].as_array().is_none_or(|k| k.iter().all(nothing))
    }
    blocks(body).iter().all(nothing)
}
