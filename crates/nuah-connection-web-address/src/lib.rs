// SPDX-License-Identifier: Apache-2.0
//! A web address of the person's own as a connection, with a key when it asks for one. The address is asked before anything is kept, and the
//! key goes only to that address and only over https. It offers itself to the list of connections, and works the same without that list.

use nuah_kernel::*;
use serde_json::{json, Value};
use url::Url;

const KEPT: &str = "webaddress.kept";

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

/// The address, if it is one a request may go to.
fn address(given: &str, keyed: bool) -> Result<Url> {
    let bad = |why: &str| Error::invalid("address", why).with_reason("webaddress.bad_address");
    let u = Url::parse(given.trim()).map_err(|_| bad("is not a whole web address"))?;
    if !matches!(u.scheme(), "http" | "https") || u.host_str().is_none() {
        return Err(bad("starts with https:// or http://"));
    }
    if !u.username().is_empty() || u.password().is_some() {
        return Err(bad("holds a name or a password; put the key in its own field"));
    }
    if keyed && u.scheme() != "https" {
        return Err(bad("starts with https:// when there is a key"));
    }
    Ok(u)
}

/// What the person knows it by. What follows a question mark may hold a key, so it is left out.
fn shown(u: &Url) -> String {
    let port = u.port().map(|p| format!(":{p}")).unwrap_or_default();
    format!("{}{port}{}", u.host_str().unwrap_or(""), u.path().trim_end_matches('/'))
}

fn ask(cx: &Outbound, u: &Url, key: Option<&str>) -> Result<u16> {
    let mut req = NetRequest::get(u.as_str());
    if let Some(k) = key {
        req = req.header("authorization", &format!("Bearer {k}"));
    }
    (req.max_bytes, req.timeout_ms) = (1024, 10_000);
    // the network may repeat the address in its words, so they are not passed on
    let got = cx.net()?.fetch(&req).map_err(|_| Error::reason(Category::Unsupported, "webaddress.away", "The address cannot be reached"))?;
    Ok(got.status)
}

pub struct WebAddress;

