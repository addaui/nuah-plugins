// SPDX-License-Identifier: Apache-2.0
//! A person's own Telegram bot. It writes to its owner and to chats they linked, and takes in what is written there. A bot sees only what
//! is sent to it or posted in chats it was added to, never its owner's other chats.
//!
//! A chat is linked by a word only the owner was given, so finding the bot first gives a stranger nothing: what comes from any other chat is
//! dropped unread. What comes from linked chats is people's words. It is kept for the owner, and only the owner's own private chat is handed
//! to `@nuah/channels`, where a product decides what it means. Nothing here runs or follows it.
//!
//! One message counts once: taking it in and moving on are one commit, and it is marked before it is handed on.
#![recursion_limit = "512"]

mod manifest;

use base64::{engine::general_purpose::STANDARD, Engine};
use nuah_kernel::*;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use url::{Host, Url};

/// The id it had when it only sent and lived in `nuah-channels`: people's tokens and data belong to this id.
pub const ID: &str = "@nuah/channel-telegram";
pub const CONNECTIONS: &str = "telegram.connections";
pub const WATCH: &str = "telegram.watch";
pub const PLACES: &str = "telegram.places";
pub const RECEIVED: &str = "telegram.received";
/// Telegram's own service, and what a token kept without an address was given for.
const API: &str = "https://api.telegram.org";
const CHANGED: &str = "The address of the bot service changed. Give the bot's token again.";
const UNUSABLE: &str = "The address of the bot service cannot be used: it needs https, and plain http only reaches this machine.";
/// How many messages are kept for one bot.
pub const KEEP: usize = 300;
/// The longest message Telegram takes, in its own count (UTF-16).
pub(crate) const TEXT_LIMIT: usize = 4096;
pub(crate) const NAME_LIMIT: usize = 100;
/// The longest text `channels.receive` takes.
const HAND_ON: usize = TEXT_LIMIT;
/// The longest message with formatting Telegram takes, in bytes.
pub(crate) const RICH_LIMIT: usize = 32_768;
/// The largest file a bot may fetch, and the largest picture that is shown as one.
const FILE_LIMIT: usize = 20 << 20;
const PHOTO_LIMIT: usize = 10 << 20;
/// The longest text under a file, in Telegram's own count.
const CAPTION_LIMIT: usize = 1024;
/// How long the rest of photos sent together is waited for.
const TOGETHER_MS: i64 = 2500;
/// The longest wait Telegram may ask for that is waited out here.
const PATIENCE_S: u64 = 10;
/// What the Stop button of a draft stands for.
pub const STOP: &str = "stop";
const MAX_BOTS: usize = 10;
const DAY_MS: i64 = 86_400_000;
const CODE_MS: i64 = 60 * 60 * 1000;
/// How long a person's yes to reading their bot lasts.
const YES_MS: i64 = 365 * DAY_MS;
/// After a quiet week Telegram starts counting updates from any number, also a lower one.
const QUIET_MS: i64 = 6 * DAY_MS;
/// A message still being handed on after this long lost its end: the instance stopped in the middle.
const LOST_MS: i64 = 60 * 60 * 1000;
/// How many bots are read at the same time; the rest wait for the next look.
const MAX_ACTIVE: usize = 16;

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}
fn number(v: &Value, k: &str) -> i64 {
    v[k].as_i64().unwrap_or(0)
}
fn short(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}
/// As much as Telegram takes in one message, and whether something was left out.
fn fitted(s: &str) -> (String, bool) {
    fitted_to(s, TEXT_LIMIT)
}
fn fitted_to(s: &str, most: usize) -> (String, bool) {
    let mut left = most;
    let out: String = s.chars().take_while(|c| left.checked_sub(c.len_utf16()).map(|n| left = n).is_some()).collect();
    let cut = out.len() < s.len();
    (out, cut)
}
fn secret(id: &str) -> String {
    format!("c:{id}:token")
}
fn fail(c: Category, reason: &str, say: &str) -> Error {
    Error::reason(c, reason, say)
}
fn unreachable() -> Error {
    fail(Category::Internal, "telegram.unreachable", "Telegram could not be reached")
}
fn needs_key() -> Error {
    fail(Category::Denied, "telegram.needs_key", "Telegram no longer accepts this bot's token")
}
fn bad_token() -> Error {
    fail(Category::Invalid, "telegram.bad_token", "Telegram did not accept that bot token")
}
fn is(e: &Error, reason: &str) -> bool {
    e.reason.as_deref() == Some(reason)
}
fn api_changed() -> Error {
    fail(Category::Conflict, "telegram.api_changed", CHANGED)
}
fn bad_api() -> Error {
    fail(Category::Invalid, "telegram.bad_api", UNUSABLE)
}
/// The address of the bot service and its origin. None when a token, which stands in the path, may not be sent there.
fn service(settings: &Value) -> Option<(String, String)> {
    let said = Some(text(settings, "api").trim()).filter(|s| !s.is_empty()).unwrap_or(API);
    let u = Url::parse(said).ok()?;
    let here = match u.host()? {
        Host::Domain(d) => d == "localhost",
        Host::Ipv4(a) => a.is_loopback(),
        Host::Ipv6(a) => a.is_loopback(),
    };
    let closed = u.scheme() == "https" || u.scheme() == "http" && here;
    let plain = u.username().is_empty() && u.password().is_none() && u.query().is_none() && u.fragment().is_none();
    (closed && plain).then(|| (u.as_str().trim_end_matches('/').to_string(), u.origin().ascii_serialization()))
}
/// Why the token of this bot may not go to the address that is set now, as a connection's state.
fn misaddressed(tx: &Tx, d: &Doc) -> Option<(&'static str, &'static str)> {
    let given_for = d.body["origin"].as_str().unwrap_or(API);
    match service(&tx.settings()) {
        None => Some(("error", UNUSABLE)),
        Some((_, now)) if now != given_for => Some(("needs_key", CHANGED)),
        Some(_) => None,
    }
}
/// The token and the origin it was given for, kept as one secret so that a change never pairs one with the other's.
fn kept_token(cx: &Outbound, id: &str) -> Result<Option<(String, String)>> {
    Ok(cx.secret(&secret(id))?.map(|kept| match kept.split_once(' ') {
        Some((origin, token)) => (origin.to_string(), token.to_string()),
        None => (API.to_string(), kept),
    }))
}

/// As @BotFather gives it: the bot's number, a colon, letters, digits, dashes and underscores. Nothing else may reach the address.
fn token_ok(t: &str) -> bool {
    t.split_once(':').is_some_and(|(n, rest)| {
        (1..=20).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()) && (10..=120).contains(&rest.len()) && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    })
}

/// One call to Telegram; `None` when no answer came. The address holds the token, so nothing of the request or of a network error is ever
/// told, and the token is taken out of what Telegram says.
fn ask(cx: &Outbound, given_for: &str, token: &str, method: &str, query: &str, body: Option<Value>) -> Result<Option<Value>> {
    ask_with(cx, given_for, token, method, query, body.map(|b| ("application/json".to_string(), serde_json::to_vec(&b).unwrap_or_default())))
}

/// What is sent: its type and its bytes.
type Sent = Option<(String, Vec<u8>)>;

fn ask_with(cx: &Outbound, given_for: &str, token: &str, method: &str, query: &str, body: Sent) -> Result<Option<Value>> {
    match ask_once(cx, given_for, token, method, query, body.clone()) {
        // it was not done, and Telegram says when to come again
        Err(e) if is(&e, "telegram.slow_down") && e.params["seconds"].as_u64().is_some_and(|s| s <= PATIENCE_S) => {
            std::thread::sleep(std::time::Duration::from_secs(e.params["seconds"].as_u64().unwrap_or(1)));
            ask_once(cx, given_for, token, method, query, body)
        }
        r => r,
    }
}

