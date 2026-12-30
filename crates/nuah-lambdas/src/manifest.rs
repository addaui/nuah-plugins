// SPDX-License-Identifier: Apache-2.0
//! What the plugin says of itself.
use nuah_kernel::Manifest;
use serde_json::{json, Map, Value};

pub(crate) fn manifest() -> Manifest {
    let obj = |p: Value, r: &[&str]| json!({"type": "object", "additionalProperties": false, "properties": p, "required": r});
    let (text, int, yes) = (json!({"type": "string"}), json!({"type": "integer", "minimum": 0, "maximum": 9_007_199_254_740_991u64}), json!({"type": "boolean"}));
    let id = json!({"type": "string", "minLength": 1, "maxLength": 100});
    let name = json!({"type": "string", "minLength": 1, "maxLength": super::NAME, "description": "Small letters, digits, - and _"});
    let version = json!({"type": "integer", "minimum": 1, "maximum": 1_000_000_000});
    let texts = |most: u64, long: u64| json!({"type": "array", "maxItems": most, "items": {"type": "string", "minLength": 1, "maxLength": long}});
    let state = json!({"type": "string", "enum": ["checking", "not_tried", "works"], "description": "`checking`: it is looked at now. `not_tried`: it can be loaded, and it has never worked for real. `works`: a call of it has worked"});
    let any = json!({"type": "object", "additionalProperties": true});
    let value = |about: &str| json!({"type": ["object", "array", "string", "number", "boolean", "null"], "additionalProperties": true, "description": about});
    let none = obj(json!({}), &[]);
    let of_name = obj(json!({"name": name}), &["name"]);
    let code = json!({"type": "string", "minLength": 1, "maxLength": super::CODE});
    let kept = json!({"runtime": {"type": "string", "minLength": 1, "maxLength": 20, "description": "python or node"}, "packages": texts(50, 200), "reach": texts(100, 260),
        "limits": {"type": "object", "additionalProperties": {"type": "number"}, "description": "As a run takes them"},
        "shape": {"type": "object", "additionalProperties": true, "description": "A JSON Schema of its input. Without one it is made from the example"}, "example": value("An input that shows how it is used")});
    let used = obj(json!({"used": version, "locked": version}), &[]);
    let newer = obj(json!({"version": version, "state": state, "secrets": texts(20, 40)}), &["version", "state"]);
    let secrets = json!({"type": "array", "items": obj(json!({"name": text, "address": text, "env": {"type": "string", "description": "Where the code finds the word that stands in for it"}}), &["name", "address", "env"])});
    let shown = json!({"id": id, "name": name, "about": text, "runtime": text, "version": version, "state": state, "reach": texts(100, 260), "newest": version, "used": version, "locked": version, "newer": newer, "secrets": texts(20, 40), "last": any, "changed": int});
    let always = ["id", "name", "runtime", "version", "state", "reach", "newest", "changed"];
    let usual = obj(json!({"ms": int, "memory_mb": int}), &["ms", "memory_mb"]);
    let in_versions = obj(json!({"version": version, "state": state, "runtime": text, "reach": texts(100, 260), "made": int, "through": text, "run": id, "secrets": secrets, "usual": usual}), &["version", "state", "runtime", "reach", "made"]);
    let mut whole = shown.clone();
    for (k, v) in kept.as_object().into_iter().flatten() {
        whole[k] = v.clone();
    }
    (whole["code"], whole["list"], whole["versions"], whole["run"]) = (code.clone(), text.clone(), json!({"type": "array", "items": in_versions}), id.clone());

    whole["secrets"] = secrets.clone();

    let mut save = kept.clone();
    (save["name"], save["code"], save["about"]) = (name.clone(), code, json!({"type": "string", "maxLength": 400, "description": "What it does and when to use it. Without it the words of the last version stay"}));
    save["try"] = json!({"type": "boolean", "description": "Call it for real with its example now, though it reaches addresses. Only when that costs nothing and changes nothing there"});
    save["secrets"] = json!({"type": "array", "maxItems": 20, "items": {"type": "string", "minLength": 1, "maxLength": 40}, "description": "Names of your secrets that it uses, like `weather`. The code finds a stand-in in the environment (`WEATHER_KEY`) and uses it as the key: the gate puts the real one in, only at the address of that secret, which is reached without naming it in `reach`. The owner calls such a version first, on the page"});
    save["new"] = json!({"type": "boolean", "description": "Refuse when there is one of this name already"});
    save["after"] = json!({"type": "integer", "minimum": 1, "maximum": 1_000_000_000, "description": "The version this one was made from. Refused when a newer one is there"});
    let mut keep = save.clone();
    (keep["who"], keep["through"], keep["secrets"]) = (id.clone(), text.clone(), secrets);

    let reasons = |all: &[(&str, &str)]| -> Map<String, Value> { all.iter().map(|(k, v)| (format!("lambdas.{k}"), json!(v))).collect() };
    let (missing, no_version) = (("none", "There is no such lambda"), ("no_version", "There is no such version"));
    let effects = |changes: &str, external: &str, retry: &str| json!({"changes": changes, "external": external, "recovery": "irreversible", "retry": retry, "cancel": "finishes"});
    let inner = |about: &str, input: Value, output: Value| json!({"kind": "command", "permission": "lambdas.write", "description": about, "input": input, "output": output,
        "effects": {"changes": "What this plugin keeps about a lambda", "recovery": "irreversible", "retry": "safe"}});
    let one = obj(json!({"id": id, "version": version}), &["id", "version"]);
    let mut keeping = inner("Keep a new version, to be looked at", obj(keep, &["who", "name", "runtime", "code"]), one.clone());
    keeping["reasons"] = reasons(&[("exists", "There is one of this name already"), ("newer", "There is a newer version than the one named in `after`"), ("full", "This person keeps too many")]).into();

    serde_json::from_value(json!({
        "manifest": 2, "id": super::ME, "publisher": "nuah", "version": "0.3.0", "name": "Lambdas", "namespaces": ["lambdas"],
        "description": "Keeps code that is needed again: saved once, called by name, with versions and a lock. Another plugin runs it",
        "requires": {"capabilities": ["serve"], "extension_points": ["packages.needed@^1"]},
        "provides": [{"extension_point": "packages.needed"}],
        "imports": {"runs": {"plugin": "@nuah/code-runs", "version": ">=0.6.0, <1.0.0", "operations": ["code_runs.begin"], "events": ["code_runs.ended"]},
            "secrets": {"plugin": "@nuah/service-secrets", "version": ">=0.1.0, <1.0.0", "operations": ["service_secrets.known", "service_secrets.lend"], "optional": true}},
        "listeners": [{"id": "lambdas.hear", "from": "runs", "on": ["code_runs.ended"], "handler": "lambdas.hear"}],
        "permissions": {
            "lambdas.use": {"description": "Keep code by a name, and call, lock and remove what is your own", "default": ["admin", "member"]},
            "lambdas.write": {"description": "Write down what becomes of a lambda (only this plugin)", "default": [format!("plugin:{}", super::ME)]}},
        "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/lambdas.json")).expect("the schema file is JSON")},
        "operations": {
            "lambdas.save": {"kind": "outbound", "permission": "lambdas.use", "description": "Keep code by a name; one that is there already gets a new version. Python: `def main(input)`; TypeScript: `export default (input) =>`. It is looked at first, and not kept when it does not work: without addresses in `reach` it is called with its example, with addresses it is only loaded. `run` tells what came of it. A version is used by itself once it has worked, unless another one is locked",
                "input": obj(save, &["name", "runtime", "code"]), "output": obj(json!({"id": id, "version": version, "run": id}), &["id", "version", "run"]),
                "effects": effects("Keeps the code, and begins the run that looks at it", "Fetches packages and starts the code; it may call its addresses only when `try` says so", "unsafe"),
                "reasons": reasons(&[("name", "The name is not possible"), ("shape", "The shape has a rule that cannot be checked"), ("example", "The example is missing or does not fit the shape"), ("exists", "There is one of this name already"), ("newer", "There is a newer version than the one named in `after`; `params.newest` is it"), ("full", "You keep too many"), ("no_secret", "There is no such secret")])},
            "lambdas.call": {"kind": "outbound", "permission": "lambdas.use", "description": "Call a lambda by its name. Without `version` it is the locked one, or the newest that has worked; when none ever has, the newest, and `first` says that this is the first time for real. `run` tells its answer",
                "input": obj(json!({"name": name, "version": version, "input": value("As its shape says")}), &["name"]), "output": obj(json!({"run": id, "version": version, "first": yes}), &["run", "version", "first"]),
                "effects": effects("Begins a run", "Starts the code, which may call its addresses", "unsafe"),
                "reasons": reasons(&[missing, no_version, ("input", "The input does not have the shape it needs; `params` has the shape"), ("checking", "It is still looked at; try again in a moment"), ("owner_first", "This version uses a secret and has not worked yet: its owner tries it first, on the page"), ("no_secret", "A secret it uses is gone, or is for another address now")])},
            "lambdas.list": {"kind": "query", "permission": "lambdas.use", "description": "Your lambdas, last changed first. `version` is the one a call gets, `newer` a newer one that waits, `last` how the last call ended", "input": none, "output": obj(json!({"lambdas": {"type": "array", "items": obj(shown, &always)}}), &["lambdas"])},
            "lambdas.get": {"kind": "query", "permission": "lambdas.use", "description": "All about a lambda: its versions, and the code, shape and example of one of them, or of the one a call gets", "input": obj(json!({"name": name, "version": version}), &["name"]),
                "output": obj(whole, &[&always[..], &["code", "versions"]].concat()), "reasons": reasons(&[missing, no_version])},
            "lambdas.lock": {"kind": "command", "permission": "lambdas.use", "description": "Stay at this version, whatever comes; without `version`, open the lock again", "input": obj(json!({"name": name, "version": version}), &["name"]), "output": used,
                "effects": {"changes": "Which version is used", "undo": "lambdas.lock", "recovery": "reversible", "retry": "safe"}, "reasons": reasons(&[missing, no_version, ("never_worked", "This version has never worked; try it first")])},
            "lambdas.remove": {"kind": "command", "permission": "lambdas.use", "description": "Remove a lambda with all its versions. Its runs stay as long as runs do", "input": of_name, "output": none,
                "effects": {"changes": "Deletes the code and its versions", "recovery": "irreversible", "retry": "safe"}, "reasons": reasons(&[missing])},
            "lambdas.keep": keeping,
            "lambdas.begun": inner("Write down which run looks at a version", obj(json!({"id": id, "version": version, "run": id}), &["id", "version", "run"]), none.clone()),
            "lambdas.undo": inner("Remove a version nothing was begun with", one, none.clone()),
            "lambdas.tidy": inner("Remove versions that were left before anything was begun with them", none.clone(), none.clone())
        }
    }))
    .expect("a valid manifest")
}
