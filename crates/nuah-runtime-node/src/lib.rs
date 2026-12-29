// SPDX-License-Identifier: Apache-2.0
//! `@nuah/runtime-node`: teaches one language, JavaScript and TypeScript on Node 24. Its packages come from npm: no install scripts, nothing
//! but the registry, and none younger than the days asked for.
use nuah_kernel::*;
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;

const VERSION: &str = "24";
const FOLDER: &str = "node_modules";
const LOCK: &str = "package-lock.json";
const REGISTRY: &str = "https://registry.npmjs.org/";

fn is_part(n: &str) -> bool {
    n.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit()) && n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "-_.".contains(c))
}
fn is_name(n: &str) -> bool {
    match n.strip_prefix('@') {
        Some(scoped) => scoped.split_once('/').is_some_and(|(s, n)| is_part(s) && is_part(n)),
        None => is_part(n),
    }
}
fn one(text: &str) -> Option<String> {
    let t = text.trim();
    // the first letter may be the @ of a scope
    let at = t.char_indices().skip(1).find(|c| c.1 == '@').map_or(t.len(), |c| c.0);
    let (name, range) = (&t[..at], t.get(at + 1..).unwrap_or("*").trim());
    let file = [".tgz", ".tar.gz", ".tar"].iter().any(|e| name.ends_with(e));
    let plain = !range.is_empty() && range.chars().all(|c| c.is_ascii_alphanumeric() || " .^~<>=|*+-".contains(c));
    (is_name(name) && !file && plain).then(|| if range == "*" { name.to_string() } else { format!("{name}@{range}") })
}
/// Names in their one right spelling and order, or the first that is none.
pub fn clean(packages: &[String]) -> std::result::Result<Vec<String>, String> {
    let all = packages.iter().map(|p| one(p).ok_or_else(|| p.clone())).collect::<std::result::Result<BTreeSet<_>, _>>()?;
    Ok(all.into_iter().collect())
}

/// What npm said, as versions or as a problem that names the package.
pub fn read(well: bool, log: &str, lock: Option<&str>) -> Value {
    if well {
        let lock: Value = lock.and_then(|l| serde_json::from_str(l).ok()).unwrap_or_default();
        // those at the top: what the code itself can import
        let top = |(at, p): (&String, &Value)| at.strip_prefix("node_modules/").filter(|n| is_name(n)).map(|n| (n.to_string(), p["version"].clone()));
        let versions: Map<String, Value> = lock["packages"].as_object().into_iter().flatten().filter_map(top).filter(|(_, v)| v.is_string()).collect();
        return if versions.is_empty() { json!({"problem": {"kind": "failed"}}) } else { json!({"versions": versions}) };
    }
    let named = |from: &str, to: char| {
        let after = &log[log.find(from)? + from.len()..];
        let text = after.split([to, '\n']).next()?;
        let at = text.char_indices().skip(1).find(|c| c.1 == '@').map_or(text.len(), |c| c.0);
        Some(&text[..at]).filter(|n| is_name(n))
    };
    // `peer react@"17.0.2" from react-dom@17.0.2`: the first line after this one says who wants what
    let wants = log.split_once("Could not resolve dependency:").and_then(|(_, l)| l.trim_start().lines().next()).unwrap_or("");
    let bare = |w: &str| w.char_indices().skip(1).find(|c| c.1 == '@').map(|c| w[..c.0].to_string()).filter(|n| is_name(n));
    let (with, wanting) = wants.split_once(" from ").map_or((None, None), |(what, who)| (what.split(' ').find_map(bare), bare(who.trim())));
    let (kind, package) = if log.contains("npm error code E404") { ("not_found", named("The requested resource '", '\'')) } else if log.contains("npm error code ENOVERSIONS") {
        ("too_new", named("No versions available for ", ' '))
    } else if log.contains("npm error code ETARGET") {
        (if log.contains("with a date before") { "too_new" } else { "not_found" }, named("No matching version found for ", ' '))
    } else if log.contains("npm error code ERESOLVE") {
        ("conflict", wanting.as_deref().filter(|_| with.is_some()))
    } else {
        ("failed", None)
    };
    match package {
        Some(p) if kind == "conflict" => json!({"problem": {"kind": kind, "package": p, "with": with}}),
        Some(p) => json!({"problem": {"kind": kind, "package": p}}),
        None => json!({"problem": {"kind": kind}}),
    }
}