fn ask_once(cx: &Outbound, given_for: &str, token: &str, method: &str, query: &str, body: Sent) -> Result<Option<Value>> {
    let (api, origin) = service(&cx.settings()).ok_or_else(bad_api)?;
    if origin != given_for {
        return Err(api_changed());
    }
    let mut req = NetRequest::get(&format!("{api}/bot{token}/{method}{query}"));
    req.timeout_ms = 20_000;
    if let Some((kind, bytes)) = body {
        if kind != "application/json" {
            req.timeout_ms = 120_000;
        }
        req.method = "POST".into();
        req = req.header("content-type", &kind);
        req.body = Some(bytes);
    }
    req.max_bytes = 1 << 20;
    // the token is in the path: it goes nowhere but where it was sent
    req.follow = false;
    let Ok(r) = cx.net()?.fetch(&req) else { return Ok(None) };
    if (300..400).contains(&r.status) {
        return Err(fail(Category::Invalid, "telegram.refused", "Telegram refused: the bot service points to another address"));
    }
    let v: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
    if v["ok"] == true {
        return Ok(Some(v["result"].clone()));
    }
    // a proxy or a failing server in between answers without Telegram's words: that says nothing about what was done
    if r.status >= 500 || !v["ok"].is_boolean() {
        return Ok(None);
    }
    let secret = token.split_once(':').map(|t| t.1).unwrap_or(token);
    let why = short(&text(&v, "description").replace(token, "…").replace(secret, "…"), 200);
    Err(match r.status {
        401 => needs_key(),
        429 => {
            let mut e = fail(Category::Conflict, "telegram.slow_down", "Telegram asks to wait before the next message");
            e.params["seconds"] = json!(v["parameters"]["retry_after"].as_u64().unwrap_or(1));
            e
        }
        409 => fail(Category::Conflict, "telegram.webhook", "Another program reads this bot's messages"),
        _ => fail(Category::Invalid, "telegram.refused", &format!("Telegram refused: {why}")),
    })
}

/// The bytes of a file Telegram named the path of. The address holds the token here too.
fn bytes_of(cx: &Outbound, given_for: &str, token: &str, path: &str) -> Result<Vec<u8>> {
    let (api, origin) = service(&cx.settings()).ok_or_else(bad_api)?;
    if origin != given_for {
        return Err(api_changed());
    }
    let plain = !path.is_empty() && path.split('/').all(|p| !p.is_empty() && p != "." && p != "..") && path.bytes().all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b));
    if !plain {
        return Err(fail(Category::Invalid, "telegram.refused", "Telegram named no file that can be fetched"));
    }
    let mut req = NetRequest::get(&format!("{api}/file/bot{token}/{path}"));
    req.max_bytes = FILE_LIMIT;
    req.timeout_ms = 120_000;
    req.follow = false;
    let r = cx.net()?.fetch(&req).map_err(|_| unreachable())?;
    if r.truncated {
        return Err(too_big());
    }
    if !(200..300).contains(&r.status) {
        return Err(fail(Category::Invalid, "telegram.refused", "Telegram did not hand out the file"));
    }
    Ok(r.body)
}
fn too_big() -> Error {
    fail(Category::Invalid, "telegram.file_too_big", "A bot can fetch files of at most 20 MB")
}

/// A name that is only a name: nothing in it leads elsewhere, ends a line or turns what follows around.
fn plain_name(s: &str) -> String {
    let odd = |c: char| c.is_control() || matches!(c, '/' | '\\' | '"' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    short(&s.chars().map(|c| if odd(c) { '_' } else { c }).collect::<String>(), NAME_LIMIT)
}
fn mime_ok(s: &str) -> bool {
    s.len() <= 100 && s.split_once('/').is_some_and(|(a, b)| [a, b].iter().all(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_alphanumeric() || b".+-_".contains(&c))))
}

/// The file a message brings, if it has one: what it is, and what Telegram calls it.
fn file_in(m: &Value) -> Option<Value> {
    // the last size of a photo is the largest
    let (kind, f, name, mime) = if let Some(p) = m["photo"].as_array().and_then(|p| p.last()) {
        ("photo", p, "photo.jpg", "image/jpeg")
    } else {
        let all = [("voice", "voice", "voice.ogg", "audio/ogg"), ("audio", "audio", "audio.mp3", "audio/mpeg"), ("video", "video", "video.mp4", "video/mp4"), ("video_note", "video", "video.mp4", "video/mp4"), ("document", "file", "file", "application/octet-stream")];
        let (k, kind, name, mime) = all.into_iter().find(|(k, ..)| m[*k].is_object())?;
        (kind, &m[k], name, mime)
    };
    let named = plain_name(text(f, "file_name"));
    let said = text(f, "mime_type").to_lowercase();
    (!text(f, "file_id").is_empty()).then(|| {
        json!({"kind": kind, "name": if named.trim().is_empty() { name } else { named.as_str() }, "mime": if mime_ok(&said) { said.as_str() } else { mime }, "size": number(f, "file_size").max(0), "file_id": f["file_id"]})
    })
}

/// A file as others see it: named by its message, without what Telegram calls it.
fn file_shown(id: &str, f: &Value) -> Value {
    json!({"id": id, "kind": f["kind"], "name": f["name"], "mime": f["mime"], "size": f["size"]})
}

/// A list of connections, when there is one, asks how this bot is now and writes it down. It may be absent or not know this bot.
fn tell_list(cx: &Outbound, id: &str) -> bool {
    cx.provider("connection_news").is_some() && cx.import("connection_news", "connections.check", json!({"id": id})).is_ok()
}

/// Telegram refused the token. The list asks first: keeping the trouble ends the person's yes, and with it what may run under it.
fn dead_token(cx: &Outbound, id: &str) -> Result<()> {
    let told = tell_list(cx, id);
    let kept = cx.call("telegram.trouble", json!({"id": id, "problem": "needs_key"}));
    if !told {
        kept?;
    }
    Ok(())
}

fn connection(tx: &Tx, id: &str) -> Result<Doc> {
    tx.get(CONNECTIONS, id)?.ok_or_else(|| Error::not_found("Telegram connection"))
}
fn home(d: &Doc) -> &str {
    text(&d.body["fields"], "chat_id")
}
fn places(tx: &Tx, id: &str) -> Result<Vec<Doc>> {
    Ok(tx.query(PLACES, &Query::new().eq("connection", id).limit(200))?.items)
}

/// Until when the person's yes to reading this bot holds, if it does.
fn yes_until(tx: &Tx, d: &Doc) -> Result<Option<i64>> {
    let bot = text(&d.body, "bot_id");
    if bot.is_empty() {
        return Ok(None);
    }
    let Some(w) = tx.get(WATCH, bot)?.filter(|w| w.body["connection"] == d.id.as_str()) else { return Ok(None) };
    Ok(tx.delegations()?.into_iter().find(|y| w.body["delegation"] == y.id.as_str()).map(|y| y.until))
}

fn state(tx: &Tx, d: &Doc) -> Result<(&'static str, &'static str)> {
    Ok(if text(&d.body, "problem") == "needs_key" {
        ("needs_key", "Telegram no longer accepts this bot's token. Connect it again with a new one.")
    } else if d.body["enabled"] == false {
        ("off", "")
    } else if let Some(wrong) = misaddressed(tx, d) {
        wrong
    } else if yes_until(tx, d)?.is_none() {
        ("needs_yes", "The bot still writes to you, but is not read until you check it again.")
    } else if text(&d.body, "problem") == "webhook" {
        ("error", "Another program reads this bot's messages. Remove its webhook, or make a new bot.")
    } else if home(d).is_empty() {
        ("needs_chat", "Link your chat: open your bot and press Start.")
    } else {
        ("active", "")
    })
}

