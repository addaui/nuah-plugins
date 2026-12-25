// SPDX-License-Identifier: Apache-2.0
//! `@nuah/pictures-vendor`: a maker for any service in the common format (`POST /images/generations` and `/images/edits`), with the address,
//! the key and the models an administrator gave. The key is the administrator's, so only the plugin behind `pictures.maker` may call.
use super::*;
use url::Url;

const MAKE_MS: u64 = 180_000;
const FETCH_MS: u64 = 60_000;

/// What an administrator may say a model offers, and what the common format calls it.
const OPTIONS: [(&str, &str); 7] =
    [("shape", "aspect_ratio"), ("resolution", "resolution"), ("quality", "quality"), ("background", "background"), ("format", "output_format"), ("compression", "output_compression"), ("seed", "seed")];

/// `allow_http` exists for tests that talk to a server on this machine; it is not a setting.
#[derive(Default)]
pub struct PicturesVendor {
    pub allow_http: bool,
}

type Origin = (String, Option<u16>);

fn origin(u: &Url) -> Option<Origin> {
    (u.username().is_empty() && u.password().is_none()).then(|| Some((u.host_str()?.to_string(), u.port_or_known_default())))?
}

fn secure(u: &Url, http: bool) -> bool {
    u.scheme() == "https" || http && u.scheme() == "http"
}

/// The service as it is set up; none while something is missing or the key would travel in the open.
fn service(settings: &Value, http: bool) -> Option<Url> {
    let u = Url::parse(text(settings, "address").trim()).ok().filter(|u| secure(u, http))?;
    origin(&u).map(|_| u)
}

/// The host an administrator wrote, with its port when it is an unusual one.
fn named(host: &str) -> Option<Origin> {
    Url::parse(&format!("https://{host}")).ok().as_ref().and_then(origin)
}

/// The key, empty when there is none. It stands behind the host it was given for and goes to no other: whoever changes the address cannot
/// read the key, and must not be able to have it sent to himself. None when it is for another host, or for none that is named.
fn key_for<'a>(settings: &'a Value, base: &Url) -> Option<&'a str> {
    let said = text(settings, "key").trim();
    if said.is_empty() {
        return Some("");
    }
    let (host, key) = said.split_once(char::is_whitespace)?;
    (named(host)? == origin(base)?).then_some(key.trim())
}

fn fail(category: Category, reason: &str, message: &str, was: Value) -> Error {
    charged(Error::reason(category, &format!("pictures-vendor.{reason}"), message), was)
}

/// The body of an edit: the fields, then each picture as a file.
fn form(fields: &[(&str, String)], from: &Value, mask: &Value, mark: &str) -> Vec<u8> {
    let mut b = vec![];
    for (k, v) in fields {
        b.extend(format!("--{mark}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n").bytes());
    }
    let pictures = from.as_array().into_iter().flatten().map(|p| ("image[]", p)).chain(mask.is_object().then_some(("mask", mask)));
    for (n, (field, p)) in pictures.enumerate() {
        let mime = text(p, "mime");
        let kind = mime.rsplit('/').next().unwrap_or("png");
        b.extend(format!("--{mark}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"{n}.{kind}\"\r\nContent-Type: {mime}\r\n\r\n").bytes());
        b.extend(decode(text(p, "data")).unwrap_or_default());
        b.extend(b"\r\n");
    }
    b.extend(format!("--{mark}--\r\n").bytes());
    b
}

