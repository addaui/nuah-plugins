// SPDX-License-Identifier: Apache-2.0
//! The kinds of channel that send by one web request to a service: WhatsApp, Slack, Discord, SMS (Twilio) and a plain web address.
//! Each is its own plugin made from a `Spec` (ADR 0145): what a person fills in, how one message becomes the service's request, and what
//! counts as accepted. The plugin keeps the person's connections of its kind; what is secret (a token, a webhook address) is kept as a
//! per-person secret and never shown again. Telegram also receives, so it is a crate of its own.
use crate::{manifest, text};
use nuah_kernel::*;
use nuah_spending::{Most, Reserved, Spend, Stopped, Used};
use serde_json::{json, Map, Value};

pub struct Field {
    pub name: &'static str,
    pub label: &'static str,
    pub secret: bool,
    pub required: bool,
    pub help: &'static str,
}
/// What is sent: a title (may be empty), the text and a link (may be empty).
pub struct Msg {
    pub title: String,
    pub text: String,
    pub link: String,
}
impl Msg {
    /// The message as one plain text: the title on its own line, the text, then the link.
    pub fn plain(&self) -> String {
        let mut s = String::new();
        if !self.title.is_empty() {
            s.push_str(&self.title);
            s.push('\n');
        }
        s.push_str(&self.text);
        if !self.link.is_empty() {
            s.push('\n');
            s.push_str(&self.link);
        }
        s
    }
}
pub struct Req {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}
pub struct Spec {
    /// The plugin id and the namespace of its operations.
    pub id: &'static str,
    pub ns: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub fields: &'static [Field],
    /// Checks what a person filled in (the values by field name) before it is kept.
    pub check: fn(&Map<String, Value>) -> Result<()>,
    /// The request for one message.
    pub build: fn(&Map<String, Value>, &Msg) -> Req,
    /// Did the service accept it? The default is any 2xx status.
    pub accept: fn(&NetResponse) -> Result<()>,
}

pub struct Kind(pub &'static Spec);

fn bad(field: &str, why: &str) -> Error {
    Error::invalid(field, why).with_reason("channels.bad_field")
}
fn failed(why: String) -> Error {
    Error::new(Category::Internal, "channels.send_failed", why).with_reason("channels.send_failed")
}
fn s<'a>(m: &'a Map<String, Value>, k: &str) -> &'a str {
    m.get(k).and_then(|v| v.as_str()).unwrap_or("")
}
fn json_req(url: String, mut headers: Vec<(String, String)>, body: Value) -> Req {
    headers.push(("content-type".into(), "application/json".into()));
    Req { url, headers, body: serde_json::to_vec(&body).unwrap_or_default() }
}
fn ok_2xx(r: &NetResponse) -> Result<()> {
    if (200..300).contains(&r.status) {
        Ok(())
    } else {
        Err(failed(format!("the service answered {}", r.status)))
    }
}
fn starts(m: &Map<String, Value>, field: &str, prefixes: &[&str]) -> Result<()> {
    let v = s(m, field);
    if prefixes.iter().any(|p| v.starts_with(p)) {
        Ok(())
    } else {
        Err(bad(field, &format!("must start with {}", prefixes[0])))
    }
}
/// Standard base64 (for the basic-authentication header).
fn b64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}
fn form(pairs: &[(&str, &str)]) -> Vec<u8> {
    let enc = |v: &str| -> String { v.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() };
    pairs.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("&").into_bytes()
}