fn account(d: &Doc) -> String {
    match text(&d.body, "bot") {
        "" => String::new(),
        b => format!("@{b}"),
    }
}

/// A new word that links a chat, and the addresses that write it for the person.
fn new_code(tx: &Tx, body: &mut Value) -> Value {
    body["code"] = json!(tx.new_id());
    body["code_until"] = json!(tx.now() + CODE_MS);
    code_of(tx, body).expect("it was just made")
}

/// The word that links a chat now, when there is one that was not used and has not ended.
fn code_of(tx: &Tx, body: &Value) -> Option<Value> {
    let (code, until) = (text(body, "code"), number(body, "code_until"));
    if code.is_empty() || tx.now() >= until {
        return None;
    }
    let mut out = json!({"code": code, "until": until});
    let bot = text(body, "bot");
    if !bot.is_empty() {
        out["url"] = json!(format!("https://t.me/{bot}?start={code}"));
        out["group_url"] = json!(format!("https://t.me/{bot}?startgroup={code}"));
    }
    Some(out)
}

/// What a list of connections shows of this bot: in its words, and with the address that links the chat.
fn shown(tx: &Tx, d: &Doc) -> Result<(&'static str, String)> {
    let (state, say) = state(tx, d)?;
    let open = code_of(tx, &d.body).filter(|_| state == "needs_chat");
    let say = match open.as_ref().and_then(|c| c["url"].as_str()) {
        Some(url) => format!("Open {url} and press Start."),
        None => say.into(),
    };
    Ok((state, say))
}

/// Stop reading the bot of this connection. A yes from before bots were counted was kept under the connection's own id.
fn stop_reading(tx: &mut Tx, d: &Doc) -> Result<()> {
    for key in [text(&d.body, "bot_id"), d.id.as_str()] {
        if key.is_empty() {
            continue;
        }
        if let Some(w) = tx.get(WATCH, key)? {
            if key == d.id || w.body["connection"] == d.id.as_str() {
                tx.revoke_delegation(text(&w.body, "delegation"))?;
                tx.delete(WATCH, key)?;
            }
        }
    }
    Ok(())
}

/// Keep the person's yes to reading their bot. One entry for each bot, so two connections never read the same one.
fn start_reading(tx: &mut Tx, d: &Doc) -> Result<()> {
    stop_reading(tx, d)?;
    let bot = text(&d.body, "bot_id");
    if tx.get(WATCH, bot)?.is_some() {
        return Err(fail(Category::Conflict, "telegram.bot_taken", "This bot is already connected here"));
    }
    let until = tx.now() + YES_MS;
    // what is written may start work that goes on after it was read: the person says yes to that here, by name
    let (mut purpose, mut operations) = (format!("Read what is written to your Telegram bot @{}", text(&d.body, "bot")), vec!["telegram.poll".to_string()]);
    let heard = tx.import("channels", "channels.handlers", json!({})).unwrap_or_default();
    for (n, o) in heard["later"].as_array().into_iter().flatten().enumerate() {
        let (op, said) = (text(o, "operation"), text(o, "description"));
        purpose += if n == 0 { ". What you write may go on with: " } else { "; " };
        purpose += if said.is_empty() { op } else { said };
        operations.push(op.into());
    }
    let yes = tx.delegate(NewDelegation { purpose, operations, until })?;
    tx.put(WATCH, bot, json!({"connection": d.id, "delegation": yes}), Expect::Absent)?;
    Ok(())
}

/// Keep a bot Telegram knows. Another bot under the same id starts afresh; the same one with a new token stays as it was.
fn keep(tx: &mut Tx, i: Value) -> Result<Value> {
    let (id, bot_id, chat) = (text(&i, "id"), text(&i, "bot_id"), text(&i, "chat_id"));
    // Telegram takes a public @name where a number is asked, and that is someone else's chat
    let digits = chat.strip_prefix('-').unwrap_or(chat);
    if !chat.is_empty() && (digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit())) {
        return Err(Error::invalid("chat_id", "give your chat's number, or leave it empty and press Start").with_reason("telegram.bad_chat"));
    }
    let old = tx.get(CONNECTIONS, id)?;
    let now = tx.now();
    let same = old.as_ref().is_some_and(|d| ["", bot_id].contains(&text(&d.body, "bot_id")));
    if old.is_none() {
        if tx.query(CONNECTIONS, &Query::new().limit(MAX_BOTS))?.items.len() >= MAX_BOTS {
            return Err(Error::invalid("id", "you have as many bots as one person may have").with_reason("telegram.too_many"));
        }
    } else if !same {
        forget(tx, id)?;
    }
    let mut body = match old.filter(|_| same) {
        Some(d) => d.body,
        None => json!({"enabled": true, "fields": {}, "created": now, "since": now}),
    };
    body["bot"] = i["bot"].clone();
    body["bot_id"] = i["bot_id"].clone();
    body["problem"] = json!("");
    let label = Some(text(&i, "label").trim()).filter(|l| !l.is_empty()).or(body["label"].as_str()).unwrap_or(text(&i, "bot"));
    body["label"] = json!(short(label, NAME_LIMIT));
    if !text(&i, "chat_id").is_empty() {
        body["fields"] = json!({"chat_id": i["chat_id"]});
    }
    if !text(&i, "token").is_empty() {
        let origin = i["origin"].as_str().map(String::from).or_else(|| service(&tx.settings()).map(|s| s.1)).ok_or_else(bad_api)?;
        // another server counts its updates its own way
        if body["origin"].as_str().unwrap_or(API) != origin {
            body.as_object_mut().map(|b| b.remove("offset"));
        }
        tx.set_secret(&secret(id), &format!("{origin} {}", text(&i, "token")))?;
        body["origin"] = json!(origin);
    }
    // a check leaves the word the person may be about to send; a new token starts with a new one
    if text(&body["fields"], "chat_id").is_empty() && (!text(&i, "token").is_empty() || code_of(tx, &body).is_none()) {
        new_code(tx, &mut body);
    }
    let d = tx.put(CONNECTIONS, id, body, Expect::Any)?;
    // what runs under the person's yes (the clock) cannot give a new one for them; the one that stands stays
    let clock = tx.who().via.as_deref().is_some_and(|v| v.starts_with("delegation:"));
    if d.body["enabled"] != false && !(clock && yes_until(tx, &d)?.is_some()) {
        start_reading(tx, &d)?;
    }
    let (status, message) = shown(tx, &d)?;
    Ok(json!({"account": account(&d), "status": status, "message": message}))
}

fn forget(tx: &mut Tx, id: &str) -> Result<()> {
    let d = connection(tx, id)?;
    stop_reading(tx, &d)?;
    tx.delete_secret(&secret(id))?;
    // its chats and messages are part of it and go along
    tx.delete(CONNECTIONS, id)?;
    Ok(())
}