/// The picture behind a link of the answer. The link is not trusted: only the service itself and the hosts the administrator named, also at
/// the end of a redirect. The key never goes along.
fn fetch(cx: &Outbound, link: &str, hosts: &[Origin], http: bool) -> std::result::Result<Vec<u8>, (&'static str, &'static str)> {
    const ELSEWHERE: (&str, &str) = ("pictures-vendor.other_host", "the picture is not at the service itself");
    const LOST: (&str, &str) = ("pictures-vendor.not_fetched", "the picture could not be fetched");
    let ours = |u: &Url| secure(u, http) && origin(u).is_some_and(|o| hosts.contains(&o));
    let u = Url::parse(link).ok().filter(ours).ok_or(ELSEWHERE)?;
    let mut req = NetRequest::get(u.as_str());
    req.timeout_ms = FETCH_MS;
    req.max_bytes = MAX_PICTURE;
    let r = cx.net().and_then(|n| n.fetch(&req)).map_err(|_| LOST)?;
    if !Url::parse(&r.url).is_ok_and(|u| ours(&u)) {
        return Err(ELSEWHERE);
    }
    if !(200..300).contains(&r.status) {
        return Err(LOST);
    }
    if r.truncated {
        return Err(("pictures.too_big", "the picture is larger than 25 MB"));
    }
    Ok(r.body)
}

fn make(cx: &Outbound, i: &Value, http: bool) -> Result<Value> {
    let s = cx.settings();
    let base = service(&s, http).ok_or_else(|| fail(Category::Invalid, "not_set_up", "an administrator has not set this up yet", json!(false)))?;
    let key = key_for(&s, &base).ok_or_else(|| fail(Category::Invalid, "key_elsewhere", "the key was not given for this address; an administrator gives it again", json!(false)))?;
    let (size, count) = (i["size"].as_str(), i["count"].as_u64().unwrap_or(1));
    let chosen: Vec<(&str, &Value)> = OPTIONS.iter().filter(|(name, _)| !i["options"][*name].is_null()).map(|(name, field)| (*field, &i["options"][*name])).collect();
    let editing = i["from"].as_array().is_some_and(|f| !f.is_empty());
    let mut req = NetRequest::get(&format!("{}/images/{}", base.as_str().trim_end_matches('/'), if editing { "edits" } else { "generations" }));
    req.method = "POST".into();
    if editing {
        let mark = format!("nuah-{}", cx.new_id());
        let mut fields = vec![("model", text(i, "model").to_string()), ("prompt", text(i, "prompt").to_string()), ("n", count.to_string())];
        fields.extend(size.map(|s| ("size", s.to_string())));
        fields.extend(chosen.iter().map(|(k, v)| (*k, v.as_str().map_or_else(|| v.to_string(), String::from))));
        req.body = Some(form(&fields, &i["from"], &i["mask"], &mark));
        req = req.header("content-type", &format!("multipart/form-data; boundary={mark}"));
    } else {
        let mut body = json!({"model": i["model"], "prompt": i["prompt"], "n": count});
        if let Some(s) = size {
            body["size"] = json!(s);
        }
        for (k, v) in &chosen {
            body[*k] = (*v).clone();
        }
        req.body = Some(body.to_string().into_bytes());
        req = req.header("content-type", "application/json");
    }
    if !key.is_empty() {
        req = req.header("authorization", &format!("Bearer {key}"));
    }
    // neither the words nor the key go on to wherever it points
    req.follow = false;
    req.timeout_ms = MAKE_MS;
    req.max_bytes = 64 << 20;
    let unknown = || fail(Category::Internal, "unknown", "the service did not say what became of it, so it may have been paid for", json!("unknown"));
    let r = cx.net().map_err(|e| charged(e, json!(false)))?.fetch(&req).map_err(|e| match e.reason.as_deref() {
        Some("net.refused") => fail(Category::Invalid, "not_set_up", "the address of the service cannot be used", json!(false)),
        _ => unknown(),
    })?;
    match r.status {
        200..=299 => {}
        300..=399 => return Err(fail(Category::Invalid, "refused", "the service has moved to another address", json!(false))),
        401 | 403 => return Err(fail(Category::Invalid, "key_refused", "the service does not accept the key", json!(false))),
        400..=499 if r.status != 408 => return Err(fail(Category::Invalid, "refused", &format!("the service refused this ({})", r.status), json!(false))),
        _ => return Err(unknown()),
    }
    let bad = || fail(Category::Internal, "bad_answer", "the service answered something that cannot be read", json!(true));
    let answer: Value = serde_json::from_slice(&r.body).ok().filter(|_| !r.truncated).ok_or_else(bad)?;
    let mut hosts: Vec<Origin> = origin(&base).into_iter().collect();
    hosts.extend(s["picture_hosts"].as_array().into_iter().flatten().filter_map(|h| named(h.as_str()?)));
    let (mut pictures, mut left, mut total) = (vec![], vec![], 0);
    // a service may send more than asked; what is paid for is handed on
    for one in answer["data"].as_array().ok_or_else(bad)?.iter().take(8) {
        let got = match (one["b64_json"].as_str(), one["url"].as_str()) {
            (Some(data), _) => decode(data).ok_or(("pictures.not_a_picture", "what came back is not a picture")),
            (_, Some(link)) => fetch(cx, link, &hosts, http),
            _ => Err(("pictures.nothing_came", "the answer held no picture")),
        };
        match got {
            // the platform stops a larger answer whole, after it was paid for
            Ok(bytes) if total + bytes.len() > MAX_TOTAL => left.push(json!({"reason": "pictures.too_big", "message": "the pictures together are larger than can be handed on"})),
            // whether it is a picture is checked by whoever asked, for every maker
            Ok(bytes) => {
                total += bytes.len();
                pictures.push(json!({"mime": picture_type(&bytes).unwrap_or(""), "data": encode(&bytes)}));
            }
            Err((reason, message)) => left.push(json!({"reason": reason, "message": message})),
        }
    }
    let mut out = json!({"pictures": pictures, "left_out": left});
    if let Some(amount) = answer["usage"]["cost"].as_f64() {
        out["cost"] = json!({"amount": amount, "currency": s["currency"].as_str().unwrap_or("USD")});
    }
    Ok(out)
}

