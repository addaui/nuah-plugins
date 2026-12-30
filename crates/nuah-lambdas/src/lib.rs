// SPDX-License-Identifier: Apache-2.0
//! `@nuah/lambdas`: code that is needed again. It is saved once under a name and called by that name with an input.
//!
//! This plugin keeps code, versions and the lock, and runs nothing: it hands the code to `@nuah/code-runs`, and hears how the run ended. One
//! rule says which version a call gets: the locked one, or the newest that has worked. A version is looked at when it is saved, and nothing
//! outside is touched only to look: one that names no address is called with its example, one that does is only loaded, until somebody calls
//! it for real. What cannot work is not kept. Nothing is repeated.
//!
//! A version that uses a secret of its owner is called for the first time only by its owner on the page, never with an access key. Until it
//! has worked once, the version before it goes on. This plugin knows the names of secrets and never a value.
#![recursion_limit = "256"]
mod manifest;
pub mod shape;

use nuah_kernel::*;
use serde_json::{json, Value};

const ME: &str = "@nuah/lambdas";
const ITEMS: &str = "lambdas.items";
const VERSIONS: &str = "lambdas.versions";
const CODES: &str = "lambdas.code";
/// The longest name, the longest code, the most a person keeps, and the longest example and shape.
const NAME: usize = 60;
const CODE: usize = 1 << 20;
const MOST: u64 = 1000;
const LONG: usize = 100_000;
/// How long lent secrets wait for the room of their run, which may stand in a line or fetch packages first.
const LOAN: i64 = 3_600_000;
/// How many calls the usual time and memory are taken from.
const RECENT: usize = 20;

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn number(v: &Value, k: &str) -> i64 {
    v[k].as_i64().unwrap_or(0)
}
fn refusal(category: Category, why: &str, says: &str) -> Error {
    Error::reason(category, &format!("lambdas.{why}"), says)
}
fn key(id: &str, version: i64) -> String {
    format!("{id}.{version}")
}
/// The fields of a body that are there.
fn some(from: &Value, fields: &[&str]) -> Value {
    fields.iter().filter_map(|k| from.get(*k).filter(|v| !v.is_null()).map(|v| (k.to_string(), v.clone()))).collect::<serde_json::Map<_, _>>().into()
}

fn all(tx: &Tx, collection: &str, q: Query) -> Result<Vec<Doc>> {
    let (mut out, mut at) = (vec![], 0);
    loop {
        let page = tx.query(collection, &q.clone().limit(500).offset(at))?;
        out.extend(page.items);
        match page.next {
            Some(n) => at = n,
            None => return Ok(out),
        }
    }
}
fn of_person(tx: &Tx, who: &str, name: &str) -> Result<Option<Doc>> {
    Ok(tx.query(ITEMS, &Query::new().eq("owner", who).eq("name", name).limit(1))?.items.into_iter().next())
}
/// The caller's own. One of somebody else and one that is not there get the same answer.
fn own(tx: &Tx, name: &str) -> Result<Doc> {
    of_person(tx, &tx.who().subject, name)?.ok_or_else(|| refusal(Category::NotFound, "none", "There is no such lambda"))
}
/// Its versions, newest first.
fn versions(tx: &Tx, id: &str) -> Result<Vec<Doc>> {
    all(tx, VERSIONS, Query::new().eq("lambda", id).desc("version"))
}
fn no_version() -> Error {
    refusal(Category::NotFound, "no_version", "There is no such version")
}

