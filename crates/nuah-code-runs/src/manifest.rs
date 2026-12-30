// SPDX-License-Identifier: Apache-2.0
//! What the plugin says of itself.
use nuah_kernel::Manifest;
use serde_json::{json, Map, Value};

/// What a run may end with when it did not end well (`reason`), apart from the names other plugins give (`packages.not_found`).
const ENDS: &str = "error (the code broke), ended (it ended itself, or a signal did), not_json, too_big, files (what it handed back is not possible), no_main (kept code without something to call), outside (kept code went outside while it was only loaded), limit, stopped, stopping, restarted";

/// What is told when a run ended.
pub(crate) const NEWS: [&str; 13] = ["run", "owner", "state", "reason", "limit", "runtime", "of", "how", "list", "limits", "ms", "times", "memory_mb"];

pub(crate) fn manifest() -> Manifest {
    let obj = |p: Value, r: &[&str]| json!({"type": "object", "additionalProperties": false, "properties": p, "required": r});
    let (text, int, yes) = (json!({"type": "string"}), json!({"type": "integer", "minimum": 0, "maximum": 9_007_199_254_740_991u64}), json!({"type": "boolean"}));
    let id = json!({"type": "string", "minLength": 1, "maxLength": 100});
    let texts = |most: u64, long: u64| json!({"type": "array", "maxItems": most, "items": {"type": "string", "minLength": 1, "maxLength": long}});
    let state = json!({"type": "string", "enum": ["waiting", "working", "done", "failed", "stopped", "unknown"]});
    let any = json!({"type": "object", "additionalProperties": true});
    let json_value = |about: &str| json!({"type": ["object", "array", "string", "number", "boolean", "null"], "additionalProperties": true, "description": about});
    let of_run = obj(json!({"run": id}), &["run"]);
    let none = obj(json!({}), &[]);
    let number = json!({"type": "number", "minimum": 0, "maximum": 9_007_199_254_740_991u64});
    let limits: Map<String, Value> = super::LIMITS.iter().map(|l| (l.0.to_string(), number.clone())).collect();
    let limits_shape: Value = limits.into();
    let versions = json!({"type": "object", "additionalProperties": text});
    let file = json!({"name": text, "type": text, "size": int, "pieces": int});
    let times = obj(json!({"wait": int, "load": int, "run": int, "reply": int}), &["wait", "load", "run", "reply"]);
    let version = json!({"type": "integer", "minimum": 1, "maximum": 1_000_000_000});
    let of = obj(json!({"by": id, "id": id, "name": id, "version": version}), &["by", "id", "name", "version"]);
    let how = json!({"type": "string", "enum": nuah_runtimes::HOWS, "description": "Of kept code: only loaded, or called"});
    let list = json!({"type": "string", "minLength": 64, "maxLength": 64});
    let stamps = json!({"type": "array", "items": {"type": "array", "items": int}, "description": "When the lines in `log` were printed: pairs of the line, counted from 0 over the whole log, and milliseconds since 1970. A line without one came with the line before it, at most a tenth of a second later"});
    let shown = json!({"run": id, "state": state, "runtime": text, "started": int, "until": int, "through": text, "code_hash": text, "limits": any, "reach": {"type": "array", "items": text},
        "versions": versions, "limit": text, "reason": {"type": "string", "description": ENDS}, "why": text, "code": int, "answer": json_value("What the code answered"), "none": yes, "log": text, "stamps": stamps, "since": {"type": "integer", "minimum": 0, "maximum": 9_007_199_254_740_991u64, "description": "When its turn came, in milliseconds since 1970"}, "cut": yes,
        "files": {"type": "array", "items": obj(file.clone(), &["name", "type", "size", "pieces"])}, "ms": int, "times": times, "memory_mb": int, "place": int, "next": int, "of": of, "how": how, "list": list, "owner": text,
        "secrets": {"type": "array", "description": "Which secrets it used, where and how often; `refused` says why the gate did not let that through", "items": obj(json!({"name": text, "address": text, "times": int, "refused": text}), &["name", "address", "times"])}});
    let kind = json!({"type": "string", "enum": ["run", "kept"]});
    let mut count = json!({"hour": int, "kind": kind});
    for k in ["done", "failed", "stopped", "measured", "load", "run", "reply", "memory_mb"] {
        count[k] = int.clone();
    }
    let count = obj(count, &["hour", "kind", "done", "failed", "stopped", "measured", "load", "run", "reply", "memory_mb"]);
    let mut in_list = Map::new();
    for k in ["run", "state", "runtime", "started", "through", "limit", "limits", "why", "versions", "ms", "times", "memory_mb", "until", "of", "how"] {
        in_list.insert(k.into(), shown[k].clone());
    }
    let news: Map<String, Value> = NEWS.iter().map(|k| (k.to_string(), shown[k].clone())).collect();
    let began = json!({"run": shown["run"], "owner": shown["owner"], "of": shown["of"], "how": shown["how"]});
    let mut shown = shown;
    shown.as_object_mut().map(|o| o.remove("owner"));
    let mut piece = file;
    piece["data"] = json!({"type": "string", "description": "In base64"});

    let mut settings = Map::new();
    let setting = |least: u64, most: u64, or: u64, title: String, about: &str| json!({"type": "integer", "minimum": least, "maximum": most, "default": or, "title": title, "description": about, "x-tier": "owner", "x-apply": "live"});
    settings.insert("keep_days".into(), setting(1, 3650, 7, "Days a run is kept".into(), "Its answer, files and log. Then they are deleted"));
    settings.insert("count_days".into(), setting(31, 3650, 365, "Days the numbers are kept".into(), "How many runs there were and how long they took. Never what they did"));
    for (name, normal, most, what) in super::LIMITS {
        settings.insert(format!("normal_{name}"), setting(1, 1 << 30, normal, format!("A run gets: {what}"), "When it asks for nothing else"));
        settings.insert(format!("most_{name}"), setting(1, 1 << 30, most, format!("A run may ask for: {what}"), "The most one run can have"));
    }

    let why: Map<String, Value> = [
        ("limit", "A limit is 0 or above the highest; `params` names it"),
        ("no_runtime", "There is no such language here"),
        ("script", "The list of packages at the top of the code cannot be read"),
        ("package", "Something named is not a package"),
        ("no_news", "This plugin may not tell of the end of a run here, and the caller needs that"),
        ("file_name", "A file has a name that is not possible, or it is there twice"),
        ("file", "A file has neither an id nor content"),
        ("no_file", "There is no such file"),
        ("files_too_big", "The files are too big together"),
        ("full", "Too many runs wait already; try again later"),
        ("stopping", "The service is stopping; try again in a moment"),
    ]
    .map(|(k, v)| (format!("code_runs.{k}"), json!(v)))
    .into_iter()
    .collect();
    let effects = |changes: &str, external: &str, retry: &str| json!({"changes": changes, "external": external, "recovery": "irreversible", "retry": retry, "cancel": "finishes"});
    let inner = |kind: &str, about: &str, input: &Value, output: &Value| {
        let mut op = json!({"kind": kind, "permission": "code_runs.write", "description": about, "input": input, "output": output});
        if kind != "query" {
            op["effects"] = json!({"changes": "What this plugin keeps about a run", "recovery": "irreversible", "retry": "safe"});
        }
        op
    };
    let mut work = inner("outbound", "Work on a run until it ends (only this plugin)", &of_run, &none);
    work["effects"] = effects("Runs the code once", "Starts a room, fetches packages, and lets the code reach the addresses it named", "unsafe");
    let mut tidy = inner("outbound", "End what an earlier start left behind, and delete runs that were kept long enough. It also happens every hour", &none, &obj(json!({"lost": int, "expired": int}), &["lost", "expired"]));
    tidy["effects"] = effects("Deletes old runs, and rooms nobody works in", "Asks the program that starts rooms", "safe");
    tidy["permission"] = json!("code_runs.clear");

    serde_json::from_value(json!({
        "manifest": 2, "id": "@nuah/code-runs", "publisher": "nuah", "version": "0.6.0", "name": "Code runs", "namespaces": ["code_runs"],
        "description": "Runs code once behind a wall: code in, answer, files and log out. The code is deleted, the rest is kept for some days",
        "requires": {"capabilities": ["call:runtimes.runtime", "serve", "emit"], "optional": ["emit"], "extension_points": ["runtimes.runtime@^1"]},
        "imports": {
            "walls": {"plugin": "@nuah/walls", "version": ">=0.1.0, <1.0.0", "operations": ["walls.start", "walls.follow", "walls.stop", "walls.collect", "walls.remove", "walls.rooms"]},
            "egress": {"plugin": "@nuah/egress", "version": ">=0.1.0, <1.0.0", "operations": ["egress.open", "egress.close"]},
            "went": {"plugin": "@nuah/egress", "version": ">=0.2.0, <1.0.0", "operations": ["egress.seen"], "optional": true},
            "packages": {"plugin": "@nuah/package-store", "version": ">=0.2.0, <1.0.0", "operations": ["packages.ready"]},
            "line": {"plugin": "@nuah/run-limits", "version": ">=0.1.0, <1.0.0", "operations": ["limits.take", "limits.give_back"]},
            "files": {"plugin": "@nuah/files", "version": ">=0.1.0, <1.0.0", "operations": ["files.read"], "optional": true}},
        "settings_schema": obj(settings.into(), &[]),
        "permissions": {
            "code_runs.use": {"description": "Run code, and see, stop and remove your own runs", "default": ["admin", "member"]},
            "code_runs.begin": {"description": "Have code run for a person (only plugins that keep code, and have checked whose it is)", "default": ["plugin:@nuah/lambdas"]},
            "code_runs.clear": {"description": "Delete runs that were kept long enough", "default": ["admin", "plugin:@nuah/code-runs"]},
            "code_runs.write": {"description": "Write down what becomes of a run (only this plugin)", "default": ["plugin:@nuah/code-runs"]}},
        "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/code-runs.json")).expect("the schema file is JSON")},
        "events": {"code_runs.began": {"description": "Code that a plugin keeps began to run", "data": obj(began, &["run", "owner", "of", "how"])},
            "code_runs.ended": {"description": "A run ended: how, how long and with how much memory; never what it answered or printed. Of kept code also whose code it was", "data": obj(news.into(), &["run", "owner", "state"])}},
        "operations": {
            "code_runs.start": {"kind": "outbound", "permission": "code_runs.use", "description": "Run code once. Python: `def main(input, files)`; TypeScript: `export default (input, files) =>`; without either, what it prints is the answer. It reaches only the addresses in `reach`. Answers the run at once; `code_runs.look` follows it",
                "input": obj(json!({"runtime": {"type": "string", "minLength": 1, "maxLength": 20, "description": "python or node"}, "code": {"type": "string", "minLength": 1, "maxLength": nuah_runtimes::ANSWER},
                    "packages": texts(50, 200), "input": json_value("Handed to the code as it is"), "reach": texts(100, 260), "limits": obj(limits_shape.clone(), &[]),
                    "files": {"type": "array", "maxItems": 50, "description": "Put beside the code. `file` is the id of a file of yours, `data` its content in base64", "items": obj(json!({"name": {"type": "string", "minLength": 1, "maxLength": 200}, "file": id, "data": text}), &["name"])}}), &["runtime", "code"]),
                "output": of_run, "effects": {"changes": "Begins a run", "external": "Fetches packages and starts the code, which may call the addresses named", "recovery": "irreversible", "retry": "unsafe", "cancel": "finishes"}, "reasons": why},
            "code_runs.begin": {"kind": "outbound", "permission": "code_runs.begin", "description": "Run code that a plugin keeps, for the person `who` whose code it is. `load` only looks whether it can be loaded and has something to call, with the way out closed; `call` calls it. `list` brings exactly the packages of an earlier run. `env` is there for the code, and `ticket` is that of secrets lent to the gate for it. Its end is told as `code_runs.ended`",
                "input": obj(json!({"who": id, "through": text, "of": obj(json!({"id": id, "name": id, "version": version}), &["id", "name", "version"]), "how": how, "runtime": {"type": "string", "minLength": 1, "maxLength": 20}, "code": {"type": "string", "minLength": 1, "maxLength": nuah_runtimes::ANSWER},
                    "packages": texts(50, 200), "list": list, "input": json_value("Handed to the code as it is"), "reach": texts(100, 260), "limits": obj(limits_shape.clone(), &[]),
                    "ticket": {"type": "string", "maxLength": 100}, "env": {"type": "array", "maxItems": 20, "items": {"type": "array", "minItems": 2, "maxItems": 2, "items": text}}}), &["who", "of", "how", "runtime", "code"]),
                "output": of_run, "effects": {"changes": "Begins a run", "external": "Fetches packages and starts the code, which may call the addresses named", "recovery": "irreversible", "retry": "unsafe", "cancel": "finishes"}, "reasons": why},
            "code_runs.look": {"kind": "outbound", "permission": "code_runs.use", "description": "Where a run is: its state, what it printed after `from` and when, and at the end its answer and files. Waits for news at most `wait_ms`. Shortly after the end `why` tells more than is kept",
                "input": obj(json!({"run": id, "from": int, "wait_ms": {"type": "integer", "minimum": 0, "maximum": 50000}}), &["run"]), "output": obj(shown.clone(), &["run", "state", "log", "next", "cut"]), "effects": effects("Nothing", "Nothing", "safe")},
            "code_runs.stop": {"kind": "outbound", "permission": "code_runs.use", "description": "Stop a run, whether it waits, fetches packages or runs. One that ended stays as it is", "input": of_run, "output": obj(json!({"state": state}), &["state"]), "effects": effects("Ends the run", "Ends the programs of its room", "safe")},
            "code_runs.get": {"kind": "query", "permission": "code_runs.use", "description": "What is kept about a run", "input": of_run, "output": obj(shown.clone(), &["run", "state"])},
            "code_runs.list": {"kind": "query", "permission": "code_runs.use", "description": "Your runs, newest first, with where the time went (`times`) and the most memory they used. `kind`: only code sent for once (`run`), or only code that a plugin keeps (`kept`); `of`: only one piece of kept code, by its id. `more` says that there are older ones",
                "input": obj(json!({"kind": kind, "of": id, "limit": {"type": "integer", "minimum": 1, "maximum": 1000, "description": "200 when it is not said"}}), &[]), "output": obj(json!({"runs": {"type": "array", "items": obj(in_list.into(), &["run", "state", "started"])}, "more": yes}), &["runs", "more"])},
            "code_runs.stats": {"kind": "query", "permission": "code_runs.use", "description": "Your numbers of the last days, one line for each hour and kind: how many runs ended and how, and where their time went, added up (`measured` says over how many). They stay when a run is deleted",
                "input": obj(json!({"days": {"type": "integer", "minimum": 1, "maximum": 31}}), &[]), "output": obj(json!({"from": int, "counts": {"type": "array", "items": count}}), &["from", "counts"])},
            "code_runs.settle": inner("command", "Bring what an earlier version wrote up to date, and delete numbers that were kept long enough", &none, &obj(json!({"more": yes}), &["more"])),
            "code_runs.file": {"kind": "query", "permission": "code_runs.use", "description": "One piece of a file a run handed back, counted from 0", "input": obj(json!({"run": id, "name": {"type": "string", "minLength": 1, "maxLength": 200}, "index": int}), &["run", "name"]), "output": obj(piece, &["name", "type", "size", "pieces", "data"])},
            "code_runs.remove": {"kind": "command", "permission": "code_runs.use", "description": "Delete a run that ended, with its answer, files and log", "input": of_run, "output": none, "effects": {"changes": "Deletes the run", "recovery": "irreversible", "retry": "safe"}, "reasons": {"code_runs.working": "It still goes on"}},
            "code_runs.work": work,
            "code_runs.tidy": tidy,
            "code_runs.runtime": inner("query", "The language of this name", &obj(json!({"id": id}), &["id"]), &any),
            "code_runs.old": inner("query", "Runs nobody works on any more, and those kept long enough", &none, &obj(json!({"lost": {"type": "array", "items": text}, "expired": {"type": "array", "items": text}}), &["lost", "expired"])),
            "code_runs.note": inner("command", "Write down a run, or what became of it. One that ended is not changed", &obj(json!({"run": id, "set": any, "new": yes}), &["run", "set"]), &none),
            "code_runs.piece": inner("command", "Keep a piece of a file", &obj(json!({"run": id, "file": int, "index": int, "data": text}), &["run", "file", "index", "data"]), &none),
            "code_runs.lose": inner("command", "Say of a run that nobody knows what became of it", &of_run, &none),
            "code_runs.drop": inner("command", "Delete a run that was kept long enough", &of_run, &none)
        }
    }))
    .expect("a valid manifest")
}