impl Plugin for PicturesVendor {
    fn manifest(&self) -> Manifest {
        let offer = json!({"type": "object", "additionalProperties": false, "properties": {"values": {"type": "array", "maxItems": 30, "items": {"type": "string", "maxLength": 100}}, "min": {"type": "integer"}, "max": {"type": "integer"}}});
        let offers: serde_json::Map<String, Value> = OPTIONS.iter().map(|(name, _)| (name.to_string(), offer.clone())).collect();
        serde_json::from_value(json!({
            "id": "@nuah/pictures-vendor", "version": "0.1.0", "name": "Pictures from a service", "namespaces": ["pictures-vendor"],
            "description": "Makes pictures at a service that speaks the common images format, with an administrator's address and key",
            "requires": {"extension_points": ["pictures.maker@^1"], "capabilities": ["net"]},
            "provides": [{"extension_point": "pictures.maker", "operations": ["pictures-vendor.models", "pictures-vendor.make"],
                "data": {"id": "vendor", "title": {"en": "Picture service", "ar": "خدمة الصور"}, "models_op": "pictures-vendor.models", "make_op": "pictures-vendor.make", "runs_as": "plugin"}}],
            "permissions": {"pictures-vendor.make": {"description": "Spend the administrator's key: only for the plugin that asks makers, which checks the budget first", "default": ["plugin:@nuah/pictures"]}},
            "settings_schema": {"type": "object", "additionalProperties": false, "properties": {
                "address": {"type": "string", "maxLength": 300, "title": "Address", "description": "Where the service is, up to /v1. Only https", "x-tier": "owner", "x-apply": "live"},
                "key": {"type": "string", "maxLength": 500, "title": "Key", "description": "The host of the address, a space, and the key: api.example.com sk-1234. It is sent to that host only, so with another address the key is given again", "x-secret": true, "x-tier": "owner", "x-apply": "live"},
                "models": {"type": "array", "maxItems": 50, "title": "Models", "description": "The common format has no list of picture models, so name them here", "x-tier": "owner", "x-apply": "live",
                    "items": {"type": "object", "required": ["id"], "additionalProperties": false, "properties": {"id": {"type": "string", "minLength": 1, "maxLength": 200}, "name": {"type": "string", "maxLength": 100},
                        "sizes": {"type": "array", "maxItems": 30, "items": {"type": "string", "maxLength": 40}}, "max_count": {"type": "integer", "minimum": 1, "maximum": 8}, "max_from": {"type": "integer", "minimum": 0, "maximum": 16},
                        "mask": {"type": "boolean"}, "options": {"type": "object", "additionalProperties": false, "properties": offers}}}},
                "picture_hosts": {"type": "array", "maxItems": 10, "items": {"type": "string", "maxLength": 200}, "title": "Other hosts of its pictures", "description": "When the service answers with links to another host, name it here (pictures.example.com)", "x-tier": "owner", "x-apply": "live"},
                "currency": {"type": "string", "maxLength": 3, "default": "USD", "title": "Currency of the costs it reports", "x-tier": "owner", "x-apply": "live"}}},
            "operations": {
                "pictures-vendor.models": {"kind": "outbound", "permission": "pictures-vendor.make", "description": "The models an administrator named", "input": {"type": "object"},
                    "output": {"type": "object", "required": ["models"], "properties": {"models": {"type": "array", "items": {"type": "object", "required": ["id"]}}}}},
                "pictures-vendor.make": {"kind": "outbound", "permission": "pictures-vendor.make", "description": "Make or edit a picture at the service (asked through pictures.make)",
                    "input": {"type": "object", "required": ["model", "prompt"], "additionalProperties": false, "properties": {"model": {"type": "string"}, "prompt": {"type": "string"}, "size": {"type": "string"}, "options": options(), "mask": {"type": "object"}, "count": {"type": "integer", "minimum": 1, "maximum": 8},
                        "from": {"type": "array", "items": {"type": "object", "required": ["mime", "data"], "properties": {"mime": {"type": "string"}, "data": {"type": "string"}}}}}},
                    "output": {"type": "object", "required": ["pictures"], "properties": {"pictures": {"type": "array"}, "left_out": {"type": "array"}, "cost": {"type": "object"}}},
                    "effects": {"changes": "Makes pictures and hands them over", "external": "Sends the words and pictures to the service", "cost": "What the service charges for a picture", "recovery": "irreversible", "retry": "unsafe", "cancel": "finishes", "unknown_outcome": "pictures-vendor.unknown"},
                    "reasons": {"pictures-vendor.not_set_up": "An administrator has not set this up yet", "pictures-vendor.key_elsewhere": "The key was not given for this address", "pictures-vendor.key_refused": "The service does not accept the key", "pictures-vendor.refused": "The service refused this",
                        "pictures-vendor.unknown": "The service did not say what became of it, so it may have been paid for", "pictures-vendor.bad_answer": "The service answered something that cannot be read",
                        "pictures-vendor.other_host": "The picture is not at the service itself", "pictures-vendor.not_fetched": "The picture could not be fetched"}}
            }
        }))
        .expect("the pictures-vendor manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        let http = self.allow_http;
        b.provide("pictures.maker", |_, _| Ok(json!({})));
        b.outbound("pictures-vendor.models", move |cx, _| {
            let s = cx.settings();
            let base = service(&s, http);
            let ready = base.as_ref().is_some_and(|b| key_for(&s, b).is_some());
            if base.is_some() && !ready {
                cx.log(Level::Warn, "pictures-vendor.key_elsewhere", json!({"message": "The key was not given for this address. Give it again, with the host before it"}));
            }
            Ok(json!({"models": if ready { s["models"].as_array().cloned().unwrap_or_default() } else { vec![] }}))
        });
        b.outbound("pictures-vendor.make", move |cx, i| make(cx, &i, http));
    }
}