pub static SPECS: [Spec; 5] = [
    Spec {
        id: "@nuah/channel-whatsapp", ns: "whatsapp", title: "WhatsApp", description: "A WhatsApp message through Meta's Cloud API",
        fields: &[
            Field { name: "token", label: "Access token", secret: true, required: true, help: "A permanent token of your WhatsApp Business app" },
            Field { name: "phone_number_id", label: "Phone number id", secret: false, required: true, help: "The id of the business number that sends" },
            Field { name: "to", label: "Send to", secret: false, required: true, help: "Your number with the country code, digits only. A free-form message reaches you only within 24 hours of your last message to the business number" }],
        check: |m| if s(m, "to").chars().any(|c| !c.is_ascii_digit()) || s(m, "to").is_empty() || s(m, "phone_number_id").is_empty() || s(m, "token").is_empty() { Err(bad("to", "needs the token, the phone number id and your number in digits")) } else { Ok(()) },
        build: |m, msg| json_req(format!("https://graph.facebook.com/v20.0/{}/messages", s(m, "phone_number_id")), vec![("authorization".into(), format!("Bearer {}", s(m, "token")))],
            json!({"messaging_product": "whatsapp", "to": s(m, "to"), "type": "text", "text": {"body": msg.plain().chars().take(4000).collect::<String>()}})),
        accept: ok_2xx,
    },
    Spec {
        id: "@nuah/channel-slack", ns: "slack", title: "Slack", description: "A message to a Slack channel through an incoming webhook",
        fields: &[Field { name: "url", label: "Webhook address", secret: true, required: true, help: "An incoming webhook address from your Slack app (https://hooks.slack.com/...)" }],
        check: |m| starts(m, "url", &["https://hooks.slack.com/"]),
        build: |m, msg| json_req(s(m, "url").to_string(), vec![], json!({"text": msg.plain().chars().take(3000).collect::<String>()})),
        accept: ok_2xx,
    },
    Spec {
        id: "@nuah/channel-discord", ns: "discord", title: "Discord", description: "A message to a Discord channel through a webhook",
        fields: &[Field { name: "url", label: "Webhook address", secret: true, required: true, help: "A webhook address from the channel's settings (https://discord.com/api/webhooks/...)" }],
        check: |m| starts(m, "url", &["https://discord.com/api/webhooks/", "https://discordapp.com/api/webhooks/"]),
        build: |m, msg| json_req(s(m, "url").to_string(), vec![], json!({"content": msg.plain().chars().take(1900).collect::<String>()})),
        accept: ok_2xx,
    },
    Spec {
        id: "@nuah/channel-sms", ns: "sms", title: "SMS (Twilio)", description: "A text message to your phone through your Twilio account",
        fields: &[
            Field { name: "sid", label: "Account SID", secret: false, required: true, help: "From the Twilio console" },
            Field { name: "token", label: "Auth token", secret: true, required: true, help: "From the Twilio console" },
            Field { name: "from", label: "From number", secret: false, required: true, help: "A Twilio number, with the + and country code" },
            Field { name: "to", label: "Your number", secret: false, required: true, help: "With the + and country code" }],
        check: |m| if !s(m, "from").starts_with('+') || !s(m, "to").starts_with('+') || s(m, "sid").is_empty() || s(m, "token").is_empty() { Err(bad("to", "needs the account, the token and both numbers starting with +")) } else { Ok(()) },
        build: |m, msg| Req {
            url: format!("https://api.twilio.com/2010-04-01/Accounts/{}/Messages.json", s(m, "sid")),
            headers: vec![("content-type".into(), "application/x-www-form-urlencoded".into()), ("authorization".into(), format!("Basic {}", b64(format!("{}:{}", s(m, "sid"), s(m, "token")).as_bytes())))],
            body: form(&[("From", s(m, "from")), ("To", s(m, "to")), ("Body", &msg.plain().chars().take(1500).collect::<String>())]),
        },
        accept: ok_2xx,
    },
    Spec {
        id: "@nuah/channel-webhook", ns: "webhook", title: "Web address", description: "Your own address that receives each message as JSON (title, text, link)",
        fields: &[
            Field { name: "url", label: "Address", secret: true, required: true, help: "An https address that accepts a POST with JSON" },
            Field { name: "bearer", label: "Bearer token", secret: true, required: false, help: "Sent as an authorization header when you give one" }],
        check: |m| starts(m, "url", &["https://"]),
        build: |m, msg| {
            let mut h = vec![];
            if !s(m, "bearer").is_empty() {
                h.push(("authorization".into(), format!("Bearer {}", s(m, "bearer"))));
            }
            json_req(s(m, "url").to_string(), h, json!({"title": msg.title, "text": msg.text, "link": msg.link}))
        },
        accept: ok_2xx,
    },
];

