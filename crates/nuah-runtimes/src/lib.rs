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

fn obj(p: Value, r: &[&str]) -> Value {
    json!({"type": "object", "additionalProperties": false, "properties": p, "required": r})
}
/// The two operations a language brings: what they take, what they answer, and the names they have.
pub fn operations(namespace: &str) -> Value {
    let (text, texts) = (json!({"type": "string"}), json!({"type": "array", "items": {"type": "string"}}));
    let file = obj(json!({"name": text, "text": text}), &["name", "text"]);
    json!({
        format!("{namespace}.fetch"): {"kind": "query", "permission": "runtimes.provide", "description": "How these packages are fetched: the command for a closed room, the addresses it needs, and the names in their one right spelling and order",
            "input": obj(json!({"packages": {"type": "array", "maxItems": 50, "items": {"type": "string", "maxLength": 200}}, "wait_days": {"type": "integer", "minimum": 0, "maximum": 365}}), &["packages", "wait_days"]),
            "output": obj(json!({"packages": texts, "reach": texts, "files": {"type": "array", "items": file}, "env": {"type": "array", "items": texts}, "command": texts, "results": texts}), &["packages", "reach", "files", "env", "command", "results"]),
            "reasons": {format!("{namespace}.package"): "This is not the name of a package, with or without a version"}},
        format!("{namespace}.read"): {"kind": "query", "permission": "runtimes.provide", "description": "What came of it: the exact versions, or which package was the problem and why; of a conflict also `with`, the one it does not go with",
            "input": obj(json!({"well": {"type": "boolean"}, "log": text, "files": {"type": "array", "items": file}}), &["well", "log", "files"]),
            "output": obj(json!({"versions": {"type": "object", "additionalProperties": text}, "problem": obj(json!({"kind": {"type": "string", "enum": KINDS}, "package": text, "with": text}), &["kind"])}), &[])}
    })
}
/// What a language says of itself in its `provides` entry.
pub fn data(namespace: &str, id: &str, title: &str, version: &str, folder: &str) -> Value {
    json!({"id": id, "title": title, "version": version, "folder": folder, "fetch": format!("{namespace}.fetch"), "read": format!("{namespace}.read")})
}

pub struct Runtimes;
impl Plugin for Runtimes {
    fn manifest(&self) -> Manifest {
        let (id, title, op) = (json!({"type": "string", "minLength": 1, "maxLength": 20}), json!({"type": "string", "maxLength": 40}), json!({"type": "string", "maxLength": 120}));
        let shown = obj(json!({"id": id, "title": title, "version": title}), &["id", "title", "version"]);
        let none = obj(json!({}), &[]);
        serde_json::from_value(json!({
            "manifest": 2, "id": "@nuah/runtimes", "publisher": "nuah", "version": "0.1.0", "name": "Languages", "namespaces": ["runtimes"],
            "description": "Lists the languages foreign code can be written in; each language is a plugin of its own",
            "defines": {"extension_points": {"runtimes.runtime": {"policy": "many", "version": "1.0.0", "input": none, "output": none,
                "description": "A language; one for each plugin. `folder` is where its packages lie in a room. `fetch` and `read` (queries, with the permission `runtimes.provide`) say how packages are fetched and what came of it, in the shapes of the crate's `operations`",
                "data": obj(json!({"id": id, "title": title, "version": title, "folder": title, "fetch": op, "read": op}), &["id", "title", "version", "folder", "fetch", "read"])}}},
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
