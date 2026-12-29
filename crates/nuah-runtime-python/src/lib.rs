// SPDX-License-Identifier: Apache-2.0
//! `@nuah/runtime-python`: teaches one language, Python 3.13. Its packages come from the Python Package Index, fetched by uv: only builds that
//! are ready made, so that nothing of a package runs while it is fetched, and none younger than the days asked for.
use nuah_kernel::*;
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;

const VERSION: &str = "3.13";
const FOLDER: &str = "packages";
const LOCK: &str = "lock.txt";

fn is_name(n: &str) -> bool {
    let end = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
    end(n.chars().next()) && end(n.chars().last()) && n.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}
/// Python takes `Foo.Bar`, `foo_bar` and `foo-bar` for one name.
fn plain(n: &str) -> String {
    let parts: Vec<String> = n.split(['-', '_', '.']).filter(|p| !p.is_empty()).map(str::to_ascii_lowercase).collect();
    parts.join("-")
}
fn one(text: &str) -> Option<String> {
    let t = text.trim();
    let at = t.find(['[', '=', '<', '>', '!', '~']).unwrap_or(t.len());
    let (name, mut rest) = (t[..at].trim(), &t[at..]);
    if !is_name(name) {
        return None;
    }
    let mut out = plain(name);
    if let Some(r) = rest.strip_prefix('[') {
        let (extras, after) = r.split_once(']')?;
        let extras = extras.split(',').map(str::trim).map(|e| is_name(e).then(|| plain(e))).collect::<Option<BTreeSet<_>>>()?;
        out += &format!("[{}]", extras.into_iter().collect::<Vec<_>>().join(","));
        rest = after.trim();
    }
    if !rest.is_empty() {
        let bound = |s: &str| {
            let s = s.trim();
            let op = ["==", "!=", "<=", ">=", "~=", "<", ">"].into_iter().find(|o| s.starts_with(o))?;
            let v = s[op.len()..].trim();
            (!v.is_empty() && v.chars().all(|c| c.is_ascii_alphanumeric() || ".*+!".contains(c))).then(|| format!("{op}{v}"))
        };
        let bounds = rest.split(',').map(bound).collect::<Option<BTreeSet<_>>>()?;
        out += &bounds.into_iter().collect::<Vec<_>>().join(",");
    }
    Some(out)
}
/// Names in their one right spelling and order, or the first that is none.
pub fn clean(packages: &[String]) -> std::result::Result<Vec<String>, String> {
    let all = packages.iter().map(|p| one(p).ok_or_else(|| p.clone())).collect::<std::result::Result<BTreeSet<_>, _>>()?;
    Ok(all.into_iter().collect())
}

/// What stands between two pieces of a text, if it is a name.
fn between<'a>(text: &'a str, from: &str, to: &str) -> Option<&'a str> {
    let after = &text[text.find(from)? + from.len()..];
    Some(after[..after.find(to)?].trim()).filter(|n| is_name(n))
}
/// The first two packages of which uv says that one depends on the other.
fn conflict(log: &str) -> Option<(&str, &str)> {
    let name = |w: &str| w.split(['=', '<', '>', '!', '~', '[', ',']).next().map(str::len).filter(|n| is_name(&w[..*n]));
    let (before, after) = [" depends on ", " depend on "].iter().filter_map(|d| log.split_once(d)).min_by_key(|(b, _)| b.len())?;
    let (package, with) = (before.rsplit(' ').next()?, after.split(' ').next()?);
    Some((&package[..name(package)?], &with[..name(with)?]))
}
/// What uv said, as versions or as a problem that names the package.
pub fn read(well: bool, log: &str, lock: Option<&str>) -> Value {
    let problem = |kind: &str, package: Option<&str>| match package {
        Some(p) => json!({"problem": {"kind": kind, "package": p}}),
        None => json!({"problem": {"kind": kind}}),
    };
    if well {
        let line = |l: &str| -> Option<(String, Value)> {
            let (name, rest) = l.split_once("==")?;
            is_name(name).then(|| (name.into(), json!(rest.split([' ', '\\', ';']).next())))
        };
        let versions: Map<String, Value> = lock.unwrap_or("").lines().filter_map(line).collect();
        return if versions.is_empty() { problem("failed", None) } else { json!({"versions": versions}) };
    }
    // uv breaks its sentences to the width of a screen
    let log = log.split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some(p) = between(&log, "Wheels are required for `", "`") {
        return problem("no_ready_build", Some(p));
    }
    if let Some(before) = log.split(" was not found in the package registry").next().filter(|b| b.len() < log.len()) {
        return problem("not_found", before.rsplit(' ').next().filter(|n| is_name(n)));
    }
    if let Some(before) = log.split("` was filtered by `exclude-newer`").next().filter(|b| b.len() < log.len()) {
        return problem("too_new", before.rsplit('`').next().filter(|n| is_name(n)));
    }
    // before the versions that are not there: uv also speaks of those to explain a conflict
    if let Some((package, with)) = conflict(&log) {
        return json!({"problem": {"kind": "conflict", "package": package, "with": with}});
    }
    for from in ["there is no version of ", "there are no versions of "] {
        if let Some((_, after)) = log.split_once(from) {
            return problem("not_found", after.split([' ', '=', '<', '>', '!', '~', '[']).next().filter(|n| is_name(n)));
        }
    }
    if log.contains("No solution found") {
        return problem("conflict", None);
    }
    problem("failed", None)
}

