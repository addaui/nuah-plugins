// SPDX-License-Identifier: Apache-2.0
//! `@nuah/runtimes`: which languages foreign code can be written in. Each language is a plugin that fills `runtimes.runtime`; this one only
//! keeps the point and shows the list. It fetches nothing and starts nothing.
use nuah_kernel::*;
use serde_json::{json, Value};

const POINT: &str = "runtimes.runtime";

/// One language as its plugin declares it, for a plugin that requires the point.
pub fn find(tx: &mut Tx, id: &str) -> Result<Option<Value>> {
    Ok(tx.provided(POINT)?.into_iter().map(|p| p["data"].clone()).find(|d| d["id"] == id))
}

/// Why a language's tools fetched nothing.
pub const KINDS: [&str; 5] = ["not_found", "no_ready_build", "too_new", "conflict", "failed"];

/// What a run may hand back: the answer in bytes, the files in bytes together, and how many files.
pub const ANSWER: usize = 1 << 20;
pub const FILES: usize = 20 << 20;
pub const COUNT: usize = 50;
/// The names in a room that are taken by the way code is run. `input.json` holds the input and `files.json` the names of the files, put there
/// by whoever starts the room. `result.json` is what the language's wrapper leaves: `answer`, or `none` when the code has nothing to call, or
/// `problem {kind, says, kept}` (`says` may quote the code, `kept` never does), and `files [{name, size}]`, whose bytes follow each other in
/// `result.bin`.
pub const TAKEN: [&str; 8] = ["input.json", "files.json", "result.json", "result.bin", "out", "tmp", "packages", "node_modules"];
/// The two ways to run code that is kept. Both need something to call; `load` does not call it, and leaves `loaded` in `result.json`.
pub const HOWS: [&str; 2] = ["load", "call"];
/// The environment of a wrapper: the numbers above, and how it is run when that is said.
pub fn env(how: &Value) -> Vec<[String; 2]> {
    let mut all = sizes();
    all.extend(how.as_str().map(|h| ["RUN_HOW".to_string(), h.to_string()]));
    all
}
/// The same numbers for a wrapper.
fn sizes() -> Vec<[String; 2]> {
    [("RUN_ANSWER", ANSWER), ("RUN_FILES", FILES), ("RUN_COUNT", COUNT)].map(|(k, v)| [k.to_string(), v.to_string()]).into()
}
/// What stands between `<mark> /// script` and `<mark> ///` at the top of code, without the marks (PEP 723).
pub fn script(code: &str, mark: &str) -> Option<String> {
    let bare = |l: &str| l.trim_end().strip_prefix(mark).map(|l| l.strip_prefix(' ').unwrap_or(l).to_string());
    let mut lines = code.lines().skip_while(|l| bare(l).as_deref() != Some("/// script")).skip(1);
    let mut inside = vec![];
    loop {
        match bare(lines.next()?)? {
            end if end == "///" => return Some(inside.join("\n")),
            line => inside.push(line),
        }
    }
}