/// Take in one update: move on past it, and keep it when its chat is linked. One commit, so a message is neither lost nor counted twice,
/// whoever else is reading.
fn take(tx: &mut Tx, i: Value) -> Result<Value> {
    let mut d = connection(tx, text(&i, "id"))?;
    let (now, update) = (tx.now(), number(&i, "update"));
    let dropped = Ok(json!({"received": false}));
    let quiet = now - number(&d.body, "moved") > QUIET_MS;
    if d.body["enabled"] == false || (!quiet && d.body["offset"].as_i64().is_some_and(|o| update < o)) {
        return dropped;
    }
    d.body["offset"] = json!(update + 1);
    d.body["moved"] = json!(now);

    let (chat, said) = (text(&i, "chat"), text(&i, "text").trim());
    let mut words = said.split_whitespace();
    let starts = words.next().is_some_and(|w| w == "/start" || w.starts_with("/start@"));
    let code = text(&d.body, "code").to_string();
    if starts && !code.is_empty() && words.next() == Some(&code) && now < number(&d.body, "code_until") {
        d.body["code"] = json!("");
        let own = text(&i, "kind") == "private";
        if own {
            d.body["fields"] = json!({"chat_id": chat});
            d.body["chat_title"] = i["title"].clone();
        } else {
            tx.put(PLACES, &format!("{}:{chat}", d.id), json!({"connection": d.id, "chat": chat, "title": i["title"], "kind": i["kind"]}), Expect::Any)?;
        }
        tx.put(CONNECTIONS, &d.id, d.body, Expect::Any)?;
        let me = Audience::subject(&tx.who().subject);
        tx.emit("telegram.linked", me, json!({"connection": d.id, "chat": chat}))?;
        return Ok(json!({"received": false, "own_chat": own}));
    }

    let own = text(&i, "kind") == "private" && chat == home(&d);
    let linked = own || tx.get(PLACES, &format!("{}:{chat}", d.id))?.is_some();
    // Telegram tells whole seconds
    let press = text(&i, "press");
    let late = press.is_empty() && number(&i, "at") + 999 < d.body["since"].as_i64().or(d.body["created"].as_i64()).unwrap_or(0);
    let key = format!("{}:{chat}:{}", d.id, text(&i, "message"));
    let id = d.id.clone();
    tx.put(CONNECTIONS, &d.id, d.body, Expect::Any)?;
    // a button is the owner's to press, in their own chat
    let empty = if press.is_empty() { said.is_empty() && !i["file"].is_object() } else { !own };
    if !linked || late || empty || tx.get(RECEIVED, &key)?.is_some() {
        return dropped;
    }
    let state = if own && tx.provider("channels").is_some() { "waiting" } else { "kept" };
    let mut kept = json!({"connection": id, "chat": chat, "title": text(&i, "title"), "from": text(&i, "from"), "text": said, "at": number(&i, "at").max(0), "state": state, "changed": now});
    for k in ["topic", "press", "on", "group"] {
        if !text(&i, k).is_empty() {
            kept[k] = i[k].clone();
        }
    }
    if i["file"].is_object() {
        kept["file"] = i["file"].clone();
    }
    if i["forwarded"] == true {
        kept["forwarded"] = json!(true);
    }
    tx.put(RECEIVED, &key, kept, Expect::Absent)?;
    if !press.is_empty() {
        return Ok(json!({"received": true}));
    }
    for old in tx.query(RECEIVED, &Query::new().eq("connection", id.as_str()).desc("at").offset(KEEP).limit(50))?.items {
        if old.body["state"] != "waiting" {
            tx.delete(RECEIVED, &old.id)?;
        }
    }
    let me = Audience::subject(&tx.who().subject);
    tx.emit("telegram.received", me, json!({"item": {"type": "telegram.message", "id": key}, "connection": id, "chat": chat, "at": number(&i, "at").max(0)}))?;
    Ok(json!({"received": true}))
}

/// What one update says, or nothing when it is not a message with words or a file.
fn read(id: &str, u: &Value, now: i64) -> Value {
    let number_of = |v: &Value| v.as_i64().map(|n| n.to_string()).unwrap_or_default();
    let (pressed, ended) = (&u["callback_query"], &u["stopped_message_generation"]);
    if pressed.is_object() || ended.is_object() {
        let (on, press, key) = if pressed.is_object() { (&pressed["message"], text(pressed, "data"), text(pressed, "id").to_string()) } else { (ended, STOP, format!("stop{}", number_of(&u["update_id"]))) };
        let mut out = json!({"id": id, "update": u["update_id"], "chat": number_of(&on["chat"]["id"]), "kind": text(&on["chat"], "type"), "title": "", "from": "", "message": short(&format!("press:{key}"), 100), "at": now, "text": "",
            "press": short(press, 64), "topic": number_of(&on["message_thread_id"]), "on": number_of(&on["message_id"])});
        if text(&out, "chat").is_empty() {
            out["chat"] = json!("0");
        }
        return out;
    }
    let m = if u["message"].is_object() { &u["message"] } else { &u["channel_post"] };
    let chat = &m["chat"];
    let name = |v: &Value| short(["title", "first_name", "username"].iter().map(|k| text(v, k)).find(|s| !s.is_empty()).unwrap_or(""), NAME_LIMIT);
    let said = if text(m, "text").is_empty() { text(m, "caption") } else { text(m, "text") };
    let mut out = json!({"id": id, "update": u["update_id"], "chat": chat["id"].as_i64().unwrap_or(0).to_string(), "kind": text(chat, "type"), "title": name(chat), "from": name(&m["from"]),
        "message": m["message_id"].as_i64().unwrap_or(0).to_string(), "at": number(m, "date") * 1000, "text": fitted(said).0,
        "topic": number_of(&m["message_thread_id"]), "group": short(text(m, "media_group_id"), 60)});
    if let Some(f) = file_in(m) {
        out["file"] = f;
    }
    if m["forward_origin"].is_object() {
        out["forwarded"] = json!(true);
    }
    out
}

/// Fetch what is new and take it in, in Telegram's order.
fn fetch(cx: &Outbound, id: &str) -> Result<u64> {
    let look = cx.call("telegram.look", json!({"id": id}))?;
    if look["read"] != true {
        return Ok(0);
    }
    // nothing is sent, and no error every few seconds: the list is told once
    if look["moved"].is_object() {
        if look["told"] != true {
            tell_list(cx, id);
            cx.call("telegram.trouble", json!({"id": id, "problem": "api_changed"}))?;
        }
        return Ok(0);
    }
    let Some((origin, token)) = kept_token(cx, id)? else { return Ok(0) };
    let from = look["offset"].as_i64().map(|o| format!("&offset={o}")).unwrap_or_default();
    let found = match ask(cx, &origin, &token, "getUpdates", &format!("?timeout=0&limit=50&allowed_updates=%5B%22message%22%2C%22channel_post%22%2C%22callback_query%22%2C%22stopped_message_generation%22%5D{from}"), None) {
        Ok(Some(v)) => v,
        Ok(None) => return Err(unreachable()),
        Err(e) => {
            for (reason, problem) in [("telegram.needs_key", "needs_key"), ("telegram.webhook", "webhook")] {
                if is(&e, reason) {
                    match problem {
                        "needs_key" => dead_token(cx, id)?,
                        _ => {
                            cx.call("telegram.trouble", json!({"id": id, "problem": problem}))?;
                        }
                    }
                    return Ok(0);
                }
            }
            return Err(e);
        }
    };
    if look["trouble"] == true {
        cx.call("telegram.trouble", json!({"id": id, "problem": ""}))?;
    }
    if look["told"] == true {
        tell_list(cx, id);
    }
    let mut updates: Vec<&Value> = found.as_array().into_iter().flatten().filter(|u| u["update_id"].is_i64()).collect();
    updates.sort_by_key(|u| u["update_id"].as_i64());
    let (mut received, mut linked) = (0, false);
    for u in updates {
        let took = cx.call("telegram.take", read(id, u, cx.now()))?;
        // the button stops waiting at once, whatever its press comes to
        if let Some(press) = u["callback_query"]["id"].as_str() {
            let _ = ask(cx, &origin, &token, "answerCallbackQuery", "", Some(json!({"callback_query_id": press})));
        }
        received += u64::from(took["received"] == true);
        linked |= took["own_chat"] == true;
    }
    if linked {
        tell_list(cx, id);
    }
    Ok(received)
}

