// SPDX-License-Identifier: Apache-2.0
//! What the plugin says of itself.
use super::{KEPT, KIND, LANGUAGES};
use nuah_kernel::Manifest;
use serde_json::{json, Value};

pub(crate) fn manifest() -> Manifest {
    let obj = |p: Value, r: &[&str]| json!({"type": "object", "additionalProperties": false, "properties": p, "required": r});
    let languages: Vec<&str> = LANGUAGES.iter().map(|l| l.0).collect();
    let (string, yes) = (json!({"type": "string"}), json!({"type": "boolean"}));
    let id = json!({"type": "string", "minLength": 1, "maxLength": 200});
    let address = json!({"type": "string", "minLength": 1, "maxLength": 2000});
    let key = json!({"type": "string", "minLength": 1, "maxLength": 2000, "x-secret": true});
    let by_id = obj(json!({"id": id}), &["id"]);
    let answer = obj(json!({"account": string, "status": {"type": "string", "enum": ["active", "needs_key", "error"]}, "message": string}), &["account", "status"]);
    let file = obj(json!({"name": string, "type": string, "data": {"type": "string", "description": "In base64"}}), &["name", "type", "data"]);
    let result = obj(json!({"ok": yes, "stdout": string, "stderr": string, "files": {"type": "array", "items": file}, "ms": {"type": "integer", "minimum": 0, "maximum": 9_007_199_254_740_991u64}}), &["ok", "stdout", "stderr", "files", "ms"]);
    let at = obj(json!({"connection": id, "run": id, "result": result}), &["connection", "run"]);
    let whys = json!({
        "remote_code.not_connected": "You have not connected a place that runs code", "remote_code.needs_key": "The place no longer accepts your key", "remote_code.away": "The place cannot be reached",
        "remote_code.not_a_place": "What is at this address does not run code", "remote_code.refused": "The place refused, and says why", "remote_code.no_language": "This language does not run there"});
    let mut on_connect = whys.clone();
    on_connect["remote_code.bad_address"] = json!("It is not an address a key may go to");
    on_connect["remote_code.bad_key"] = json!("The place does not accept this key");
    let asks = |external: &str, retry: &str| json!({"changes": "Nothing here", "external": external, "recovery": "irreversible", "retry": retry, "cancel": "finishes"});

    serde_json::from_value(json!({
        "manifest": 2, "id": "@nuah/remote-code", "publisher": "nuah", "version": "0.1.0", "name": "Code at another place", "namespaces": ["remote_code"],
        "description": "Runs the code of pages at another Nuah instance that runs code, with a key of each person's own",
        "requires": {"capabilities": ["net", "secrets"], "extension_points": ["editor.runner@^1", "connections.kind@^1"]},
        "imports": {"connections": {"plugin": "@nuah/connections", "version": ">=0.1, <1", "operations": ["connections.for", "connections.touch", "connections.check"]}},
        "provides": [
            {"extension_point": "editor.runner", "data": {"languages": languages}},
            {"extension_point": "connections.kind", "operations": ["remote_code.connect", "remote_code.check", "remote_code.disconnect"], "data": {
                "id": KIND, "title": {"en": "Runs code", "ar": "يشغّل الشيفرة"}, "description": {"en": "A place where the code of your pages runs", "ar": "مكان تعمل فيه شيفرة صفحاتك"}, "icon": "code", "abilities": ["code"], "order": 50,
                "fields": [
                    {"key": "address", "title": {"en": "Address", "ar": "العنوان"}, "kind": "text", "required": true, "hint": {"en": "Such as runs.example.com", "ar": "مثل runs.example.com"}},
                    {"key": "key", "title": {"en": "Key", "ar": "المفتاح"}, "kind": "secret", "required": true, "hint": {"en": "Make a key of your own there. It is sent only to this address", "ar": "أنشئ مفتاحًا خاصًا بك هناك. يُرسل إلى هذا العنوان فقط"}}],
                "connect_op": "remote_code.connect", "check_op": "remote_code.check", "disconnect_op": "remote_code.disconnect"}}],
        "browser": {"editor.runner": "index.js"},
        "permissions": {"remote_code.use": {"description": "Connect a place that runs code, and run code there", "default": ["admin", "member"]}},
        "data": {"schema": {"version": 1, "collections": {KEPT: {"type": "object", "x-refs": "complete", "per_subject": true, "required": ["address"], "properties": {"address": string}}}}},
        "operations": {
            "remote_code.run": {"kind": "outbound", "permission": "remote_code.use", "description": "Run code at the place you connected. Answers its result, or after 40 seconds where it is: then ask `remote_code.look`", "reasons": whys,
                "input": obj(json!({"language": {"type": "string", "maxLength": 40}, "source": {"type": "string", "minLength": 1, "maxLength": 1 << 20}}), &["language", "source"]), "output": at,
                "effects": asks("Begins a run there, as you", "unsafe")},
            "remote_code.look": {"kind": "outbound", "permission": "remote_code.use", "description": "Wait for the end of a run you began, at most 40 seconds", "reasons": whys,
                "input": obj(json!({"connection": id, "run": id}), &["connection", "run"]), "output": at, "effects": asks("Asks the place how the run is", "safe")},
            "remote_code.connect": {"kind": "outbound", "permission": "remote_code.use", "description": "Ask a place whether it runs code with this key, and keep both under this id when it does", "reasons": on_connect,
                "input": obj(json!({"id": id, "fields": obj(json!({"address": address, "key": key}), &["address", "key"])}), &["id", "fields"]), "output": answer,
                "effects": {"changes": "Keeps the address, and the key as your secret", "external": "Asks the place for your runs", "recovery": "reversible", "undo": "remote_code.disconnect", "retry": "safe", "cancel": "finishes"}},
            "remote_code.check": {"kind": "outbound", "permission": "remote_code.use", "description": "Ask a kept place again", "reasons": whys, "input": by_id, "output": answer, "effects": asks("Asks the place for your runs", "safe")},
            "remote_code.get": {"kind": "query", "permission": "remote_code.use", "description": "The address of a place you connected", "input": by_id, "output": obj(json!({"address": string}), &["address"])},
            "remote_code.keep": {"kind": "command", "permission": "remote_code.use", "description": "Keep an address and its key under a new id (remote_code.connect calls this once it has asked)", "reasons": on_connect,
                "input": obj(json!({"id": id, "address": address, "key": key}), &["id", "address", "key"]), "output": obj(json!({}), &[]),
                "effects": {"changes": "Keeps the address, and the key as your secret", "recovery": "reversible", "undo": "remote_code.disconnect"}},
            "remote_code.disconnect": {"kind": "command", "permission": "remote_code.use", "description": "Forget an address and its key. The key still works there until it is revoked", "input": by_id, "output": obj(json!({}), &[]),
                "effects": {"changes": "Deletes your address and key here", "recovery": "irreversible"}}
        }
    }))
    .expect("a valid manifest")
}