/// The same words in Arabic, by namespace: title, description, and each field's name, label and help. A kind that is not here has English only.
type Arabic = (&'static str, &'static str, &'static str, &'static [(&'static str, &'static str, &'static str)]);
static ARABIC: [Arabic; 5] = [
    ("whatsapp", "واتساب", "رسالة واتساب عبر Cloud API من ميتا", &[
        ("token", "رمز الوصول", "رمز دائم من تطبيق واتساب للأعمال"),
        ("phone_number_id", "معرّف رقم الهاتف", "معرّف الرقم التجاري الذي يرسل"),
        ("to", "أرسل إلى", "رقمك مع رمز الدولة، أرقام فقط. تصلك الرسالة الحرة فقط خلال 24 ساعة من آخر رسالة منك إلى الرقم التجاري")]),
    ("slack", "سلاك", "رسالة إلى قناة سلاك عبر webhook وارد", &[
        ("url", "عنوان webhook", "عنوان webhook وارد من تطبيق سلاك")]),
    ("discord", "ديسكورد", "رسالة إلى قناة ديسكورد عبر webhook", &[
        ("url", "عنوان webhook", "عنوان webhook من إعدادات القناة")]),
    ("sms", "رسائل SMS (Twilio)", "رسالة نصية إلى هاتفك عبر حسابك في Twilio", &[
        ("sid", "معرّف الحساب", "من لوحة Twilio"),
        ("token", "رمز المصادقة", "من لوحة Twilio"),
        ("from", "من رقم", "رقم Twilio مع + ورمز الدولة"),
        ("to", "رقمك", "مع + ورمز الدولة")]),
    ("webhook", "عنوان ويب", "عنوانك الذي يستقبل كل رسالة بصيغة JSON (العنوان والنص والرابط)", &[
        ("url", "عنوان الويب", "عنوان https يقبل POST بصيغة JSON"),
        ("bearer", "رمز الحامل", "يُرسل في ترويسة التفويض إن أعطيته")]),
];
fn both(en: &str, ar: &str) -> Value {
    json!({"en": en, "ar": ar})
}
/// What a screen shows of a kind, with its words in both languages where there are any.
fn shown(sp: &Spec) -> Value {
    let ar = ARABIC.iter().find(|a| a.0 == sp.ns);
    let fields: Vec<Value> = sp
        .fields
        .iter()
        .map(|f| {
            let mut v = json!({"name": f.name, "label": f.label, "secret": f.secret, "required": f.required, "help": f.help});
            if let Some((_, label, help)) = ar.and_then(|a| a.3.iter().find(|x| x.0 == f.name)) {
                v["words"] = json!({"label": both(f.label, label), "help": both(f.help, help)});
            }
            v
        })
        .collect();
    let mut v = json!({"title": sp.title, "description": sp.description, "fields": fields});
    if let Some((_, title, description, _)) = ar {
        v["words"] = json!({"title": both(sp.title, title), "description": both(sp.description, description)});
    }
    v
}

/// The kinds whose service takes money for each message.
fn paid(ns: &str) -> bool {
    ["sms", "whatsapp"].contains(&ns)
}

/// How many text messages this is: the networks cut a long one up, and each part is paid for. Letters outside their own alphabet make all of
/// it Unicode, which fits fewer.
fn parts(text: &str) -> usize {
    const ONE: &str = "@£$¥èéùìòÇ\nØø\rÅåΔ_ΦΓΛΩΠΨΣΘΞÆæßÉ !\"#¤%&'()*+,-./0123456789:;<=>?¡ABCDEFGHIJKLMNOPQRSTUVWXYZÄÖÑÜ§¿abcdefghijklmnopqrstuvwxyzäöñüà";
    const TWO: &str = "\u{c}^{}\\[~]|€";
    let plain: Option<Vec<usize>> = text.chars().map(|c| if ONE.contains(c) { Some(1) } else { TWO.contains(c).then_some(2) }).collect();
    let (whole, part) = if plain.is_some() { (160, 153) } else { (70, 67) };
    let sizes = plain.unwrap_or_else(|| text.chars().map(char::len_utf16).collect());
    if sizes.iter().sum::<usize>() <= whole {
        return 1;
    }
    let (mut parts, mut filled) = (1, 0);
    for size in sizes {
        // a sign that takes two places is not cut in half
        if filled + size > part {
            (parts, filled) = (parts + 1, 0);
        }
        filled += size;
    }
    parts
}

/// Keep the money for one message aside, at the price an administrator gave for one (or for one part of a text message).
fn keep_aside(cx: &Outbound, sp: &Spec, id: &str, times: u32) -> Result<Reserved> {
    let price = &cx.settings()["price"];
    let most = match (price["amount"].as_f64(), price["currency"].as_str()) {
        (Some(one), Some(currency)) => Most::UpTo { amount: one * f64::from(times), currency },
        _ => Most::Unknown,
    };
    let kind = format!("{}.connection", sp.ns);
    nuah_spending::reserve(cx, Spend { source: sp.ns, what: "message", times, item: Some((&kind, id)), most }).map_err(|s| match s {
        Stopped::Refused { reason, why } => Error::reason(Category::Denied, &format!("{}.over_budget", sp.ns), "A spending limit stops this message, so it was not sent").with_params(json!({"reason": reason, "why": why})),
        Stopped::Unknown => nuah_spending::unknown(sp.ns),
    })
}

fn conns(ns: &str) -> String {
    format!("{ns}.connections")
}
fn secret_name(id: &str, field: &str) -> String {
    format!("c:{id}:{field}")
}

impl Plugin for Kind {
    fn manifest(&self) -> Manifest {
        let sp = self.0;
        let ns = sp.ns;
        let by_id = json!({"type": "object", "required": ["id"], "properties": {"id": {"type": "string"}}, "additionalProperties": false});
        let mut m = json!({
            "id": sp.id, "version": "0.2.0", "name": sp.title, "namespaces": [ns],
            "description": sp.description,
            "requires": {"capabilities": ["net", "secrets"], "extension_points": ["channels.kind@^1"]},
            "provides": [{"extension_point": "channels.kind", "operations": [format!("{ns}.send")]}],
            "data": {"schema": {"version": 1, "collections": {
                conns(ns): {"type": "object", "per_subject": true, "required": ["label"], "properties": {"label": {"type": "string", "maxLength": 100}, "enabled": {"type": "boolean"}, "fields": {"type": "object"}, "created": {"type": "integer"}}}}}},
            "operations": {
                format!("{ns}.add"): {"kind": "command", "permission": "channels.use", "description": format!("Connect {}", sp.title),
                    "input": {"type": "object", "required": ["label", "fields"], "properties": {"label": {"type": "string", "minLength": 1, "maxLength": 100}, "fields": {"type": "object", "x-secret": true}}, "additionalProperties": false},
                    "reasons": {format!("{ns}.bad_field"): "A field is missing or not valid", format!("{ns}.too_many"): "At most 10 connections of a kind"}},
                format!("{ns}.update"): {"kind": "command", "permission": "channels.use", "input": {"type": "object", "required": ["id"], "properties": {"id": {"type": "string"}, "label": {"type": "string", "maxLength": 100}, "enabled": {"type": "boolean"}}, "additionalProperties": false}},
                format!("{ns}.remove"): {"kind": "command", "permission": "channels.use", "input": by_id.clone()},
                format!("{ns}.target"): {"kind": "query", "permission": "channels.use", "description": "A connection without its secrets (used by send)", "input": by_id},
                format!("{ns}.send"): {"kind": "outbound", "permission": "channels.use", "description": format!("Send a message to one of your {} connections", sp.title),
                    "input": {"type": "object", "required": ["id", "text"], "properties": {"id": {"type": "string"}, "title": {"type": ["string", "null"]}, "text": {"type": "string"}, "link": {"type": ["string", "null"]}}, "additionalProperties": false},
                    "reasons": {format!("{ns}.send_failed"): "The service did not accept the message"}}
            }
        });
        if paid(ns) {
            m["imports"] = nuah_spending::imports();
            let each = if ns == "sms" { "What one message of 160 letters costs (70 in Arabic and other scripts); a longer one goes as several" } else { "What one message costs" };
            m["settings_schema"] = json!({"type": "object", "additionalProperties": false, "properties": {"price": {"type": "object", "required": ["amount", "currency"], "additionalProperties": false, "title": "Price of a message",
                "description": format!("{each}. It is kept aside under the spending limits before a message is sent. Without it, or with zero, nobody knows the cost: a limit that stops then refuses the message, unless the limits have a price for it"),
                "properties": {"amount": {"type": "number", "minimum": 0}, "currency": {"type": "string", "minLength": 3, "maxLength": 3}}, "x-tier": "owner", "x-apply": "live"}}});
            let send = &mut m["operations"][format!("{ns}.send")];
            send["reasons"][format!("{ns}.over_budget")] = json!("A spending limit stops this message; `why` is no_price when nobody gave it a price");
            send["reasons"][format!("{ns}.budget_unknown")] = json!("The spending limits could not be checked");
        }
        manifest(m)
    }
    fn bind(&self, b: &mut Bindings) {
        let sp: &'static Spec = self.0;
        let (c1, c2, c3, c4, c5) = (conns(sp.ns), conns(sp.ns), conns(sp.ns), conns(sp.ns), conns(sp.ns));
        b.provide("channels.kind", move |tx, _| {
            let list: Vec<Value> = tx.query(&c1, &Query::new().limit(100))?.items.iter().map(|d| json!({"id": d.id, "label": d.body["label"], "enabled": d.body["enabled"] != false})).collect();
            let mut out = shown(sp);
            out["kind"] = json!(sp.ns);
            out["inbound"] = json!(false);
            out["ops"] = json!({"add": format!("{}.add", sp.ns), "update": format!("{}.update", sp.ns), "remove": format!("{}.remove", sp.ns), "send": format!("{}.send", sp.ns)});
            out["connections"] = json!(list);
            Ok(out)
        });
        b.op(&format!("{}.add", sp.ns), move |tx, i| {
            let reason = |e: Error| e.with_reason(&format!("{}.bad_field", sp.ns));
            let given = i["fields"].as_object().cloned().unwrap_or_default();
            // only the fields this kind has, as text
            let mut values = Map::new();
            for f in sp.fields {
                let v = given.get(f.name).and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                if v.is_empty() && f.required {
                    return Err(reason(bad(f.name, "is required")));
                }
                if v.len() > 1000 {
                    return Err(reason(bad(f.name, "is too long")));
                }
                values.insert(f.name.into(), json!(v));
            }
            (sp.check)(&values).map_err(reason)?;
            if tx.query(&c2, &Query::new().limit(20))?.items.len() >= 10 {
                return Err(Error::invalid("label", "you have 10 connections of this kind").with_reason(&format!("{}.too_many", sp.ns)));
            }
            let plain: Map<String, Value> = sp.fields.iter().filter(|f| !f.secret).map(|f| (f.name.to_string(), values[f.name].clone())).collect();
            let d = tx.create(&c2, json!({"label": text(&i, "label").trim(), "enabled": true, "fields": plain, "created": tx.now()}))?;
            for f in sp.fields.iter().filter(|f| f.secret) {
                let v = values[f.name].as_str().unwrap_or("");
                if !v.is_empty() {
                    tx.set_secret(&secret_name(&d.id, f.name), v)?;
                }
            }
            Ok(json!({"id": d.id}))
        });
        b.op(&format!("{}.update", sp.ns), move |tx, i| {
            let mut d = tx.get(&c3, text(&i, "id"))?.ok_or_else(|| Error::not_found("connection"))?;
            if let Some(l) = i.get("label").and_then(|l| l.as_str()).filter(|l| !l.trim().is_empty()) {
                d.body["label"] = json!(l.trim());
            }
            if let Some(e) = i.get("enabled").and_then(|e| e.as_bool()) {
                d.body["enabled"] = json!(e);
            }
            tx.put(&c3, &d.id, d.body.clone(), Expect::Any)?;
            Ok(json!({"id": d.id}))
        });
        b.op(&format!("{}.remove", sp.ns), move |tx, i| {
            let id = text(&i, "id").to_string();
            if !tx.delete(&c4, &id)? {
                return Err(Error::not_found("connection"));
            }
            for f in sp.fields.iter().filter(|f| f.secret) {
                tx.delete_secret(&secret_name(&id, f.name))?;
            }
            Ok(json!({"deleted": true}))
        });
        b.op(&format!("{}.target", sp.ns), move |tx, i| {
            let d = tx.get(&c5, text(&i, "id"))?.ok_or_else(|| Error::not_found("connection"))?;
            Ok(json!({"id": d.id, "label": d.body["label"], "enabled": d.body["enabled"] != false, "fields": d.body["fields"], "created": d.body["created"]}))
        });
        b.outbound(&format!("{}.send", sp.ns), move |cx, i| {
            let id = text(&i, "id").to_string();
            let t = cx.call(&format!("{}.target", sp.ns), json!({"id": id}))?;
            let mut values = t["fields"].as_object().cloned().unwrap_or_default();
            for f in sp.fields.iter().filter(|f| f.secret) {
                if let Some(v) = cx.secret(&secret_name(&id, f.name))? {
                    values.insert(f.name.into(), json!(v));
                }
            }
            let msg = Msg { title: text(&i, "title").to_string(), text: text(&i, "text").to_string(), link: text(&i, "link").to_string() };
            let built = (sp.build)(&values, &msg);
            let mut req = NetRequest::get(&built.url);
            req.method = "POST".into();
            for (k, v) in &built.headers {
                req = req.header(k, v);
            }
            req.body = Some(built.body);
            req.max_bytes = 1 << 16;
            req.timeout_ms = 15_000;
            let net = cx.net()?;
            let mut units = json!({"messages": 1});
            if sp.ns == "sms" {
                // as it is sent, so never too few
                units["parts"] = json!(parts(&msg.plain().chars().take(1500).collect::<String>()));
            }
            let kept = if paid(sp.ns) { Some(keep_aside(cx, sp, &id, units["parts"].as_u64().unwrap_or(1) as u32)?) } else { None };
            let r = net.fetch(&req);
            if let Some(kept) = kept {
                match &r {
                    // only a clear no costs nothing; one that was lost on the way may have been sent
                    Ok(r) if (400..500).contains(&r.status) && r.status != 408 => kept.nothing_spent(cx),
                    // whether this can be written down or not, the message has left: that is what the caller hears
                    _ => drop(kept.spent(cx, Used { units, cost: None, ok: r.as_ref().is_ok_and(|r| (200..300).contains(&r.status)), shared: false })),
                }
            }
            // the address of a webhook is a secret: it is never in an error the person or a log can read
            let r = r.map_err(|_| failed(format!("{} cannot be reached", sp.title)))?;
            (sp.accept)(&r).map_err(|e| e.with_reason(&format!("{}.send_failed", sp.ns)))?;
            Ok(json!({"ok": true}))
        });
    }
}
