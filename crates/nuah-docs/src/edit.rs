// SPDX-License-Identifier: Apache-2.0
//! Changes of single blocks. The person's page sends blocks, an agent sends words; both go through here. Whatever a change names is checked
//! against the document as it was before the whole edit, then the changes run in their order. One that is refused refuses them all.
use crate::body::{blocks, id_of, node_ok, set_id, text_of_block};
use nuah_kernel::*;
use nuah_richtext::markdown::{self, DIAGRAM, IMAGE, RAW};
use serde_json::{json, Map, Value};
use std::collections::HashSet;

fn no(category: Category, reason: &str, why: &str, params: Value) -> Error {
    Error::reason(category, reason, why).with_params(params)
}

fn bad(why: &str) -> Error {
    no(Category::Invalid, "docs.bad_change", why, json!({}))
}

fn gone(id: &str) -> Error {
    no(Category::Conflict, "docs.no_block", "there is no such block in the document", json!({"id": id}))
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

/// Exactly one of the two is given.
fn either(c: &Value, a: &str, b: &str) -> Result<()> {
    if c[a].is_null() != c[b].is_null() { Ok(()) } else { Err(bad(&format!("it needs either `{a}` or `{b}`"))) }
}

/// Runs `changes` on the body of `said`, the document as it is now. `structure` is the number the writer read. `make` gives the seed of a new
/// id. Returns the ids of the blocks that came in.
pub fn apply(said: &mut Value, structure: &Value, changes: &[Value], mut make: impl FnMut() -> String) -> Result<Vec<String>> {
    let numbered = |n: usize, mut e: Error| {
        if !e.params.is_object() {
            e.params = json!({});
        }
        e.params["change"] = json!(n);
        e
    };
    let mut named: HashSet<(&str, bool)> = HashSet::new();
    for (n, c) in changes.iter().enumerate() {
        check(said, structure, c).map_err(|e| numbered(n, e))?;
        if let Some(id) = c["id"].as_str() {
            let small = c["op"] == "change";
            if named.contains(&(id, false)) || (!small && named.contains(&(id, true))) {
                return Err(numbered(n, no(Category::Invalid, "docs.twice", "the same block is changed twice in one edit", json!({"id": id}))));
            }
            named.insert((id, small));
        }
    }
    let mut page = Page { list: blocks(&said["body"]).to_vec(), sources: said["body"]["sources"].as_object().cloned().unwrap_or_default(), made: vec![] };
    for (n, c) in changes.iter().enumerate() {
        page.run(c, &mut make).map_err(|e| numbered(n, e))?;
    }
    page.sources.retain(|id, _| page.list.iter().any(|b| id_of(b) == id));
    said["body"]["blocks"] = Value::Array(page.list);
    said["body"]["sources"] = Value::Object(page.sources);
    Ok(page.made)
}

/// What can be known of a change before any of them runs.
fn check(said: &Value, structure: &Value, c: &Value) -> Result<()> {
    let op = s(c, "op");
    if op != "insert" {
        let id = s(c, "id");
        let Some(rev) = said["touched"].get(id) else { return Err(gone(id)) };
        if c["rev"] != *rev {
            return Err(no(Category::Conflict, "docs.stale", "the block was changed since it was read", json!({"id": id, "rev": rev})));
        }
    }
    if matches!(op, "insert" | "move" | "remove") && *structure != said["structure"] {
        return Err(no(Category::Conflict, "docs.stale", "blocks came, went or moved since it was read", json!({"structure": said["structure"]})));
    }
    if matches!(op, "insert" | "move") {
        either(c, "after", "before")?;
        let (at, end) = if c["after"].is_null() { (s(c, "before"), "end") } else { (s(c, "after"), "start") };
        if at != end && said["touched"].get(at).is_none() {
            return Err(gone(at));
        }
        if at == s(c, "id") {
            return Err(bad("a block does not stand beside itself"));
        }
    }
    match op {
        "replace" => either(c, "text", "node"),
        "insert" => either(c, "text", "nodes"),
        "change" if s(c, "find").is_empty() || !c["put"].is_string() => Err(bad("it needs the words to `find` and those to `put` there")),
        _ => Ok(()),
    }
}

struct Page {
    list: Vec<Value>,
    sources: Map<String, Value>,
    made: Vec<String>,
}

impl Page {
    fn place(&self, id: &str) -> Result<usize> {
        self.list.iter().position(|b| id_of(b) == id).ok_or_else(|| gone(id))
    }

    fn beside(&self, c: &Value) -> Result<usize> {
        match (c["after"].as_str(), c["before"].as_str()) {
            (Some("start"), _) => Ok(0),
            (Some(id), _) => Ok(self.place(id)? + 1),
            (_, Some("end")) => Ok(self.list.len()),
            (_, id) => self.place(id.unwrap_or("")),
        }
    }

    fn run(&mut self, c: &Value, make: &mut impl FnMut() -> String) -> Result<()> {
        match s(c, "op") {
            "insert" => {
                let at = self.beside(c)?;
                let new = self.incoming(c, make)?;
                self.made.extend(new.iter().map(|b| id_of(b).to_string()));
                self.list.splice(at..at, new);
            }
            "move" => {
                let b = self.list.remove(self.place(s(c, "id"))?);
                let at = self.beside(c)?;
                self.list.insert(at, b);
            }
            "remove" => {
                self.list.remove(self.place(s(c, "id"))?);
            }
            _ => self.rewrite(c)?,
        }
        Ok(())
    }

    /// The blocks an insertion brings, each with an id that is new here.
    fn incoming(&mut self, c: &Value, make: &mut impl FnMut() -> String) -> Result<Vec<Value>> {
        let mut used: HashSet<String> = self.list.iter().map(|b| id_of(b).to_string()).collect();
        let mut out = vec![];
        if let Some(nodes) = c["nodes"].as_array() {
            for n in nodes {
                node_ok(n)?;
                let mut n = n.clone();
                if !crate::body::good_id(id_of(&n)) {
                    set_id(&mut n, &markdown::new_id(&make()));
                }
                if !used.insert(id_of(&n).to_string()) {
                    return Err(bad("a new block has the id of another"));
                }
                out.push(n);
            }
        } else {
            for mut r in markdown::read(s(c, "text"), &make(), true) {
                while !used.insert(id_of(&r.node).to_string()) {
                    set_id(&mut r.node, &markdown::new_id(&make()));
                }
                if let Some(source) = r.source {
                    self.sources.insert(id_of(&r.node).to_string(), json!(source));
                }
                out.push(r.node);
            }
        }
        if out.is_empty() { Err(bad("there is nothing to insert")) } else { Ok(out) }
    }

    /// `replace` and `change`: other content for one block, which stays the same block.
    fn rewrite(&mut self, c: &Value) -> Result<()> {
        let id = s(c, "id");
        let at = self.place(id)?;
        let old = &self.list[at];
        let (mut node, mut source) = (Value::Null, None);
        if c["node"].is_null() {
            if odd(old) {
                return Err(no(Category::Invalid, "docs.only_whole", "it holds something that words cannot say: it can only be moved or removed", json!({"id": id})));
            }
            let text = match c["find"].as_str() {
                Some(find) => put(self.sources.get(id).and_then(Value::as_str).map_or_else(|| markdown::write(old), str::to_string), find, s(c, "put"))?,
                None => s(c, "text").to_string(),
            };
            let mut read = markdown::read(&text, id, true);
            if read.len() != 1 && c["op"] == "change" && old["attrs"]["kind"] == RAW {
                // Markdown that is no single block was one before, and stays one
                read.truncate(0);
                let mut raw = old.clone();
                raw["attrs"]["data"]["source"] = json!(text);
                raw["attrs"]["fallback"] = json!({"text": text.lines().next().unwrap_or("")});
                read.push(markdown::Read { node: raw, source: None });
            }
            if read.len() != 1 {
                return Err(no(Category::Invalid, "docs.one_block", "one block stays one block: insert the others beside it", json!({"id": id, "blocks": read.len()})));
            }
            if let Some(r) = read.pop() {
                (node, source) = (r.node, r.source);
            }
            let (before, after) = (parts(old), parts(&node));
            if c["op"] == "replace" && c["shorter"] != true && before > 1 && after * 2 < before {
                return Err(no(Category::Invalid, "docs.shorter", "it would lose more than half of its items or rows", json!({"id": id, "before": before, "after": after})));
            }
            carry(old, &mut node);
        } else {
            node_ok(&c["node"])?;
            node = c["node"].clone();
        }
        set_id(&mut node, id);
        self.sources.remove(id);
        if let Some(x) = source {
            self.sources.insert(id.to_string(), json!(x));
        }
        self.list[at] = node;
        Ok(())
    }
}

/// `text` with `find`, which stands in it exactly once, made into `put`.
fn put(text: String, find: &str, put: &str) -> Result<String> {
    let at: Vec<usize> = text.char_indices().map(|(n, _)| n).filter(|n| text[*n..].starts_with(find)).collect();
    match at[..] {
        [n] => Ok(format!("{}{put}{}", &text[..n], &text[n + find.len()..])),
        _ => Err(no(Category::Invalid, "docs.not_found_once", "the words to find must stand in the block exactly once", json!({"times": at.len()}))),
    }
}

/// Whether a block holds an element that has no form in words.
fn odd(n: &Value) -> bool {
    let whole = matches!(n["type"].as_str(), Some("element" | "elementInline")) && ![IMAGE, DIAGRAM, RAW].contains(&s(&n["attrs"], "kind"));
    whole || n["content"].as_array().is_some_and(|k| k.iter().any(odd))
}

/// The items of a list or the rows of a table, with those inside.
fn parts(n: &Value) -> usize {
    let one = matches!(n["type"].as_str(), Some("listItem" | "taskItem" | "tableRow")) as usize;
    one + n["content"].as_array().map_or(0, |k| k.iter().map(parts).sum())
}

/// What words cannot say stays as it was, when it is still the same kind of block.
fn carry(old: &Value, new: &mut Value) {
    if old["type"] != new["type"] || old["attrs"]["kind"] != new["attrs"]["kind"] {
        return;
    }
    if old["type"] == "element" {
        let said = ["source", "file", "alt", "caption"];
        for (k, v) in old["attrs"]["data"].as_object().into_iter().flatten().filter(|(k, _)| !said.contains(&k.as_str())) {
            new["attrs"]["data"][k] = v.clone();
        }
    } else if let Some(a) = old["attrs"].get("align").filter(|a| !a.is_null()) {
        set_id(new, "");
        new["attrs"]["align"] = a.clone();
    }
}

/// The blocks of `said` for a reader who has only so much room: whole ones, from the first on that was not read yet.
pub fn pages(said: &Value, i: &Value) -> Result<Value> {
    let (body, list) = (&said["body"], blocks(&said["body"]));
    let find = |id: &str| list.iter().position(|b| id_of(b) == id).ok_or_else(|| gone(id));
    let level = |b: &Value| (b["type"] == "heading").then(|| b["attrs"]["level"].as_u64().unwrap_or(1));
    let end = |at: usize| level(&list[at]).map(|l| list[at + 1..].iter().position(|b| level(b).is_some_and(|x| x <= l)).map_or(list.len(), |n| at + 1 + n));
    let size = |t: &str| t.chars().count();
    let one = |b: &Value, text: String| {
        let kind = if b["type"] == "element" { &b["attrs"]["kind"] } else { &b["type"] };
        let mut out = json!({"id": id_of(b), "rev": said["touched"][id_of(b)], "kind": kind, "text": text});
        if let Some(l) = level(b) {
            out["level"] = json!(l);
        }
        out
    };
    if i["outline"] == true {
        let heads = list.iter().enumerate().filter_map(|(n, b)| {
            let end = end(n)?;
            let mut h = one(b, nuah_richtext::text_of(b).trim().to_string());
            h["characters"] = json!(list[n..end].iter().map(|b| size(&text_of_block(body, b)) + 2).sum::<usize>() - 2);
            Some(h)
        });
        return Ok(json!({"blocks": heads.collect::<Vec<_>>(), "next": null}));
    }
    let mut wanted: Vec<&Value> = match (i["section"].as_str(), i["ids"].as_array()) {
        (Some(id), _) => {
            let at = find(id)?;
            list[at..end(at).ok_or_else(|| gone(id))?].iter().collect()
        }
        (None, Some(some)) => {
            some.iter().try_for_each(|id| find(id.as_str().unwrap_or("")).map(|_| ()))?;
            list.iter().filter(|b| some.contains(&json!(id_of(b)))).collect()
        }
        _ => list.iter().collect(),
    };
    if let Some(id) = i["after"].as_str() {
        let at = wanted.iter().position(|b| id_of(b) == id).ok_or_else(|| gone(id))?;
        wanted.drain(..=at);
    }
    let room = i["room"].as_u64().unwrap_or(7000) as usize;
    let (mut out, mut left, mut larger, mut last) = (vec![], room, Value::Null, None);
    for (n, b) in wanted.iter().enumerate() {
        let text = text_of_block(body, b);
        let is = size(&text);
        if let (0, Some(from)) = (n, i["from"].as_u64()) {
            let mut slice = one(b, text.chars().skip(from as usize).take(room).collect());
            slice["characters"] = json!(is);
            slice["from"] = json!(from);
            larger = slice;
            last = Some(n);
            break;
        }
        if is > left {
            if out.is_empty() {
                larger = one(b, String::new());
                larger["characters"] = json!(is);
                larger.as_object_mut().into_iter().for_each(|o| {
                    o.remove("text");
                });
                last = Some(n);
            }
            break;
        }
        left -= is;
        out.push(one(b, text));
        last = Some(n);
    }
    let next = last.filter(|n| n + 1 < wanted.len()).map(|n| id_of(wanted[n]));
    let mut answer = json!({"blocks": out, "next": next});
    if !larger.is_null() {
        answer["larger"] = larger;
    }
    Ok(answer)
}