/// The packages the code names at its top.
pub fn named(code: &str) -> std::result::Result<Vec<String>, String> {
    let Some(script) = nuah_runtimes::script(code, "#") else { return Ok(vec![]) };
    let script: toml::Table = script.parse().map_err(|_| "it is not TOML".to_string())?;
    let Some(all) = script.get("dependencies") else { return Ok(vec![]) };
    let all = all.as_array().and_then(|a| a.iter().map(|p| p.as_str().map(String::from)).collect::<Option<Vec<_>>>());
    all.ok_or("`dependencies` is a list of names".into())
}
fn start(i: Value) -> Result<Value> {
    let code = i["code"].as_str().unwrap_or("");
    let packages = named(code).map_err(|e| {
        Error::reason(Category::Invalid, "runtime-python.script", &format!("The list at the top of the code cannot be read: {e}. Write it like dependencies = [\"pandas\"]"))
    })?;
    let mut env = json!([["PYTHONPATH", "packages"], ["PYTHONDONTWRITEBYTECODE", "1"], ["MPLBACKEND", "Agg"], ["MPLCONFIGDIR", "tmp"]]);
    env.as_array_mut().expect("a list").extend(nuah_runtimes::env(&i["how"]).into_iter().map(|p| json!(p)));
    Ok(json!({"packages": packages, "files": [{"name": "code.py", "text": code}, {"name": "wrap.py", "text": include_str!("wrap.py")}], "env": env, "command": ["python3", "-u", "wrap.py"]}))
}

fn fetch(tx: &mut Tx, i: Value) -> Result<Value> {
    let asked: Vec<String> = serde_json::from_value(i["packages"].clone()).unwrap_or_default();
    let packages = clean(&asked).map_err(|p| {
        Error::reason(Category::Invalid, "runtime-python.package", &format!("“{p}” is not the name of a Python package. Write it like pandas or pandas==2.2; links and files are not possible"))
    })?;
    let settings = tx.settings();
    let set = |k: &str, or: &str| settings[k].as_str().unwrap_or(or).to_string();
    let index = set("index", INDEX);
    let days = i["wait_days"].as_u64().unwrap_or(3);
    let wait = if days > 0 { format!(" --exclude-newer '{days} days'") } else { String::new() };
    let (major, minor) = VERSION.split_once('.').unwrap_or((VERSION, "0"));
    // the list first and whole, then exactly that list. Nothing about this time or place is written into it: the same versions are the same list
    let lock = i["lock"].as_str();
    let make = if lock.is_some() { String::new() } else { format!("uv pip compile -q --no-header --no-annotate --generate-hashes --only-binary :all:{wait} asked.txt -o {LOCK} && \\\n") };
    let command = format!(
        "python3 -c 'import sys; sys.exit(sys.version_info[:2] != ({major}, {minor}))' || {{ echo 'this is not Python {VERSION}'; exit 1; }}
{make}uv pip install -q --require-hashes --only-binary :all: --compile-bytecode --target {FOLDER} -r {LOCK}"
    );
    let env = [
        ("UV_DEFAULT_INDEX", index.as_str()),
        ("UV_NO_CONFIG", "1"),
        ("UV_NO_PROGRESS", "1"),
        ("UV_PYTHON", "python3"),
        ("UV_PYTHON_DOWNLOADS", "never"),
        ("UV_CACHE_DIR", "tmp/uv"),
        // a file with a second name in the cache could not be kept
        ("UV_LINK_MODE", "copy"),
    ];
    let host = |u: &str| u.split('/').nth(2).unwrap_or("").to_string();
    let reach: BTreeSet<String> = [host(&index), set("files_host", FILES)].into();
    let file = lock.map_or_else(|| json!({"name": "asked.txt", "text": packages.join("\n") + "\n"}), |l| json!({"name": LOCK, "text": l}));
    Ok(json!({"packages": packages, "reach": reach, "files": [file], "env": env, "command": ["sh", "-c", command], "results": [LOCK]}))
}

const INDEX: &str = "https://pypi.org/simple";
const FILES: &str = "files.pythonhosted.org";

pub struct RuntimePython;
impl Plugin for RuntimePython {
    fn manifest(&self) -> Manifest {
        let ns = "runtime-python";
        serde_json::from_value(json!({
            "manifest": 2, "id": "@nuah/runtime-python", "publisher": "nuah", "version": "0.2.0", "name": "Python", "namespaces": [ns],
            "description": "Python 3.13 for foreign code, with packages from the Python Package Index",
            "requires": {"extension_points": ["runtimes.runtime@^1"]},
            "provides": [{"extension_point": "runtimes.runtime", "operations": [format!("{ns}.start"), format!("{ns}.fetch"), format!("{ns}.read")], "data": nuah_runtimes::data(ns, "python", "Python", VERSION, FOLDER)}],
            "settings_schema": {"type": "object", "additionalProperties": false, "properties": {
                "index": {"type": "string", "maxLength": 300, "default": INDEX, "title": "Package index", "description": "Where packages are looked up; a mirror of your own is possible", "x-tier": "owner", "x-apply": "live"},
                "files_host": {"type": "string", "maxLength": 253, "default": FILES, "title": "Where its files are", "description": "The address the index sends to for the packages themselves", "x-tier": "owner", "x-apply": "live"}}},
            "operations": nuah_runtimes::operations(ns)
        }))
        .expect("a valid manifest")
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("runtimes.runtime", |_, _| Ok(json!({})));
        b.op("runtime-python.start", |_, i| start(i));
        b.op("runtime-python.fetch", fetch);
        b.op("runtime-python.read", |_, i| {
            let lock = i["files"].as_array().into_iter().flatten().find(|f| f["name"] == LOCK).and_then(|f| f["text"].as_str());
            Ok(nuah_runtimes::came(read(i["well"] == true, i["log"].as_str().unwrap_or(""), lock), lock))
        });
    }
}