/// The packages the code names at its top.
pub fn named(code: &str) -> std::result::Result<Vec<String>, String> {
    let Some(script) = nuah_runtimes::script(code, "//") else { return Ok(vec![]) };
    let script: toml::Table = script.parse().map_err(|_| "it is not TOML".to_string())?;
    let Some(all) = script.get("packages") else { return Ok(vec![]) };
    let all = all.as_array().and_then(|a| a.iter().map(|p| p.as_str().map(String::from)).collect::<Option<Vec<_>>>());
    all.ok_or("`packages` is a list of names".into())
}
fn start(i: Value) -> Result<Value> {
    let code = i["code"].as_str().unwrap_or("");
    let packages = named(code).map_err(|e| {
        Error::reason(Category::Invalid, "runtime-node.script", &format!("The list at the top of the code cannot be read: {e}. Write it like packages = [\"zod\"]"))
    })?;
    let mut env = json!([["NODE_NO_WARNINGS", "1"]]);
    env.as_array_mut().expect("a list").extend(nuah_runtimes::env(&i["how"]).into_iter().map(|p| json!(p)));
    Ok(json!({"packages": packages, "files": [{"name": "code.mts", "text": code}, {"name": "wrap.mjs", "text": include_str!("wrap.mjs")}], "env": env, "command": ["node", "wrap.mjs"]}))
}

fn fetch(tx: &mut Tx, i: Value) -> Result<Value> {
    let asked: Vec<String> = serde_json::from_value(i["packages"].clone()).unwrap_or_default();
    let packages = clean(&asked).map_err(|p| {
        Error::reason(Category::Invalid, "runtime-node.package", &format!("“{p}” is not the name of an npm package. Write it like zod or zod@4; links, repositories and files are not possible"))
    })?;
    let settings = tx.settings();
    let registry = settings["registry"].as_str().unwrap_or(REGISTRY);
    let days = i["wait_days"].as_u64().unwrap_or(3);
    let lock = i["lock"].as_str();
    let how = if lock.is_some() { "ci".to_string() } else { format!("install --min-release-age={days}") };
    let script = format!(
        "[ \"$(node -p 'process.versions.node.split(\".\")[0]')\" = {VERSION} ] || {{ echo 'this is not Node {VERSION}'; exit 1; }}
exec npm {how} --ignore-scripts --no-bin-links --allow-git=none --allow-remote=none --allow-file=none --allow-directory=none --no-audit --no-fund -- \"$@\""
    );
    // always with a version, so that no name can be taken for a file
    let mut command = vec!["sh".to_string(), "-c".into(), script, "sh".into()];
    command.extend(packages.iter().map(|p| if p[1..].contains('@') { p.clone() } else { format!("{p}@*") }));
    let env = [("npm_config_registry", registry), ("npm_config_cache", "tmp/npm"), ("npm_config_update_notifier", "false")];
    let host = registry.split('/').nth(2).unwrap_or("");
    // with a name of its own, or npm writes that of the folder into the list
    let mut own = json!({"name": "set", "private": true});
    let mut files = vec![];
    if let Some(l) = lock {
        let all: Value = serde_json::from_str(l).map_err(|_| Error::internal("a kept list is not JSON"))?;
        own["dependencies"] = all["packages"][""]["dependencies"].clone();
        files.push(json!({"name": LOCK, "text": l}));
    }
    files.push(json!({"name": "package.json", "text": own.to_string()}));
    Ok(json!({"packages": packages, "reach": [host], "files": files, "env": env, "command": command, "results": [LOCK]}))
}

pub struct RuntimeNode;
impl Plugin for RuntimeNode {
    fn manifest(&self) -> Manifest {
        let ns = "runtime-node";
        serde_json::from_value(json!({
            "manifest": 2, "id": "@nuah/runtime-node", "publisher": "nuah", "version": "0.2.0", "name": "Node", "namespaces": [ns],
            "description": "JavaScript and TypeScript on Node 24 for foreign code, with packages from npm",
            "requires": {"extension_points": ["runtimes.runtime@^1"]},
            "provides": [{"extension_point": "runtimes.runtime", "operations": [format!("{ns}.start"), format!("{ns}.fetch"), format!("{ns}.read")], "data": nuah_runtimes::data(ns, "node", "Node", VERSION, FOLDER)}],
            "settings_schema": {"type": "object", "additionalProperties": false, "properties": {
                "registry": {"type": "string", "maxLength": 300, "default": REGISTRY, "title": "Registry", "description": "Where packages are looked up; a mirror of your own is possible", "x-tier": "owner", "x-apply": "live"}}},
            "operations": nuah_runtimes::operations(ns)
        }))
        .expect("a valid manifest")
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("runtimes.runtime", |_, _| Ok(json!({})));
        b.op("runtime-node.start", |_, i| start(i));
        b.op("runtime-node.fetch", fetch);
        b.op("runtime-node.read", |_, i| {
            let lock = i["files"].as_array().into_iter().flatten().find(|f| f["name"] == LOCK).and_then(|f| f["text"].as_str());
            Ok(nuah_runtimes::came(read(i["well"] == true, i["log"].as_str().unwrap_or(""), lock), lock))
        });
    }
}