/// Hand on what waits, each message marked first: one whose end was lost may have been acted on, so it is shown and never handed on again.
fn hand_on(cx: &Outbound, id: &str) -> Result<u64> {
    let mut n = 0;
    while cx.provider("channels").is_some() {
        let next = cx.call("telegram.next", json!({"id": id}))?;
        if next["message"].is_null() {
            break;
        }
        let mut said = json!({"kind": "telegram", "id": id, "text": short(text(&next, "text"), HAND_ON)});
        for (k, from) in [("topic", "topic"), ("press", "press"), ("message", "on")] {
            if !text(&next, from).is_empty() {
                said[k] = next[from].clone();
            }
        }
        if next["files"].as_array().is_some_and(|f| !f.is_empty()) {
            said["files"] = next["files"].clone();
        }
        // somebody else's words: said only when it is so, for a list of channels that does not know of it
        if next["forwarded"] == true {
            said["forwarded"] = json!(true);
        }
        let state = match cx.import("channels", "channels.receive", said) {
            Ok(r) if r["handled"] == true => "handled",
            Ok(_) => "not_handled",
            Err(_) => "failed",
        };
        cx.call("telegram.settle", json!({"message": next["message"], "state": state}))?;
        n += 1;
    }
    Ok(n)
}

fn connect(cx: &Outbound, id: &str, label: &str, fields: &Value) -> Result<Value> {
    let token = text(fields, "token").trim();
    if !token_ok(token) {
        return Err(bad_token());
    }
    let origin = service(&cx.settings()).ok_or_else(bad_api)?.1;
    let me = match ask(cx, &origin, token, "getMe", "", None) {
        Ok(Some(me)) => me,
        Ok(None) => return Err(unreachable()),
        Err(e) if is(&e, "telegram.needs_key") => return Err(bad_token()),
        Err(e) => return Err(e),
    };
    let mut i = json!({"id": id, "token": token, "origin": origin, "label": label, "bot": short(text(&me, "username"), NAME_LIMIT), "bot_id": me["id"].to_string()});
    let chat = text(fields, "chat_id").trim();
    if !chat.is_empty() {
        i["chat_id"] = json!(chat);
    }
    cx.call("telegram.keep", i)
}

/// A bot of the person's and the chat it writes to, with what opens the way there.
struct Desk {
    id: String,
    chat: String,
    origin: String,
    token: String,
}

fn desk(cx: &Outbound, i: &Value) -> Result<Desk> {
    let mut asked = json!({});
    for k in ["id", "chat"] {
        if i[k].is_string() {
            asked[k] = i[k].clone();
        }
    }
    let to = cx.call("telegram.target", asked)?;
    let (origin, token) = kept_token(cx, text(&to, "id"))?.ok_or_else(needs_key)?;
    Ok(Desk { id: text(&to, "id").into(), chat: text(&to, "chat").into(), origin, token })
}

/// A number of Telegram's, which travels here as text.
fn whole(i: &Value, k: &str) -> Result<i64> {
    text(i, k).parse().map_err(|_| Error::invalid(k, "is a number that Telegram gave"))
}

fn topic(body: &mut Value, i: &Value) -> Result<()> {
    if !text(i, "topic").is_empty() {
        body["message_thread_id"] = json!(whole(i, "topic")?);
    }
    Ok(())
}

/// Rows of buttons as Telegram takes them. One that has neither a press nor an address is left out.
fn keyboard(rows: &Value) -> Value {
    let button = |b: &Value| {
        let mut out = json!({"text": b["title"]});
        match (text(b, "press"), text(b, "url")) {
            ("", "") => return None,
            ("", url) => out["url"] = json!(url),
            (press, _) => out["callback_data"] = json!(press),
        }
        if !text(b, "style").is_empty() {
            out["style"] = b["style"].clone();
        }
        Some(out)
    };
    let rows: Vec<Vec<Value>> = rows.as_array().into_iter().flatten().map(|r| r.as_array().into_iter().flatten().filter_map(button).collect::<Vec<_>>()).filter(|r| !r.is_empty()).collect();
    json!({"inline_keyboard": rows})
}

/// As many bytes as fit, never half a letter.
fn within(s: &str, bytes: usize) -> &str {
    let mut end = s.len().min(bytes);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

impl Desk {
    fn ask(&self, cx: &Outbound, method: &str, body: Value) -> Result<Value> {
        self.told(cx, ask(cx, &self.origin, &self.token, method, "", Some(body)))
    }

    /// What came of it; a token that no longer holds is written down.
    fn told(&self, cx: &Outbound, r: Result<Option<Value>>) -> Result<Value> {
        match r {
            Ok(Some(v)) => Ok(v),
            Ok(None) => Err(fail(Category::Internal, "telegram.unsure", "Telegram did not answer, so it may have been done")),
            Err(e) => {
                if is(&e, "telegram.needs_key") {
                    let _ = dead_token(cx, &self.id);
                } else if is(&e, "telegram.api_changed") || is(&e, "telegram.bad_api") {
                    tell_list(cx, &self.id);
                }
                Err(e)
            }
        }
    }

    /// Words with their formatting, by `rich`; what Telegram cannot read as formatting goes out as it is written, by `plain`.
    /// Answers what Telegram said, and whether the end was left out.
    fn write(&self, cx: &Outbound, rich: &str, plain: &str, mut body: Value, i: &Value, said: &str) -> Result<(Value, bool)> {
        if i["buttons"].is_array() {
            body["reply_markup"] = keyboard(&i["buttons"]);
        }
        if i["markdown"] == true && !said.is_empty() {
            let mut b = body.clone();
            let fits = within(said, RICH_LIMIT);
            b["rich_message"] = json!({"markdown": fits});
            match self.ask(cx, rich, b) {
                Err(e) if is(&e, "telegram.refused") => {}
                r => return r.map(|v| (v, fits.len() < said.len())),
            }
        }
        let (fits, cut) = fitted(said);
        body["text"] = json!(fits);
        self.ask(cx, plain, body).map(|v| (v, cut))
    }
}

fn send(cx: &Outbound, i: Value) -> Result<Value> {
    let at = desk(cx, &i)?;
    let title = text(&i, "title");
    let head = if i["markdown"] == true && !title.is_empty() { format!("**{title}**\n") } else { title.to_string() };
    let parts: Vec<&str> = [head.as_str(), text(&i, "text"), text(&i, "link")].into_iter().filter(|s| !s.is_empty()).collect();
    let mut body = json!({"chat_id": at.chat});
    topic(&mut body, &i)?;
    match at.write(cx, "sendRichMessage", "sendMessage", body, &i, &parts.join("\n")) {
        Ok((m, cut)) => Ok(json!({"ok": true, "message": m["message_id"].to_string(), "cut": cut})),
        Err(e) => Err(not_sent(e)),
    }
}

/// A form with these words and one file.
fn form(boundary: &str, words: &[(&str, String)], field: &str, name: &str, mime: &str, bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + 1000);
    for (k, v) in words {
        out.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n").as_bytes());
    }
    out.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"{name}\"\r\nContent-Type: {mime}\r\n\r\n").as_bytes());
    out.extend_from_slice(bytes);
    out.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    out
}

