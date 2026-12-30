// SPDX-License-Identifier: Apache-2.0
//! Which task waits for which: one record for each pair, both of the same project.
use crate::{util::*, TASKS};
use nuah_kernel::*;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

pub const WAITS: &str = "tasks.waits";
/// How many others one task may wait for.
const MOST: usize = 20;

fn bad(why: &str) -> Error {
    Error::reason(Category::Invalid, "tasks.bad_wait", "A task cannot wait for that one").with_params(json!({"why": why}))
}

/// Every record of a collection that meets `q`, however many there are.
pub fn all(tx: &Tx, collection: &str, q: Query) -> Result<Vec<Doc>> {
    let mut out = vec![];
    loop {
        let page = tx.query(collection, &q.clone().limit(1000).offset(out.len()))?.items;
        let n = page.len();
        out.extend(page);
        if n < 1000 {
            return Ok(out);
        }
    }
}

fn named(tx: &Tx, project: &str, v: &Value) -> Result<Doc> {
    let found = match v.as_i64() {
        Some(n) => tx.query(TASKS, &Query::new().eq("project", project).eq("number", n).limit(1))?.items.into_iter().next(),
        None => tx.get(TASKS, v.as_str().unwrap_or(""))?.filter(|d| text(&d.body, "project") == project),
    };
    found.ok_or_else(|| bad("none"))
}

/// Makes `on` the whole list of what `task` waits for. Answers the numbers before and after, or nothing when it is the same list.
pub fn set(tx: &mut Tx, project: &str, task: &Doc, on: &[Value]) -> Result<Option<(Vec<i64>, Vec<i64>)>> {
    let mut wanted: Vec<Doc> = vec![];
    for v in on {
        let d = named(tx, project, v)?;
        if !wanted.iter().any(|w| w.id == d.id) {
            wanted.push(d);
        }
    }
    if wanted.len() > MOST {
        return Err(Error::reason(Category::Invalid, "tasks.many_waits", "A task waits for at most 20 others"));
    }
    let (mut before, mut kept) = (vec![], HashSet::new());
    for r in all(tx, WAITS, Query::new().eq("task", task.id.as_str()))? {
        let on = text(&r.body, "on").to_string();
        let there = tx.get(TASKS, &on)?;
        before.extend(there.as_ref().and_then(|d| d.body["number"].as_i64()));
        if wanted.iter().any(|w| w.id == on) {
            kept.insert(on);
        } else {
            tx.delete(WAITS, &r.id)?;
        }
    }
    let new: Vec<&Doc> = wanted.iter().filter(|w| !kept.contains(&w.id)).collect();
    for w in &new {
        if w.id == task.id {
            return Err(bad("self"));
        }
        if w.body["archived"] == true {
            return Err(bad("archived"));
        }
        if w.body["parent"] == json!(task.id) || task.body["parent"] == json!(w.id) {
            return Err(bad("family"));
        }
        tx.create(WAITS, json!({"project": project, "task": task.id, "on": w.id}))?;
    }
    if !new.is_empty() {
        no_circle(tx, project, task, &new)?;
    }
    let mut after: Vec<i64> = wanted.iter().filter_map(|d| d.body["number"].as_i64()).collect();
    before.sort_unstable();
    after.sort_unstable();
    Ok((before != after).then_some((before, after)))
}

/// Refuses when one of `new` cannot be done before `task` is. A task waits for its own list, for its parent's, and a parent for its subtasks.
fn no_circle(tx: &Tx, project: &str, task: &Doc, new: &[&Doc]) -> Result<()> {
    let mut next: HashMap<String, Vec<String>> = HashMap::new();
    for r in all(tx, WAITS, Query::new().eq("project", project))? {
        next.entry(text(&r.body, "task").into()).or_default().push(text(&r.body, "on").into());
    }
    let (mut parent, mut subs): (HashMap<String, String>, HashMap<String, Vec<String>>) = Default::default();
    for d in all(tx, TASKS, Query::new().eq("project", project).ne("parent", Value::Null))? {
        let p = text(&d.body, "parent").to_string();
        subs.entry(p.clone()).or_default().push(d.id.clone());
        parent.insert(d.id, p);
    }
    // what waits for this task's list from now on: itself and its subtasks
    let ends: HashSet<&String> = std::iter::once(&task.id).chain(subs.get(&task.id).into_iter().flatten()).collect();
    let mut todo: Vec<&String> = new.iter().map(|d| &d.id).collect();
    let mut seen: HashSet<&String> = HashSet::new();
    while let Some(id) = todo.pop() {
        if ends.contains(id) {
            return Err(bad("circle"));
        }
        if seen.insert(id) {
            let own = next.get(id).into_iter().flatten();
            let above = parent.get(id).and_then(|p| next.get(p)).into_iter().flatten();
            todo.extend(own.chain(above).chain(subs.get(id).into_iter().flatten()));
        }
    }
    Ok(())
}

/// What the tasks of one project wait for, read once.
#[derive(Default)]
pub struct Waits {
    on: HashMap<String, Vec<String>>,
    tasks: HashMap<String, Doc>,
}

pub fn open(tx: &Tx, project: &str) -> Result<Waits> {
    let mut out = Waits::default();
    for r in all(tx, WAITS, Query::new().eq("project", project))? {
        let on = text(&r.body, "on").to_string();
        if !out.tasks.contains_key(&on) {
            // one that was deleted holds nobody up
            let Some(d) = tx.get(TASKS, &on)? else { continue };
            out.tasks.insert(on.clone(), d);
        }
        out.on.entry(text(&r.body, "task").into()).or_default().push(on);
    }
    Ok(out)
}

impl Waits {
    fn of<'a>(&'a self, id: &str) -> Vec<&'a Doc> {
        self.on.get(id).into_iter().flatten().filter_map(|on| self.tasks.get(on)).collect()
    }
    /// The numbers of the tasks that still hold this one up, those its parent waits for with them.
    pub fn blocks(&self, task: &Doc) -> Vec<i64> {
        let mut out: Vec<i64> = [self.of(&task.id), self.of(text(&task.body, "parent"))].concat().into_iter().filter(|d| d.body["completed_at"].is_null()).filter_map(|d| d.body["number"].as_i64()).collect();
        out.sort_unstable();
        out.dedup();
        out
    }
    /// The task's own list, as a page shows it.
    pub fn list(&self, task: &Doc) -> Value {
        let mut own = self.of(&task.id);
        own.sort_by_key(|d| d.body["number"].as_i64());
        json!(own.iter().map(|d| json!({"id": d.id, "number": d.body["number"], "title": d.body["title"], "done": !d.body["completed_at"].is_null(), "archived": d.body["archived"]})).collect::<Vec<_>>())
    }
}