impl Plugin for WebAddress {
    fn manifest(&self) -> Manifest {
        let id = json!({"type": "string", "minLength": 1, "maxLength": 200});
        let by_id = json!({"type": "object", "required": ["id"], "additionalProperties": false, "properties": {"id": id}});
        let answer = json!({"type": "object", "required": ["account", "status"], "properties": {"account": {"type": "string"}, "status": {"type": "string", "enum": ["active", "needs_key", "error"]}, "message": {"type": "string"}}});
        let reasons = json!({"webaddress.bad_address": "It is not an address a request may go to", "webaddress.bad_key": "The key holds something a request cannot carry", "webaddress.away": "The address cannot be reached", "webaddress.refused": "The address did not accept the request"});
        let done = json!({"type": "object", "required": ["account"], "properties": {"account": {"type": "string"}}});
        serde_json::from_value(json!({
            "id": "@nuah/connection-web-address", "version": "0.1.0", "name": "Web address", "namespaces": ["webaddress"],
            "description": "Connect a web address of your own, with a key when it asks for one. It is checked with a request",
            "requires": {"capabilities": ["net", "secrets"]},
            "provides": [{"extension_point": "connections.kind", "optional": true, "operations": ["webaddress.connect", "webaddress.check", "webaddress.disconnect"], "data": {
                "id": "web-address", "title": {"en": "Web address", "ar": "عنوان ويب"}, "description": {"en": "An address of your own, with a key when it asks for one", "ar": "عنوان خاص بك، مع مفتاح إن طلبه"}, "icon": "globe", "abilities": ["web"], "order": 200,
                "fields": [
                    {"key": "address", "title": {"en": "Address", "ar": "العنوان"}, "kind": "text", "required": true, "hint": {"en": "Starts with https://", "ar": "يبدأ بـ https://"}},
                    {"key": "key", "title": {"en": "Key", "ar": "المفتاح"}, "kind": "secret", "hint": {"en": "Sent as a bearer token, only to this address", "ar": "يُرسل رمزًا حاملًا إلى هذا العنوان فقط"}}],
                "connect_op": "webaddress.connect", "check_op": "webaddress.check", "disconnect_op": "webaddress.disconnect"}}],
            "permissions": {"webaddress.use": {"description": "Connect web addresses of your own", "default": ["admin", "member"]}},
            "data": {"schema": {"version": 1, "collections": {KEPT: {"type": "object", "x-refs": "complete", "per_subject": true, "required": ["address", "keyed"], "properties": {"address": {"type": "string"}, "keyed": {"type": "boolean"}}}}}},
            "operations": {
                "webaddress.connect": {"kind": "outbound", "permission": "webaddress.use", "description": "Ask an address, and keep it with its key under this id when it answers well", "reasons": reasons,
                    "input": {"type": "object", "required": ["id", "fields"], "additionalProperties": false, "properties": {"id": id, "fields": {"type": "object", "required": ["address"], "additionalProperties": false, "properties": {"address": {"type": "string", "maxLength": 2000}, "key": {"type": "string", "maxLength": 2000, "x-secret": true}}}}}, "output": answer},
                "webaddress.check": {"kind": "outbound", "permission": "webaddress.use", "description": "Ask a kept address again", "reasons": reasons, "input": by_id, "output": answer},
                "webaddress.get": {"kind": "query", "permission": "webaddress.use", "description": "An address you kept, and whether it has a key", "input": by_id,
                    "output": {"type": "object", "required": ["address", "keyed"], "properties": {"address": {"type": "string"}, "keyed": {"type": "boolean"}}}},
                "webaddress.keep": {"kind": "command", "permission": "webaddress.use", "description": "Keep an address and its key under a new id (used by webaddress.connect)", "reasons": reasons,
                    "input": {"type": "object", "required": ["id", "address"], "additionalProperties": false, "properties": {"id": id, "address": {"type": "string", "maxLength": 2000}, "key": {"type": "string", "maxLength": 2000, "x-secret": true}}}, "output": done},
                "webaddress.disconnect": {"kind": "command", "permission": "webaddress.use", "description": "Forget an address and its key", "input": by_id, "output": {"type": "object"}}
            }
        }))
        .expect("a valid manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.provide("connections.kind", |_, _| Ok(json!({})));
        b.outbound("webaddress.connect", |cx, i| {
            let f = &i["fields"];
            let key = Some(text(f, "key").trim()).filter(|k| !k.is_empty());
            let u = address(text(f, "address"), key.is_some())?;
            if key.is_some_and(|k| k.chars().any(|c| !c.is_ascii_graphic())) {
                return Err(Error::invalid("key", "holds a space or a sign a request cannot carry").with_reason("webaddress.bad_key"));
            }
            let status = ask(cx, &u, key)?;
            if !(200..300).contains(&status) {
                return Err(Error::reason(Category::Invalid, "webaddress.refused", &format!("The address answered {status}")));
            }
            let mut keep = json!({"id": i["id"], "address": u.as_str()});
            if let Some(k) = key {
                keep["key"] = json!(k);
            }
            cx.call("webaddress.keep", keep)?;
            Ok(json!({"account": shown(&u), "status": "active"}))
        });
        b.outbound("webaddress.check", |cx, i| {
            let kept = cx.call("webaddress.get", json!({"id": i["id"]}))?;
            let keyed = kept["keyed"] == true;
            let u = address(text(&kept, "address"), keyed)?;
            let key = if keyed { cx.secret(text(&i, "id"))? } else { None };
            if keyed && key.is_none() {
                return Ok(json!({"account": shown(&u), "status": "needs_key", "message": "Its key is gone"}));
            }
            Ok(match ask(cx, &u, key.as_deref())? {
                200..=299 => json!({"account": shown(&u), "status": "active"}),
                401 | 403 => json!({"account": shown(&u), "status": "needs_key", "message": "The address no longer accepts the key"}),
                status => json!({"account": shown(&u), "status": "error", "message": format!("The address answered {status}")}),
            })
        });
        b.op("webaddress.get", |tx, i| {
            let d = tx.get(KEPT, text(&i, "id"))?.filter(|d| !d.deleted).ok_or_else(|| Error::not_found("address"))?;
            Ok(json!({"address": d.body["address"], "keyed": d.body["keyed"]}))
        });
        b.op("webaddress.keep", |tx, i| {
            let (id, key) = (text(&i, "id"), text(&i, "key"));
            let u = address(text(&i, "address"), !key.is_empty())?;
            tx.put(KEPT, id, json!({"address": u.as_str(), "keyed": !key.is_empty()}), Expect::Absent)?;
            if !key.is_empty() {
                tx.set_secret(id, key)?;
            }
            Ok(json!({"account": shown(&u)}))
        });
        b.op("webaddress.disconnect", |tx, i| {
            let id = text(&i, "id");
            tx.delete_secret(id)?;
            if !tx.delete(KEPT, id)? {
                return Err(Error::not_found("address"));
            }
            Ok(json!({}))
        });
    }
}