/// Send a file as what it is: a picture is shown, a voice note is played, and what Telegram does not take as one of those is a document.
fn send_file(cx: &Outbound, i: Value) -> Result<Value> {
    let bad = |say: &str| fail(Category::Invalid, "telegram.bad_file", say);
    let mime = text(&i, "mime").split(';').next().unwrap_or("").trim().to_lowercase();
    if !mime_ok(&mime) {
        return Err(bad("That is not a type of file"));
    }
    let bytes = STANDARD.decode(text(&i, "data")).ok().filter(|b| !b.is_empty()).ok_or_else(|| bad("The file is empty or not in base64"))?;
    if bytes.len() > FILE_LIMIT {
        return Err(too_big());
    }
    let at = desk(cx, &i)?;
    let name = plain_name(text(&i, "name"));
    let mut words = vec![("chat_id", at.chat.clone())];
    if !text(&i, "topic").is_empty() {
        words.push(("message_thread_id", whole(&i, "topic")?.to_string()));
    }
    let caption = fitted_to(text(&i, "text").trim(), CAPTION_LIMIT).0;
    if !caption.is_empty() {
        words.push(("caption", caption));
    }
    let shown = match mime.as_str() {
        "image/png" | "image/jpeg" | "image/webp" if bytes.len() <= PHOTO_LIMIT => Some(("sendPhoto", "photo")),
        "audio/ogg" | "audio/mpeg" | "audio/mp4" if i["voice"] == true => Some(("sendVoice", "voice")),
        _ => None,
    };
    let boundary = format!("----nuah{}", cx.new_id());
    let go = |(method, field): (&str, &str)| at.told(cx, ask_with(cx, &at.origin, &at.token, method, "", Some((format!("multipart/form-data; boundary={boundary}"), form(&boundary, &words, field, &name, &mime, &bytes)))));
    let sent = match shown.map(go) {
        // too wide to show, or the person takes no voice notes
        Some(Err(e)) if is(&e, "telegram.refused") => go(("sendDocument", "document")),
        Some(r) => r,
        None => go(("sendDocument", "document")),
    };
    sent.map(|m| json!({"ok": true, "message": m["message_id"].to_string()})).map_err(not_sent)
}

fn not_sent(e: Error) -> Error {
    match e.reason.as_deref() {
        Some("telegram.unsure") => fail(Category::Internal, "telegram.unsure", "Telegram did not answer, so the message may have been sent"),
        Some("telegram.needs_key" | "telegram.api_changed" | "telegram.bad_api") => e,
        _ => fail(Category::Invalid, "telegram.send_failed", &e.message),
    }
}

/// Read every bot that is due, each on a thread of its own, so a slow one holds up no other.
fn tick(core: &Core, busy: &Arc<Mutex<BTreeSet<String>>>) {
    let Ok(list) = core.call_as_self("telegram.watching", json!({})) else { return };
    for w in list["watch"].as_array().into_iter().flatten() {
        let bot = text(w, "bot").to_string();
        {
            let mut b = busy.lock().unwrap();
            if b.len() >= MAX_ACTIVE || !b.insert(bot.clone()) {
                continue;
            }
        }
        let (core, mine, w, key) = (core.clone(), busy.clone(), w.clone(), bot.clone());
        let started = std::thread::Builder::new().name("nuah-telegram-bot".into()).spawn(move || {
            if let Err(e) = core.call_delegated(text(&w, "delegation"), "telegram.poll", json!({"id": w["connection"]})) {
                if e.key.starts_with("kernel.delegation_") || e.category == Category::Unauthenticated {
                    let _ = core.call_as_self("telegram.drop", json!({"bot": key, "delegation": w["delegation"]}));
                }
            }
            mine.lock().unwrap().remove(&key);
        });
        if started.is_err() {
            busy.lock().unwrap().remove(&bot);
        }
    }
}