/// The one rule: the locked version is used, or the newest that has worked.
fn settle(tx: &mut Tx, id: &str, mut body: Value) -> Result<Value> {
    let worked = versions(tx, id)?.iter().find(|v| v.body["state"] == "works").map(|v| v.body["version"].clone());
    let used = body.get("locked").cloned().or(worked);
    if let Some(o) = body.as_object_mut() {
        o.remove("used");
        o.extend(used.map(|u| ("used".to_string(), u)));
    }
    tx.put(ITEMS, id, body.clone(), Expect::Any)?;
    Ok(body)
}
/// The version a call by name gets. When none ever worked there is nothing older to stay with: the newest that can be loaded.
fn current<'a>(item: &Value, all: &'a [Doc]) -> Option<&'a Doc> {
    let used = all.iter().find(|v| item["used"] == v.body["version"]);
    used.or_else(|| all.iter().find(|v| v.body["state"] != "checking")).or_else(|| all.first())
}
/// A version that is not kept; without any, the lambda never was.
fn let_go(tx: &mut Tx, id: &str, version: i64) -> Result<()> {
    tx.delete(VERSIONS, &key(id, version))?;
    if versions(tx, id)?.is_empty() {
        tx.delete(ITEMS, id)?;
    }
    Ok(())
}

fn show(item: &Doc, all: &[Doc]) -> Option<Value> {
    let now = &current(&item.body, all)?.body;
    let mut v = some(&item.body, &["name", "about", "newest", "used", "locked", "last", "changed"]);
    v["id"] = json!(item.id);
    for k in ["runtime", "version", "state", "reach"] {
        v[k] = now[k].clone();
    }
    if let Some(n) = all.first().filter(|n| number(&n.body, "version") > number(now, "version")) {
        v["newer"] = some(&n.body, &["version", "state"]);
        if let Some(s) = names(&n.body) {
            v["newer"]["secrets"] = s;
        }
    }
    if let Some(s) = names(now) {
        v["secrets"] = s;
    }
    Some(v)
}
/// The names of the secrets a version uses. None when it uses none.
fn names(v: &Value) -> Option<Value> {
    let all: Vec<&Value> = v["secrets"].as_array()?.iter().map(|s| &s["name"]).collect();
    (!all.is_empty()).then(|| json!(all))
}
/// The middle of the last calls that worked.
fn usual(v: &Value) -> Option<Value> {
    let recent = v["recent"].as_array().filter(|r| !r.is_empty())?;
    let middle = |at: usize| {
        let mut all: Vec<i64> = recent.iter().map(|r| r[at].as_i64().unwrap_or(0)).collect();
        all.sort_unstable();
        all[all.len() / 2]
    };
    Some(json!({"ms": middle(0), "memory_mb": middle(1)}))
}

