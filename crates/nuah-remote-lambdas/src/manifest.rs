// SPDX-License-Identifier: Apache-2.0
//! What the plugin says of itself.
use super::{KIND, KNOWN, PLACES};
use nuah_kernel::Manifest;
use serde_json::{json, Value};

pub(crate) fn manifest() -> Manifest {
    let obj = |p: Value, r: &[&str]| json!({"type": "object", "additionalProperties": false, "properties": p, "required": r});
    let (string, yes) = (json!({"type": "string"}), json!({"type": "boolean"}));
    let int = json!({"type": "integer", "minimum": 0, "maximum": 9_007_199_254_740_991u64});
    let any = json!({"type": ["object", "array", "string", "number", "boolean", "null"], "additionalProperties": true});
    let id = json!({"type": "string", "minLength": 1, "maxLength": 200});
    let words = |n: u32, long: u32| json!({"type": "array", "maxItems": n, "items": {"type": "string", "maxLength": long}});
    let address = json!({"type": "string", "minLength": 1, "maxLength": 2000});
    let key = json!({"type": "string", "minLength": 1, "maxLength": 2000, "x-secret": true});
    let (by_id, none) = (obj(json!({"id": id}), &["id"]), obj(json!({}), &[]));
    let answer = obj(json!({"account": string, "status": {"type": "string", "enum": ["active", "needs_key", "error"]}, "message": string}), &["account", "status"]);
    let one = json!({"name": {"type": "string", "minLength": 1, "maxLength": 200}, "about": {"type": "string", "maxLength": 2000}, "shape": {"type": "object", "additionalProperties": true}, "example": any,
        "reach": words(200, 300), "secrets": words(100, 100), "version": int, "changed": int, "waits": yes});
    let must = ["name", "reach", "secrets", "version", "changed", "waits"];
    let mut listed = one.clone();
    (listed["id"], listed["connection"], listed["title"]) = (id.clone(), id.clone(), string.clone());
    let listed = obj(listed, &[&must[..], &["id", "connection", "title"]].concat());
    let known = obj(json!({"lambdas": {"type": "array", "items": listed}}), &["lambdas"]);
    let at = obj(json!({"connection": id, "run": id}), &["connection", "run"]);
    let wait = json!({"type": "integer", "minimum": 0, "maximum": 40_000, "description": "How long to wait for the end, in milliseconds"});
    let look = obj(json!({"connection": id, "run": id, "wait_ms": wait}), &["connection", "run"]);
    let file = json!({"name": string, "type": string, "size": int, "pieces": int});
    let mut piece = file.clone();
    piece["data"] = json!({"type": "string", "description": "In base64"});
    let run = obj(json!({"connection": id, "run": string, "name": string, "version": int, "first": yes, "state": {"type": "string", "enum": ["waiting", "working", "done", "failed", "stopped", "unknown"]},
        "answer": any, "cut": {"type": "boolean", "description": "The answer was too long; its beginning is here, as text"}, "log": {"type": "string", "description": "The end of what it printed"}, "files": {"type": "array", "description": "What it made. `remote_lambdas.file` fetches one", "items": obj(file.clone(), &["name", "type", "size", "pieces"])}, "place": string, "why": string, "ms": int}), &["connection", "state"]);
    let source = json!({"type": "string", "minLength": 1, "maxLength": 1 << 20});
    let language = json!({"type": "string", "minLength": 1, "maxLength": 20, "description": "python or node"});
    let version = json!({"type": "integer", "minimum": 1, "maximum": 1_000_000_000});
    let (lambda_name, object) = (json!({"type": "string", "minLength": 1, "maxLength": 200}), json!({"type": "object", "additionalProperties": true}));
    let whys = json!({
        "remote_lambdas.none": "There is no such lambda", "remote_lambdas.gone": "It is no longer at its place", "remote_lambdas.wants_more": "It reaches an address or uses a secret that it did not when it was allowed",
        "remote_lambdas.owner_first": "It uses a secret and never worked: its owner tries it first, at its place", "remote_lambdas.not_connected": "You have not connected this place", "remote_lambdas.needs_key": "The place no longer accepts your key",
        "remote_lambdas.too_big": "It is too much to send at once", "remote_lambdas.away": "The place cannot be reached", "remote_lambdas.not_a_place": "What is at this address keeps no lambdas", "remote_lambdas.refused": "The place refused, and says why"});
    let with = |more: Value| -> Value { whys.as_object().into_iter().chain(more.as_object()).flatten().map(|(k, v)| (k.clone(), v.clone())).collect::<serde_json::Map<_, _>>().into() };
    let on_connect = with(json!({"remote_lambdas.bad_address": "It is not an address a key may go to", "remote_lambdas.bad_key": "The place does not accept this key"}));
    let asks = |changes: &str, external: &str, retry: &str| json!({"changes": changes, "external": external, "recovery": "irreversible", "retry": retry, "cancel": "finishes"});
    let told = json!({"to": string, "name": string, "answer": string, "why": string});
    let event = |about: &str| json!({"description": about, "data": obj(told.clone(), &["to", "name"])});
    let field = |n: &str, t: &str| json!({"name": n, "title": t, "path": n});

    serde_json::from_value(json!({
        "manifest": 2, "id": "@nuah/remote-lambdas", "publisher": "nuah", "version": "0.3.0", "name": "Lambdas at another place", "namespaces": ["remote_lambdas"],
        "description": "Calls, reads, tries and keeps code by name at another Nuah instance, with a key of each person's own",
        "requires": {"capabilities": ["net", "secrets", "emit"], "extension_points": ["connections.kind@^1"]},
        "imports": {"connections": {"plugin": "@nuah/connections", "version": ">=0.1, <1", "operations": ["connections.touch", "connections.check"]}},
        "provides": [
            {"extension_point": "connections.kind", "operations": ["remote_lambdas.connect", "remote_lambdas.check", "remote_lambdas.disconnect"], "data": {
                "id": KIND, "title": {"en": "Lambdas", "ar": "دوال"}, "description": {"en": "A place that keeps code of yours, to be called by name", "ar": "مكان يحفظ شيفرتك لتُستدعى باسمها"}, "icon": "square-function", "abilities": ["lambdas"], "order": 51,
                "fields": [
                    {"key": "address", "title": {"en": "Address", "ar": "العنوان"}, "kind": "text", "required": true, "hint": {"en": "Such as lambdas.example.com", "ar": "مثل lambdas.example.com"}},
                    {"key": "key", "title": {"en": "Key", "ar": "المفتاح"}, "kind": "secret", "required": true, "hint": {"en": "Make a key of your own there. It is sent only to this address", "ar": "أنشئ مفتاحًا خاصًا بك هناك. يُرسل إلى هذا العنوان فقط"}}],
                "connect_op": "remote_lambdas.connect", "check_op": "remote_lambdas.check", "disconnect_op": "remote_lambdas.disconnect"}},
            {"extension_point": "actions.action", "optional": true, "operations": ["remote_lambdas.do"], "data": {"actions": [
                {"id": "remote_lambdas.do", "operation": "remote_lambdas.do", "title": "Call a lambda", "description": "Runs code you keep at another place, and waits for its end. No AI is asked. It may call the addresses it reaches now; when it wants more, it stops and you are asked again.", "icon": "square-function", "fields": [
                    {"name": "lambda", "title": "Which one", "type": "choice", "required": true, "choices": {"operation": "remote_lambdas.list", "at": "lambdas", "value": "id", "title": "title"}},
                    {"name": "json", "title": "Its input, as JSON", "type": "long"}]}]}},
            {"extension_point": "triggers.event", "optional": true, "data": {"events": [
                {"id": "remote_lambdas.answered", "kind": "remote_lambdas.answered", "title": "A lambda answered", "icon": "square-function", "to": "to", "fields": [field("name", "Its name"), field("answer", "The answer")]},
                {"id": "remote_lambdas.failed", "kind": "remote_lambdas.failed", "title": "A lambda failed", "icon": "circle-alert", "to": "to", "fields": [field("name", "Its name"), field("why", "Why")]}]}}],
        "events": {"remote_lambdas.answered": event("A lambda that a schedule or a rule called has answered"), "remote_lambdas.failed": event("A lambda that a schedule or a rule called did not end well, or was not called")},
        "permissions": {"remote_lambdas.use": {"description": "Connect a place that keeps your lambdas, call them, and read and change their code", "default": ["admin", "member"]}},
        "data": {"schema": {"version": 1, "collections": {
            PLACES: {"type": "object", "x-refs": "complete", "per_subject": true, "required": ["address"], "properties": {"address": string}},
            KNOWN: {"type": "object", "x-refs": "complete", "per_subject": true, "required": ["connection", "name", "reach", "secrets", "now"], "properties": {
                "connection": {"type": "string", "index": true}, "name": {"type": "string", "index": true}, "about": string, "shape": {"type": "object"}, "example": {}, "reach": {"type": "array", "items": string}, "secrets": {"type": "array", "items": string},
                "version": {"type": "integer"}, "changed": {"type": "integer"}, "waits": yes, "now": yes, "at": {"type": "integer"}}}}}},
        "operations": {
            "remote_lambdas.list": {"kind": "query", "permission": "remote_lambdas.use", "description": "Your lambdas at the places you connected, as they were when last asked. The `id` of one stands for the lambda with the addresses and secrets shown: when it wants more, it gets another", "output": known},
            "remote_lambdas.refresh": {"kind": "outbound", "permission": "remote_lambdas.use", "description": "Ask your places again for their lambdas. One that does not answer is named in `away`, and its list stays", "reasons": whys,
                "output": obj(json!({"away": {"type": "array", "items": obj(json!({"connection": id, "message": string}), &["connection", "message"])}}), &["away"]), "effects": asks("The list of your lambdas here", "Asks the places for your lambdas", "safe")},
            "remote_lambdas.call": {"kind": "outbound", "permission": "remote_lambdas.use", "description": "Call a lambda and wait for its end, at most 40 seconds; while it is `working`, ask `remote_lambdas.look`. When it reaches more than its `id` stands for it is not called. `unknown`: nobody knows whether it ran, and it is not called again", "reasons": whys,
                "input": obj(json!({"lambda": id, "input": any, "wait_ms": wait}), &["lambda"]), "output": run, "effects": asks("Nothing here", "Runs your code there, which may call its addresses", "unsafe")},
            "remote_lambdas.code": {"kind": "outbound", "permission": "remote_lambdas.use", "description": "The code of a lambda with all that belongs to it: of one `version`, or of the newest, which is the one to change", "reasons": with(json!({"remote_lambdas.no_version": "There is no such version", "remote_lambdas.checking": "A new version is being looked at; try again in a moment"})),
                "input": obj(json!({"connection": id, "name": lambda_name, "version": version}), &["connection", "name"]),
                "output": obj(json!({"connection": id, "place": string, "name": string, "about": string, "version": int, "used": {"type": "integer", "minimum": 1, "maximum": 1_000_000_000, "description": "The version a call gets now"}, "state": {"type": "string", "description": "`checking`, `not_tried` or `works`"},
                    "runtime": string, "code": string, "packages": words(200, 300), "reach": words(200, 300), "secrets": words(100, 100), "limits": object, "shape": object, "example": any}), &["connection", "place", "name", "version", "runtime", "code", "secrets"]),
                "effects": asks("Nothing here", "Asks the place for the code", "safe")},
            "remote_lambdas.try": {"kind": "outbound", "permission": "remote_lambdas.use", "description": "Run code at a place once, without keeping it. Its way out is closed: it reaches no address, and gets no secret. Waits for the end at most 40 seconds; while it is `working`, ask `remote_lambdas.look`", "reasons": whys,
                "input": obj(json!({"connection": id, "runtime": language, "code": source, "packages": words(50, 200), "input": any, "limits": object, "wait_ms": wait,
                    "files": {"type": "array", "maxItems": 50, "description": "Put beside the code, about 5 MB together", "items": obj(json!({"name": {"type": "string", "minLength": 1, "maxLength": 200}, "data": {"type": "string", "description": "In base64"}}), &["name", "data"])}}), &["connection", "runtime", "code"]), "output": run,
                "effects": asks("Nothing here", "Runs the code there, which may fetch packages and call no address", "unsafe")},
            "remote_lambdas.file": {"kind": "outbound", "permission": "remote_lambdas.use", "description": "One piece of a file that a run made, counted from 0. The place keeps it for some days", "reasons": whys,
                "input": obj(json!({"connection": id, "run": id, "name": {"type": "string", "minLength": 1, "maxLength": 200}, "index": int}), &["connection", "run", "name"]), "output": obj(piece, &["name", "type", "size", "pieces", "data"]),
                "effects": asks("Nothing here", "Asks the place for the file", "safe")},
            "remote_lambdas.save": {"kind": "outbound", "permission": "remote_lambdas.use", "description": "Keep code at a place: a new lambda, or with `after` the version after that one; then what is not named stays as it was in it. The place looks at it first: `done` means it was kept, `failed` that it was not", "reasons": with(json!({"remote_lambdas.exists": "There is one of this name already", "remote_lambdas.newer": "There is a newer version than the one named in `after`", "remote_lambdas.no_version": "There is no such version"})),
                "input": obj(json!({"connection": id, "name": lambda_name, "about": {"type": "string", "maxLength": 400}, "runtime": language, "code": source, "packages": words(50, 200), "reach": words(100, 260), "secrets": {"type": "array", "maxItems": 20, "description": "Names of secrets kept there", "items": {"type": "string", "maxLength": 40}},
                    "limits": object, "shape": object, "example": any, "after": version, "try": {"type": "boolean", "description": "Call it for real with its example at once, though it reaches addresses"}, "wait_ms": wait}), &["connection", "name", "runtime", "code"]), "output": run,
                "effects": asks("Nothing here", "Keeps a version of your code there, and looks whether it can be loaded", "unsafe")},
            "remote_lambdas.look": {"kind": "outbound", "permission": "remote_lambdas.use", "description": "Wait for the end of a run you began, at most 40 seconds", "reasons": whys, "input": look, "output": run, "effects": asks("Nothing here", "Asks the place how the run is", "safe")},
            "remote_lambdas.stop": {"kind": "outbound", "permission": "remote_lambdas.use", "description": "Stop a run you began", "reasons": whys, "input": at, "output": none, "effects": asks("Nothing here", "Stops the run there", "safe")},
            "remote_lambdas.do": {"kind": "outbound", "permission": "remote_lambdas.use", "description": "Call a lambda, wait until it is over and announce what came of it. It is an error when it did not end well (what a schedule or a rule does)", "reasons": with(json!({"remote_lambdas.not_json": "The input is not JSON", "remote_lambdas.failed": "It did not end well"})),
                "input": obj(json!({"lambda": id, "json": {"type": "string", "maxLength": 1 << 20}}), &["lambda"]), "output": none, "effects": asks("Announces the answer to your rules", "Runs your code there, which may call its addresses", "unsafe")},
            "remote_lambdas.connect": {"kind": "outbound", "permission": "remote_lambdas.use", "description": "Ask a place for its lambdas with this key, and keep both under this id when it answers", "reasons": on_connect,
                "input": obj(json!({"id": id, "fields": obj(json!({"address": address, "key": key}), &["address", "key"])}), &["id", "fields"]), "output": answer,
                "effects": {"changes": "Keeps the address, the list, and the key as your secret", "external": "Asks the place for your lambdas", "recovery": "reversible", "undo": "remote_lambdas.disconnect", "retry": "safe", "cancel": "finishes"}},
            "remote_lambdas.check": {"kind": "outbound", "permission": "remote_lambdas.use", "description": "Ask a kept place again, also for its list", "reasons": whys, "input": by_id, "output": answer, "effects": asks("The list of your lambdas here", "Asks the place for your lambdas", "safe")},
            "remote_lambdas.places": {"kind": "query", "permission": "remote_lambdas.use", "description": "The addresses of the places you connected", "output": obj(json!({"places": {"type": "array", "items": obj(json!({"id": id, "address": string}), &["id", "address"])}}), &["places"])},
            "remote_lambdas.get": {"kind": "query", "permission": "remote_lambdas.use", "description": "What one `id` stands for", "input": by_id, "output": listed, "reasons": {"remote_lambdas.none": "There is no such lambda"}},
            "remote_lambdas.keep": {"kind": "command", "permission": "remote_lambdas.use", "description": "Keep an address and its key under a new id (remote_lambdas.connect calls this once it has asked)", "reasons": on_connect,
                "input": obj(json!({"id": id, "address": address, "key": key}), &["id", "address", "key"]), "output": none,
                "effects": {"changes": "Keeps the address, and the key as your secret", "recovery": "reversible", "undo": "remote_lambdas.disconnect"}},
            "remote_lambdas.note": {"kind": "command", "permission": "remote_lambdas.use", "description": "Write down which lambdas a place has now (used by refresh, connect, check and call)",
                "input": obj(json!({"connection": id, "lambdas": {"type": "array", "maxItems": 1000, "items": obj(one, &must)}, "gone": {"type": "string", "maxLength": 200}, "all": yes}), &["connection", "lambdas"]), "output": none,
                "effects": {"changes": "The list of your lambdas here", "recovery": "irreversible", "retry": "safe"}},
            "remote_lambdas.tell": {"kind": "command", "permission": "remote_lambdas.use", "description": "Announce to your own rules what came of a lambda (used by remote_lambdas.do)",
                "input": obj(json!({"name": string, "ok": yes, "words": string}), &["name", "ok", "words"]), "output": none, "effects": {"changes": "Announces it", "recovery": "irreversible"}},
            "remote_lambdas.disconnect": {"kind": "command", "permission": "remote_lambdas.use", "description": "Forget an address, its key and its lambdas here. The key still works there until it is revoked", "input": by_id, "output": none,
                "effects": {"changes": "Deletes your address, key and list here", "recovery": "irreversible"}}
        }
    }))
    .expect("a valid manifest")
}