struct Reader {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
    busy: Arc<Mutex<BTreeSet<String>>>,
}
impl Service for Reader {
    fn stop(mut self: Box<Self>) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        let started = std::time::Instant::now();
        while !self.busy.lock().unwrap().is_empty() && started.elapsed() < std::time::Duration::from_secs(2) {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

pub struct Telegram;

impl Plugin for Telegram {
    fn manifest(&self) -> Manifest {
        manifest::manifest()
    }

    fn bind(&self, b: &mut Bindings) {
        b.provide("channels.kind", |tx, _| {
            let mut list = vec![];
            for d in tx.query(CONNECTIONS, &Query::new().asc("created").limit(MAX_BOTS))?.items {
                list.push(json!({"id": d.id, "label": d.body["label"], "enabled": d.body["enabled"] != false && !home(&d).is_empty()}));
            }
            Ok(json!({"kind": "telegram", "title": "Telegram", "description": "Your own Telegram bot writes to you, and you can answer it", "inbound": true, "buttons": true, "connections": list,
                "words": {"title": {"en": "Telegram", "ar": "تلغرام"}, "description": {"en": "Your own Telegram bot writes to you, and you can answer it", "ar": "روبوتك في تلغرام يكتب إليك، ويمكنك أن تجيبه"}},
                "fields": [
                    {"name": "token", "label": "Bot token", "secret": true, "required": true, "help": "From @BotFather when you create the bot",
                        "words": {"label": {"en": "Bot token", "ar": "رمز الروبوت"}, "help": {"en": "From @BotFather when you create the bot", "ar": "من @BotFather عندما تنشئ الروبوت"}}},
                    {"name": "chat_id", "label": "Chat id", "secret": false, "required": false, "help": "Leave it empty and press Start in your bot, or give your chat's number",
                        "words": {"label": {"en": "Chat id", "ar": "رقم المحادثة"}, "help": {"en": "Leave it empty and press Start in your bot, or give your chat's number", "ar": "اتركه فارغًا واضغط «ابدأ» في روبوتك، أو أعطِ رقم محادثتك"}}}],
                "ops": {"add": "telegram.add", "update": "telegram.update", "remove": "telegram.remove", "send": "telegram.send"}}))
        });
        b.provide("actions.action", |_, _| Ok(json!({})));
        b.provide("connections.kind", |_, _| Ok(json!({})));

        b.op("telegram.list", |tx, _| {
            let mut out = vec![];
            for d in tx.query(CONNECTIONS, &Query::new().asc("created").limit(MAX_BOTS))?.items {
                let (state, message) = state(tx, &d)?;
                let mut chats = vec![];
                if !home(&d).is_empty() {
                    chats.push(json!({"id": home(&d), "title": text(&d.body, "chat_title"), "kind": "private"}));
                }
                chats.extend(places(tx, &d.id)?.iter().map(|p| json!({"id": p.body["chat"], "title": text(&p.body, "title"), "kind": text(&p.body, "kind")})));
                let mut v = json!({"id": d.id, "label": d.body["label"], "account": account(&d), "state": state, "message": message, "chats": chats});
                if let Some(until) = yes_until(tx, &d)? {
                    v["until"] = json!(until);
                }
                out.push(v);
            }
            Ok(json!({"connections": out}))
        });
        b.outbound("telegram.connect", |cx, i| connect(cx, text(&i, "id"), text(&i["fields"], "label"), &i["fields"]));
        b.outbound("telegram.add", |cx, i| {
            let id = cx.new_id();
            let label = if text(&i, "label").is_empty() { text(&i["fields"], "label") } else { text(&i, "label") };
            let mut out = connect(cx, &id, label, &i["fields"])?;
            out["id"] = json!(id);
            Ok(out)
        });
        b.outbound("telegram.check", |cx, i| {
            let id = text(&i, "id");
            // read first: a connection of someone else is not there
            let look = cx.call("telegram.look", json!({"id": id}))?;
            if look["moved"].is_object() {
                return Ok(look["moved"].clone());
            }
            let gone = |cx: &Outbound| -> Result<Value> {
                cx.call("telegram.trouble", json!({"id": id, "problem": "needs_key"}))?;
                Ok(json!({"account": "", "status": "needs_key", "message": "Telegram no longer accepts this bot's token. Connect it again with a new one."}))
            };
            let Some((origin, token)) = kept_token(cx, id)? else { return gone(cx) };
            match ask(cx, &origin, &token, "getMe", "", None) {
                Ok(Some(me)) => cx.call("telegram.keep", json!({"id": id, "bot": short(text(&me, "username"), NAME_LIMIT), "bot_id": me["id"].to_string()})),
                Ok(None) => Err(unreachable()),
                Err(e) if is(&e, "telegram.needs_key") => gone(cx),
                Err(e) => Err(e),
            }
        });
        b.op("telegram.keep", keep);
        b.op("telegram.link", |tx, i| {
            let mut d = connection(tx, text(&i, "id"))?;
            let out = new_code(tx, &mut d.body);
            tx.put(CONNECTIONS, &d.id, d.body, Expect::Any)?;
            Ok(out)
        });
        b.op("telegram.unlink", |tx, i| {
            let (mut d, chat) = (connection(tx, text(&i, "id"))?, text(&i, "chat"));
            if home(&d) == chat {
                d.body["fields"] = json!({});
                d.body["chat_title"] = json!("");
                tx.put(CONNECTIONS, &d.id, d.body, Expect::Any)?;
            } else if !tx.delete(PLACES, &format!("{}:{chat}", d.id))? {
                return Err(Error::not_found("chat"));
            }
            for m in tx.query(RECEIVED, &Query::new().eq("connection", d.id.as_str()).eq("chat", chat).limit(KEEP * 2))?.items {
                tx.delete(RECEIVED, &m.id)?;
            }
            Ok(json!({"ok": true}))
        });
        b.op("telegram.update", |tx, i| {
            let mut d = connection(tx, text(&i, "id"))?;
            if !text(&i, "label").trim().is_empty() {
                d.body["label"] = json!(text(&i, "label").trim());
            }
            let turned = i["enabled"].as_bool().filter(|on| *on != (d.body["enabled"] != false));
            if let Some(on) = turned {
                d.body["enabled"] = json!(on);
                if on {
                    d.body["since"] = json!(tx.now());
                }
            }
            let d = tx.put(CONNECTIONS, &d.id, d.body, Expect::Any)?;
            match turned {
                // one from before bots were counted is read again once it is checked
                Some(true) if !text(&d.body, "bot_id").is_empty() => start_reading(tx, &d)?,
                Some(false) => stop_reading(tx, &d)?,
                _ => {}
            }
            Ok(json!({"id": d.id}))
        });
        b.op("telegram.remove", |tx, i| {
            forget(tx, text(&i, "id"))?;
            Ok(json!({"ok": true}))
        });
        b.op("telegram.target", |tx, i| {
            let d = match text(&i, "id") {
                "" => {
                    let all = tx.query(CONNECTIONS, &Query::new().asc("created").limit(MAX_BOTS))?.items;
                    let works = |d: &&Doc| d.body["enabled"] != false && text(&d.body, "problem") != "needs_key" && misaddressed(tx, d).is_none() && !home(d).is_empty();
                    all.iter().find(works).or(all.first()).cloned().ok_or_else(|| fail(Category::NotFound, "telegram.not_connected", "You have no Telegram bot connected"))?
                }
                id => connection(tx, id)?,
            };
            if d.body["enabled"] == false {
                return Err(fail(Category::Conflict, "telegram.off", "This bot is switched off"));
            }
            let chat = match text(&i, "chat") {
                "" if home(&d).is_empty() => return Err(fail(Category::Conflict, "telegram.needs_chat", "Link your chat first")),
                "" => home(&d),
                c if c == home(&d) || tx.get(PLACES, &format!("{}:{c}", d.id))?.is_some() => c,
                _ => return Err(fail(Category::NotFound, "telegram.unknown_chat", "That chat is not linked to this bot")),
            };
            Ok(json!({"id": d.id, "chat": chat}))
        });
        b.outbound("telegram.send", |cx, i| send(cx, i));
        b.outbound("telegram.file.send", |cx, i| send_file(cx, i));
        b.op("telegram.file.look", |tx, i| {
            let d = tx.get(RECEIVED, text(&i, "file"))?.filter(|d| d.body["file"].is_object()).ok_or_else(|| Error::not_found("file"))?;
            Ok(json!({"connection": d.body["connection"], "chat": d.body["chat"], "file": d.body["file"]}))
        });
        b.outbound("telegram.file.get", |cx, i| {
            let it = cx.call("telegram.file.look", json!({"file": i["file"]}))?;
            let f = &it["file"];
            if number(f, "size") as usize > FILE_LIMIT {
                return Err(too_big());
            }
            let at = desk(cx, &json!({"id": it["connection"], "chat": it["chat"]}))?;
            let named = at.ask(cx, "getFile", json!({"file_id": f["file_id"]}))?;
            let bytes = bytes_of(cx, &at.origin, &at.token, text(&named, "file_path"))?;
            Ok(json!({"name": f["name"], "mime": f["mime"], "data": STANDARD.encode(bytes)}))
        });
        b.outbound("telegram.edit", |cx, i| {
            let at = desk(cx, &i)?;
            let on = json!({"chat_id": at.chat, "message_id": whole(&i, "message")?});
            at.write(cx, "editMessageText", "editMessageText", on, &i, text(&i, "text"))?;
            Ok(json!({"ok": true}))
        });
        b.outbound("telegram.draft", |cx, i| {
            let at = desk(cx, &i)?;
            let mut on = json!({"chat_id": whole(&json!({"chat": at.chat}), "chat")?, "draft_id": i["draft"], "can_stop": i["can_stop"] == true});
            topic(&mut on, &i)?;
            at.write(cx, "sendRichMessageDraft", "sendMessageDraft", on, &i, text(&i, "text"))?;
            Ok(json!({"ok": true}))
        });
        b.outbound("telegram.topic.open", |cx, i| {
            let at = desk(cx, &i)?;
            let make = || at.ask(cx, "createForumTopic", json!({"chat_id": at.chat, "name": short(text(&i, "name"), 128)}));
            let made = match make() {
                // a new bot has topics switched off; its owner asked for one now
                Err(e) if is(&e, "telegram.refused") => {
                    at.ask(cx, "setMySettings", json!({"has_topics_enabled": true}))?;
                    make()?
                }
                r => r?,
            };
            Ok(json!({"topic": made["message_thread_id"].as_i64().ok_or_else(unreachable)?.to_string()}))
        });
        b.outbound("telegram.topic.rename", |cx, i| {
            let at = desk(cx, &i)?;
            at.ask(cx, "editForumTopic", json!({"chat_id": at.chat, "message_thread_id": whole(&i, "topic")?, "name": short(text(&i, "name"), 128)}))?;
            Ok(json!({"ok": true}))
        });
        b.outbound("telegram.commands.set", |cx, i| {
            let at = desk(cx, &i)?;
            let named = |c: &Value| text(c, "command").bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
            if !i["commands"].as_array().is_some_and(|all| all.iter().all(named)) {
                return Err(Error::invalid("commands", "are written with small letters, digits and _"));
            }
            at.ask(cx, "setMyCommands", json!({"commands": i["commands"], "scope": {"type": "chat", "chat_id": at.chat}}))?;
            Ok(json!({"ok": true}))
        });
        b.op("telegram.messages", |tx, i| {
            let mut q = Query::new().desc("at").limit(i["limit"].as_u64().unwrap_or(30) as usize);
            for (k, f) in [("id", "connection"), ("chat", "chat")] {
                if !text(&i, k).is_empty() {
                    q = q.eq(f, text(&i, k));
                }
            }
            let now = tx.now();
            let list: Vec<Value> = tx.query(RECEIVED, &q)?.items.iter().filter(|d| text(&d.body, "press").is_empty()).map(|d| {
                let b = &d.body;
                let lost = b["state"] == "handing" && now - number(b, "changed") > LOST_MS;
                let mut m = json!({"id": d.id, "connection": b["connection"], "chat": b["chat"], "title": text(b, "title"), "from": text(b, "from"), "text": b["text"], "at": b["at"], "state": if lost { json!("unknown") } else { b["state"].clone() }});
                if b["file"].is_object() {
                    m["file"] = file_shown(&d.id, &b["file"]);
                }
                m
            }).collect();
            Ok(json!({"messages": list}))
        });

        b.op("telegram.state", |tx, i| {
            let (state, message) = shown(tx, &connection(tx, text(&i, "id"))?)?;
            let status = match state {
                "off" => "paused",
                "needs_yes" => "expired",
                s => s,
            };
            Ok(json!({"status": status, "message": message}))
        });
        b.op("telegram.look", |tx, i| {
            let d = connection(tx, text(&i, "id"))?;
            let problem = text(&d.body, "problem");
            let mut out = json!({"read": d.body["enabled"] != false && problem != "needs_key", "trouble": !problem.is_empty(), "told": problem == "api_changed"});
            if let Some((status, message)) = misaddressed(tx, &d) {
                out["moved"] = json!({"account": account(&d), "status": status, "message": message});
            }
            if let Some(o) = d.body["offset"].as_i64().filter(|_| tx.now() - number(&d.body, "moved") <= QUIET_MS) {
                out["offset"] = json!(o);
            }
            Ok(out)
        });
        b.outbound("telegram.poll", |cx, i| {
            let id = text(&i, "id");
            let received = fetch(cx, id);
            // what an earlier look left goes on, also while Telegram is away
            let handed = hand_on(cx, id)?;
            Ok(json!({"received": received?, "handed": handed}))
        });
        b.op("telegram.take", take);
        b.op("telegram.next", |tx, i| {
            let d = connection(tx, text(&i, "id"))?;
            if d.body["enabled"] == false {
                return Ok(json!({}));
            }
            let now = tx.now();
            for mut m in tx.query(RECEIVED, &Query::new().eq("connection", d.id.as_str()).eq("state", "waiting").asc("at").limit(KEEP * 2))?.items {
                let mut together = vec![];
                if !text(&m.body, "group").is_empty() {
                    together = tx.query(RECEIVED, &Query::new().eq("connection", d.id.as_str()).eq("state", "waiting").asc("at").limit(KEEP * 2))?.items;
                    together.retain(|o| o.id != m.id && o.body["group"] == m.body["group"] && o.body["chat"] == m.body["chat"]);
                    // the rest may still be on its way
                    if together.iter().chain([&m]).any(|o| now - number(&o.body, "changed") < TOGETHER_MS) {
                        return Ok(json!({}));
                    }
                }
                // a "yes" from days ago answers a question nobody asks any more
                let old = now - number(&m.body, "at") > DAY_MS;
                m.body["state"] = json!(if old { "not_handled" } else { "handing" });
                m.body["changed"] = json!(now);
                tx.put(RECEIVED, &m.id, m.body.clone(), Expect::Any)?;
                if !old {
                    let mut said = m.body["text"].clone();
                    let mut files: Vec<Value> = m.body["file"].is_object().then(|| file_shown(&m.id, &m.body["file"])).into_iter().collect();
                    let forwarded = together.iter().chain([&m]).any(|o| o.body["forwarded"] == true);
                    for mut o in together {
                        if said == "" {
                            said = o.body["text"].clone();
                        }
                        files.push(file_shown(&o.id, &o.body["file"]));
                        o.body["state"] = json!("handing");
                        o.body["changed"] = json!(now);
                        tx.put(RECEIVED, &o.id, o.body, Expect::Any)?;
                    }
                    files.truncate(10);
                    return Ok(json!({"message": m.id, "text": said, "files": files, "topic": text(&m.body, "topic"), "press": text(&m.body, "press"), "on": text(&m.body, "on"), "forwarded": forwarded}));
                }
            }
            Ok(json!({}))
        });
        b.op("telegram.settle", |tx, i| {
            if let Some(mut m) = tx.get(RECEIVED, text(&i, "message"))?.filter(|m| m.body["state"] == "handing") {
                let now = tx.now();
                let mut all = vec![];
                if !text(&m.body, "group").is_empty() {
                    all = tx.query(RECEIVED, &Query::new().eq("connection", text(&m.body, "connection")).eq("state", "handing").limit(KEEP))?.items;
                    all.retain(|o| o.id != m.id && o.body["group"] == m.body["group"]);
                }
                m.body["state"] = i["state"].clone();
                m.body["changed"] = json!(now);
                tx.put(RECEIVED, &m.id, m.body, Expect::Any)?;
                for mut o in all {
                    o.body["state"] = i["state"].clone();
                    o.body["changed"] = json!(now);
                    tx.put(RECEIVED, &o.id, o.body, Expect::Any)?;
                }
            }
            Ok(json!({"ok": true}))
        });
        b.op("telegram.trouble", |tx, i| {
            let mut d = connection(tx, text(&i, "id"))?;
            if text(&d.body, "problem") != text(&i, "problem") {
                d.body["problem"] = i["problem"].clone();
                let d = tx.put(CONNECTIONS, &d.id, d.body, Expect::Any)?;
                if text(&i, "problem") == "needs_key" {
                    stop_reading(tx, &d)?;
                }
            }
            Ok(json!({"ok": true}))
        });
        b.op("telegram.watching", |tx, _| {
            let all = tx.query(WATCH, &Query::new().limit(5000))?.items;
            Ok(json!({"watch": all.iter().filter(|d| d.body["connection"].is_string()).map(|d| json!({"bot": d.id, "connection": d.body["connection"], "delegation": d.body["delegation"]})).collect::<Vec<_>>()}))
        });
        b.op("telegram.drop", |tx, i| {
            // checked again in between: that is a new yes
            if tx.get(WATCH, text(&i, "bot"))?.is_some_and(|w| w.body["delegation"] == i["delegation"]) {
                tx.delete(WATCH, text(&i, "bot"))?;
            }
            Ok(json!({"ok": true}))
        });
    }

    fn serve(&self, ctx: ServiceContext) -> Result<Option<Box<dyn Service>>> {
        let wait = std::time::Duration::from_secs(ctx.settings["poll_seconds"].as_u64().unwrap_or(1).max(1));
        let (stop, busy) = (Arc::new(AtomicBool::new(false)), Arc::<Mutex<BTreeSet<String>>>::default());
        let (flag, held, core) = (stop.clone(), busy.clone(), ctx.core);
        let handle = std::thread::Builder::new()
            .name("nuah-telegram".into())
            .spawn(move || {
                while !flag.load(Ordering::SeqCst) {
                    tick(&core, &held);
                    let looked = std::time::Instant::now();
                    while !flag.load(Ordering::SeqCst) && looked.elapsed() < wait {
                        std::thread::sleep(std::time::Duration::from_millis(50));
                    }
                }
            })
            .map_err(|e| Error::internal(format!("cannot start reading Telegram: {e}")))?;
        Ok(Some(Box::new(Reader { stop, handle: Some(handle), busy })))
    }
}