fn save(cx: &Outbound, i: Value) -> Result<Value> {
    let name = text(&i, "name");
    if !name.chars().all(|c| "-_".contains(c) || c.is_alphanumeric() && !c.is_uppercase()) || name.starts_with(['-', '_']) {
        return Err(refusal(Category::Invalid, "name", "A name has small letters, digits, - and _, like weather-today"));
    }
    let mut kept = i.clone();
    match (i.get("shape"), i.get("example")) {
        (Some(s), e) => {
            if let Some(rule) = schema::unsupported(s).first() {
                return Err(refusal(Category::Invalid, "shape", &format!("The shape has a rule that cannot be checked here: {rule}")));
            }
            let e = e.ok_or_else(|| refusal(Category::Invalid, "example", "With a shape there has to be an example that fits it"))?;
            if let Some(wrong) = shape::wrong(s, e) {
                return Err(refusal(Category::Invalid, "example", &format!("The example does not fit the shape: {wrong}")));
            }
        }
        (None, Some(e)) => kept["shape"] = shape::of(e),
        // without either, any input is taken as it is
        (None, None) => {}
    }
    if kept["shape"].to_string().len() + kept["example"].to_string().len() > LONG {
        return Err(refusal(Category::Invalid, "example", "The example and the shape are longer than 100 kB together"));
    }
    let mut names = i["secrets"].as_array().cloned().unwrap_or_default();
    names.sort_by_key(Value::to_string);
    names.dedup();
    let asked = !names.is_empty();
    if asked {
        let known = cx.import("secrets", "service_secrets.known", json!({"names": names})).map_err(|e| match e.reason.as_deref() {
            Some("service_secrets.none") => refusal(Category::NotFound, "no_secret", &format!("{}. Its owner adds it on the page first", e.message)),
            _ => refusal(Category::Unsupported, "no_secret", "There are no secrets here"),
        })?;
        // naming a secret names its address
        let mut reach = i["reach"].as_array().cloned().unwrap_or_default();
        let mut secrets = vec![];
        for s in known["secrets"].as_array().into_iter().flatten() {
            if !reach.contains(&s["address"]) {
                reach.push(s["address"].clone());
            }
            secrets.push(some(s, &["name", "address", "env"]));
        }
        (kept["reach"], kept["secrets"]) = (json!(reach), json!(secrets));
    }
    let version = kept.clone();
    kept["who"] = json!(cx.who().subject);
    if let Some(via) = &cx.who().via {
        kept["through"] = json!(via);
    }
    let mut one = cx.call_as_self("lambdas.keep", kept)?;
    let outside = version["reach"].as_array().is_some_and(|r| !r.is_empty());
    let tries = i["try"] == true && (!asked || cx.who().via.is_none());
    let how = if outside && !tries { "load" } else { "call" };
    let begun = begin(cx, how, &one["id"], name, &one["version"], &version, i.get("example"));
    match begun {
        Ok(run) => {
            one["run"] = run;
            cx.call_as_self("lambdas.begun", one.clone())?;
            Ok(one)
        }
        Err(e) => {
            cx.call_as_self("lambdas.undo", one)?;
            Err(e)
        }
    }
}
/// Hand a version to the plugin that runs code.
fn begin(cx: &Outbound, how: &str, id: &Value, name: &str, version: &Value, v: &Value, input: Option<&Value>) -> Result<Value> {
    let mut order = some(v, &["runtime", "code", "packages", "list", "reach", "limits"]);
    (order["who"], order["how"], order["of"]) = (json!(cx.who().subject), json!(how), json!({"id": id, "name": name, "version": version}));
    if let Some(via) = &cx.who().via {
        order["through"] = json!(via);
    }
    if let Some(i) = input {
        order["input"] = i.clone();
    }
    if let Some(secrets) = v["secrets"].as_array().filter(|s| !s.is_empty()) {
        if how == "call" {
            let ask: Vec<Value> = secrets.iter().map(|s| some(s, &["name", "address"])).collect();
            let lent = cx.import("secrets", "service_secrets.lend", json!({"secrets": ask, "until": cx.now() + LOAN})).map_err(|e| refusal(e.category, "no_secret", &e.message))?;
            (order["ticket"], order["env"]) = (lent["ticket"].clone(), lent["env"].clone());
        } else {
            // it is only looked whether it can be loaded: a word that stands in for nothing
            order["env"] = secrets.iter().map(|s| json!([s["env"], "only-loaded"])).collect();
        }
    }
    Ok(cx.call_as_self("code_runs.begin", order)?["run"].clone())
}
fn call(cx: &Outbound, i: Value) -> Result<Value> {
    let v = cx.call("lambdas.get", some(&i, &["name", "version"]))?;
    if v["state"] == "checking" {
        return Err(refusal(Category::Conflict, "checking", "It is still looked at; try again in a moment"));
    }
    if let Some(names) = names(&v).filter(|_| v["state"] != "works" && cx.who().via.is_some()) {
        let says = format!("Version {} uses a secret and has not worked yet. Its owner tries it on the page first; then it can be called from here", v["version"]);
        return Err(refusal(Category::Denied, "owner_first", &says).with_params(json!({"version": v["version"], "secrets": names})));
    }
    if let Some(shape) = v.get("shape") {
        if let Some(wrong) = shape::wrong(shape, &i["input"]) {
            return Err(refusal(Category::Invalid, "input", &format!("The input does not fit: {wrong}")).with_params(json!({"shape": shape})));
        }
    }
    let run = begin(cx, "call", &v["id"], text(&i, "name"), &v["version"], &v, i.get("input"))?;
    Ok(json!({"run": run, "version": v["version"], "first": v["state"] == "not_tried"}))
}