fn obj(p: Value, r: &[&str]) -> Value {
    json!({"type": "object", "additionalProperties": false, "properties": p, "required": r})
}
/// The three operations a language brings: what they take, what they answer, and the names they have.
pub fn operations(namespace: &str) -> Value {
    let (text, texts) = (json!({"type": "string"}), json!({"type": "array", "items": {"type": "string"}}));
    let file = obj(json!({"name": text, "text": text}), &["name", "text"]);
    json!({
        format!("{namespace}.fetch"): {"kind": "query", "permission": "runtimes.provide", "description": "How these packages are fetched: the command for a closed room, the addresses it needs, and the names in their one right spelling and order. With `lock`, the list of an earlier time, exactly what is in it",
            "input": obj(json!({"packages": {"type": "array", "maxItems": 50, "items": {"type": "string", "maxLength": 200}}, "wait_days": {"type": "integer", "minimum": 0, "maximum": 365}, "lock": text}), &["packages", "wait_days"]),
            "output": obj(json!({"packages": texts, "reach": texts, "files": {"type": "array", "items": file}, "env": {"type": "array", "items": texts}, "command": texts, "results": texts}), &["packages", "reach", "files", "env", "command", "results"]),
            "reasons": {format!("{namespace}.package"): "This is not the name of a package, with or without a version"}},
        format!("{namespace}.start"): {"kind": "query", "permission": "runtimes.provide", "description": "How this code is run: with `how`, that there must be something to call (`call`), or that it is only loaded to see whether there is (`load`). The packages it names itself, the files that go into the room with their right names, the command and its environment",
            "input": obj(json!({"code": {"type": "string", "maxLength": ANSWER}, "how": {"type": "string", "enum": HOWS}}), &["code"]),
            "output": obj(json!({"packages": texts, "files": {"type": "array", "items": file}, "env": {"type": "array", "items": texts}, "command": texts}), &["packages", "files", "env", "command"]),
            "reasons": {format!("{namespace}.script"): "The list of packages at the top of the code cannot be read"}},
        format!("{namespace}.read"): {"kind": "query", "permission": "runtimes.provide", "description": "What came of it: the exact versions and `lock`, the list with the hash of every file, or which package was the problem and why; of a conflict also `with`, the one it does not go with",
            "input": obj(json!({"well": {"type": "boolean"}, "log": text, "files": {"type": "array", "items": file}}), &["well", "log", "files"]),
            "output": obj(json!({"versions": {"type": "object", "additionalProperties": text}, "lock": text, "problem": obj(json!({"kind": {"type": "string", "enum": KINDS}, "package": text, "with": text}), &["kind"])}), &[])}
    })
}
/// The answer of `read`: what the language made of it, with the list it left when all went well.
pub fn came(mut what: Value, lock: Option<&str>) -> Value {
    if let Some(l) = lock.filter(|_| what["versions"].is_object()) {
        what["lock"] = json!(l);
    }
    what
}
/// What a language says of itself in its `provides` entry.
pub fn data(namespace: &str, id: &str, title: &str, version: &str, folder: &str) -> Value {
    json!({"id": id, "title": title, "version": version, "folder": folder, "start": format!("{namespace}.start"), "fetch": format!("{namespace}.fetch"), "read": format!("{namespace}.read")})
}

pub struct Runtimes;
impl Plugin for Runtimes {
    fn manifest(&self) -> Manifest {
        let (id, title, op) = (json!({"type": "string", "minLength": 1, "maxLength": 20}), json!({"type": "string", "maxLength": 40}), json!({"type": "string", "maxLength": 120}));
        let shown = obj(json!({"id": id, "title": title, "version": title}), &["id", "title", "version"]);
        let none = obj(json!({}), &[]);
        serde_json::from_value(json!({
            "manifest": 2, "id": "@nuah/runtimes", "publisher": "nuah", "version": "0.2.0", "name": "Languages", "namespaces": ["runtimes"],
            "description": "Lists the languages foreign code can be written in; each language is a plugin of its own",
            "defines": {"extension_points": {"runtimes.runtime": {"policy": "many", "version": "1.0.0", "input": none, "output": none,
                "description": "A language; one for each plugin. `folder` is where its packages lie in a room. `start`, `fetch` and `read` (queries, with the permission `runtimes.provide`) say how code is run, how packages are fetched and what came of it, in the shapes of the crate's `operations`",
                "data": obj(json!({"id": id, "title": title, "version": title, "folder": title, "start": op, "fetch": op, "read": op}), &["id", "title", "version", "folder", "start", "fetch", "read"])}}},
            "requires": {"extension_points": ["runtimes.runtime@^1"]},
            "permissions": {
                "runtimes.see": {"description": "See which languages there are", "default": ["admin", "member"]},
                "runtimes.provide": {"description": "Ask a language how it is done (only plugins that keep packages or run code)", "default": ["plugin:@nuah/package-store", "plugin:@nuah/code-runs"]}},
            "operations": {"runtimes.list": {"kind": "query", "permission": "runtimes.see", "description": "The languages code can be written in, with their versions", "input": none,
                "output": obj(json!({"runtimes": {"type": "array", "items": shown}}), &["runtimes"])}}
        }))
        .expect("a valid manifest")
    }
    fn bind(&self, b: &mut Bindings) {
        b.op("runtimes.list", |tx, _| {
            let all: Vec<Value> = tx.provided(POINT)?.iter().map(|p| &p["data"]).map(|d| json!({"id": d["id"], "title": d["title"], "version": d["version"]})).collect();
            Ok(json!({"runtimes": all}))
        });
    }
}