fn keep(tx: &mut Tx, i: Value) -> Result<Value> {
    let (who, name, now) = (text(&i, "who"), text(&i, "name"), tx.now());
    let there = of_person(tx, who, name)?;
    if let Some(after) = i["after"].as_i64() {
        let newest = match &there {
            Some(d) => versions(tx, &d.id)?.first().map(|v| number(&v.body, "version")),
            None => None,
        };
        if newest != Some(after) {
            let says = newest.map_or_else(|| "It is not there any more".into(), |n| format!("Version {n} is newer than the one this was made from. Look at that first"));
            return Err(refusal(Category::Conflict, "newer", &says).with_params(json!({"newest": newest})));
        }
    }
    let (id, mut item) = match there {
        Some(_) if i["new"] == true => return Err(refusal(Category::Conflict, "exists", &format!("There is a lambda “{name}” already"))),
        Some(d) => (d.id, d.body),
        None if tx.count(ITEMS, &Query::new().eq("owner", who).conds)? >= MOST => return Err(refusal(Category::Conflict, "full", &format!("At most {MOST} lambdas. Remove one that is not needed"))),
        None => (tx.new_id(), json!({"owner": who, "name": name, "newest": 0, "made": now})),
    };
    let n = number(&item, "newest") + 1;
    (item["newest"], item["changed"]) = (json!(n), json!(now));
    if let Some(about) = i.get("about") {
        item["about"] = about.clone();
    }
    tx.put(ITEMS, &id, item, Expect::Any)?;
    let mut v = some(&i, &["runtime", "packages", "limits", "shape", "through", "secrets"]);
    // an example may be null
    if let Some(e) = i.get("example") {
        v["example"] = e.clone();
    }
    (v["lambda"], v["version"], v["state"], v["made"], v["reach"]) = (json!(id), json!(n), json!("checking"), json!(now), i.get("reach").cloned().unwrap_or(json!([])));
    tx.put(VERSIONS, &key(&id, n), v, Expect::Absent)?;
    tx.put(CODES, &key(&id, n), json!({"of": key(&id, n), "code": i["code"]}), Expect::Absent)?;
    Ok(json!({"id": id, "version": n}))
}

/// A run of one of these versions ended. Told again, it changes nothing.
fn hear(tx: &mut Tx, e: &Value) -> Result<()> {
    if e["of"]["by"] != ME {
        return Ok(());
    }
    let (id, n) = (text(&e["of"], "id"), number(&e["of"], "version"));
    let (Some(mut item), Some(mut v)) = (tx.get(ITEMS, id)?, tx.get(VERSIONS, &key(id, n))?) else { return Ok(()) };
    let (done, called) = (e["state"] == "done", e["how"] == "call");
    if v.body["state"] == "checking" {
        let outside = v.body["reach"].as_array().is_some_and(|r| !r.is_empty());
        if !done && !(outside && called && e["state"] == "unknown") {
            return let_go(tx, id, n);
        }
        v.body["state"] = json!("not_tried");
        v.body.as_object_mut().map(|o| o.remove("run"));
    }
    if v.body["list"].is_null() && !e["list"].is_null() {
        v.body["list"] = e["list"].clone();
    }
    if called {
        if done {
            v.body["state"] = json!("works");
            let mut recent = v.body["recent"].as_array().cloned().unwrap_or_default();
            let waited: i64 = ["load", "run", "reply"].iter().map(|k| number(&e["times"], k)).sum();
            recent.push(json!([waited, number(e, "memory_mb")]));
            let from = recent.len().saturating_sub(RECENT);
            v.body["recent"] = json!(recent[from..]);
        }
        item.body["last"] = some(e, &["run", "state", "reason", "limit", "limits", "ms", "times", "memory_mb"]);
        (item.body["last"]["version"], item.body["last"]["at"]) = (json!(n), json!(tx.now()));
    }
    tx.put(VERSIONS, &v.id, v.body, Expect::Any)?;
    settle(tx, id, item.body).map(|_| ())
}

pub struct Lambdas;

impl Plugin for Lambdas {
    fn manifest(&self) -> Manifest {
        manifest::manifest()
    }
    fn bind(&self, b: &mut Bindings) {
        b.outbound("lambdas.save", |cx, i| save(cx, i));
        b.outbound("lambdas.call", |cx, i| call(cx, i));
        b.op("lambdas.list", |tx, _| {
            let mut out = vec![];
            for item in all(tx, ITEMS, Query::new().eq("owner", tx.who().subject.clone()))? {
                out.extend(show(&item, &versions(tx, &item.id)?));
            }
            out.sort_by_key(|v| std::cmp::Reverse(number(v, "changed")));
            Ok(json!({"lambdas": out}))
        });
        b.op("lambdas.get", |tx, i| {
            let item = own(tx, text(&i, "name"))?;
            let all = versions(tx, &item.id)?;
            let one = match i["version"].as_i64() {
                Some(n) => all.iter().find(|v| number(&v.body, "version") == n),
                None => current(&item.body, &all),
            };
            let one = one.ok_or_else(no_version)?;
            let mut out = show(&item, &all).ok_or_else(no_version)?;
            for (k, v) in some(&one.body, &["version", "state", "runtime", "packages", "list", "reach", "limits", "shape", "run", "secrets"]).as_object().into_iter().flatten() {
                out[k] = v.clone();
            }
            if let Some(e) = one.body.get("example") {
                out["example"] = e.clone();
            }
            out["code"] = tx.get(CODES, &one.id)?.ok_or_else(no_version)?.body["code"].clone();
            let short = |v: &Doc| {
                let mut s = some(&v.body, &["version", "state", "runtime", "reach", "made", "through", "run", "secrets"]);
                if let Some(u) = usual(&v.body) {
                    s["usual"] = u;
                }
                s
            };
            out["versions"] = all.iter().map(short).collect();
            Ok(out)
        });
        b.op("lambdas.lock", |tx, i| {
            let mut item = own(tx, text(&i, "name"))?;
            if let Some(n) = i["version"].as_i64() {
                let v = tx.get(VERSIONS, &key(&item.id, n))?.ok_or_else(no_version)?;
                if v.body["state"] != "works" {
                    return Err(refusal(Category::Conflict, "never_worked", "This version has never worked; try it first"));
                }
                item.body["locked"] = json!(n);
            } else {
                item.body.as_object_mut().map(|o| o.remove("locked"));
            }
            item.body["changed"] = json!(tx.now());
            Ok(some(&settle(tx, &item.id, item.body)?, &["used", "locked"]))
        });
        b.op("lambdas.remove", |tx, i| {
            let item = own(tx, text(&i, "name"))?;
            tx.delete(ITEMS, &item.id)?;
            Ok(json!({}))
        });
        b.op("lambdas.keep", keep);
        b.op("lambdas.begun", |tx, i| {
            // it may be over already
            let id = key(text(&i, "id"), number(&i, "version"));
            if let Some(mut v) = tx.get(VERSIONS, &id)?.filter(|v| v.body["state"] == "checking") {
                v.body["run"] = i["run"].clone();
                tx.put(VERSIONS, &id, v.body, Expect::Any)?;
            }
            Ok(json!({}))
        });
        b.op("lambdas.undo", |tx, i| {
            let_go(tx, text(&i, "id"), number(&i, "version"))?;
            Ok(json!({}))
        });
        b.op("lambdas.tidy", |tx, _| {
            // what a version waits for is told by its run; without one nobody would ever say it
            for v in all(tx, VERSIONS, Query::new().eq("state", "checking"))?.into_iter().filter(|v| v.body["run"].is_null()) {
                let_go(tx, text(&v.body, "lambda"), number(&v.body, "version"))?;
            }
            Ok(json!({}))
        });
        b.listener("lambdas.hear", |tx, d| hear(tx, &d.event.data));
        // the packages of every version stay as long as it does
        b.provide("packages.needed", |tx, _| {
            let lists: std::collections::BTreeSet<String> = all(tx, VERSIONS, Query::new())?.iter().filter_map(|v| v.body["list"].as_str().map(String::from)).collect();
            Ok(json!({"lists": lists}))
        });
    }
    fn serve(&self, ctx: ServiceContext) -> Result<Option<Box<dyn Service>>> {
        // once, before the first call from outside; nothing goes on after it
        ctx.core.call_as_self("lambdas.tidy", json!({}))?;
        Ok(None)
    }
}
