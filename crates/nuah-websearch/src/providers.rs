// SPDX-License-Identifier: Apache-2.0
//! The providers that come with the search, each a plugin of its own: Tavily and Brave with a key, Exa's and Parallel's public servers
//! without. They only fetch and read an answer; checking the question and cleaning the pages is the search's own work.
use crate::{obj, text};
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::Arc;

const PROTOCOL: &str = "2025-03-26";
const KEY: &str = "key";

pub struct Spec {
    /// The id at the point; the plugin is `@nuah/websearch-<id>`.
    pub id: &'static str,
    pub title: &'static str,
    pub about: &'static str,
    pub key: bool,
    /// The list price of one search in US dollars.
    pub price: f64,
    ask: fn(&Outbound, &Fail, &str, &str, u64) -> Result<Vec<Value>>,
}

pub static SPECS: [Spec; 4] = [
    Spec { id: "tavily", title: "Tavily", about: "Search the web through Tavily, with a key from Tavily", key: true, price: 0.008, ask: tavily },
    Spec { id: "brave", title: "Brave", about: "Search the web through the Brave Search API, with a key from Brave", key: true, price: 0.005, ask: brave },
    Spec { id: "exa", title: "Exa (free server)", about: "Search the web through Exa's public server: no key, limited in how often", key: false, price: 0.0, ask: exa },
    Spec { id: "parallel", title: "Parallel (free server)", about: "Search the web through Parallel's public server: no key, limited in how often", key: false, price: 0.0, ask: parallel },
];

pub struct Provider(pub &'static Spec);

/// Every provider this crate brings, as plugins.
pub fn provider_plugins() -> Vec<Arc<dyn Plugin>> {
    SPECS.iter().map(|s| Arc::new(Provider(s)) as Arc<dyn Plugin>).collect()
}

/// Failures under the provider's own namespace.
struct Fail(String);
impl Fail {
    fn with(&self, why: &str) -> Error {
        Error::reason(Category::Unsupported, &format!("{}.{why}", self.0), "The search provider did not answer")
    }
}

impl Plugin for Provider {
    fn manifest(&self) -> Manifest {
        let s = self.0;
        let ns = format!("websearch-{}", s.id);
        let find = format!("{ns}.find");
        let price = json!({"amount": s.price, "currency": "USD"});
        let any = json!({"type": "array", "items": {"type": "object", "additionalProperties": true}});
        let cost = obj(json!({"amount": {"type": "number"}, "currency": {"type": "string"}}), &["amount", "currency"]);
        let mut reasons = json!({format!("{ns}.key_refused"): "The provider refused the request", format!("{ns}.rate_limited"): "The provider is busy or over its limit", format!("{ns}.unreachable"): "The provider cannot be reached", format!("{ns}.moved"): "The provider sent us on to another address", format!("{ns}.bad_answer"): "The provider's answer was not understood"});
        if s.key {
            reasons[format!("{ns}.no_key")] = json!("There is no key yet");
        }
        let mut m = json!({
            "manifest": 2, "id": format!("@nuah/{ns}"), "publisher": "nuah", "version": "0.1.0", "name": format!("Web search: {}", s.title), "namespaces": [ns],
            "description": s.about,
            "requires": {"capabilities": ["net"], "extension_points": ["websearch.provider@^1"]},
            "provides": [{"extension_point": "websearch.provider", "operations": [find], "data": {"id": s.id, "title": s.title, "needs_key": s.key, "op": find, "price": price}}],
            "operations": {find.clone(): {"kind": "outbound", "permission": "websearch.provide", "description": format!("Ask {} (used by the web search)", s.title),
                "input": obj(json!({"q": {"type": "string", "minLength": 1, "maxLength": crate::QUESTION}, "limit": {"type": "integer", "minimum": 1, "maximum": crate::RESULTS}}), &["q", "limit"]),
                "output": obj(json!({"items": any, "cost": cost}), &["items", "cost"]),
                "effects": {"changes": "Nothing here", "external": format!("Sends the question to {}", s.title), "cost": format!("About ${}", s.price), "recovery": "irreversible", "retry": "unsafe", "cancel": "finishes"},
                "reasons": reasons}}
        });
        if s.key {
            let (keep, state) = (format!("{ns}.key"), format!("{ns}.state"));
            m["requires"]["capabilities"] = json!(["net", "secrets"]);
            m["provides"][0]["operations"] = json!([find, keep]);
            m["provides"][0]["data"]["key_op"] = json!(keep);
            m["data"] = json!({"schema": {"version": 1, "collections": {state: {"type": "object", "x-refs": "complete", "description": "Whether there is a key; the key itself is sealed elsewhere", "required": ["ready"], "properties": {"ready": {"type": "boolean"}}}}}});
            m["operations"][keep.as_str()] = json!({"kind": "command", "permission": "websearch.provide", "description": "Keep the key, or forget it with null (used by the web search)",
                "input": obj(json!({"key": {"type": ["string", "null"], "maxLength": 500}}), &["key"]), "output": obj(json!({}), &[]),
                "effects": {"changes": "Replaces or forgets the key", "recovery": "irreversible", "retry": "safe"}});
        }
        serde_json::from_value(m).expect("a valid manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        let s = self.0;
        let ns = format!("websearch-{}", s.id);
        let state = format!("{ns}.state");
        let fail = Fail(ns.clone());
        b.outbound(&format!("{ns}.find"), move |cx, i| {
            // the key is kept for the search plugin, which is who asks; so it is one key for the instance, not one for each person
            let key = if s.key { cx.secret(KEY)?.ok_or_else(|| fail.with("no_key"))? } else { String::new() };
            let items = (s.ask)(cx, &fail, &key, text(&i, "q"), i["limit"].as_u64().unwrap_or(1))?;
            Ok(json!({"items": items, "cost": {"amount": s.price, "currency": "USD"}}))
        });
        if !s.key {
            b.provide("websearch.provider", |_, _| Ok(json!({"ready": true})));
            return;
        }
        let kept = state.clone();
        b.provide("websearch.provider", move |tx, _| Ok(json!({"ready": tx.get(&kept, KEY)?.is_some_and(|d| d.body["ready"] == true)})));
        b.op(&format!("{ns}.key"), move |tx, i| {
            match i["key"].as_str().map(str::trim) {
                // it goes into a header
                Some(k) if k.is_empty() || !k.chars().all(|c| c.is_ascii_graphic()) => return Err(Error::invalid("key", "is not a key")),
                Some(k) => tx.set_secret(KEY, k)?,
                None => {
                    tx.delete_secret(KEY)?;
                }
            }
            tx.put(&state, KEY, json!({"ready": i["key"].is_string()}), Expect::Any)?;
            Ok(json!({}))
        });
    }
}

fn send(cx: &Outbound, fail: &Fail, mut req: NetRequest, body: Option<Value>) -> Result<NetResponse> {
    if let Some(b) = body {
        req = req.header("content-type", "application/json");
        req.method = "POST".into();
        req.body = Some(b.to_string().into_bytes());
    }
    req.max_bytes = 2 << 20;
    req.timeout_ms = 30_000;
    let r = cx.net()?.fetch(&req).map_err(|_| fail.with("unreachable"))?;
    stayed(fail, &req.url, &r)?;
    match r.status {
        200..=299 => Ok(r),
        401 | 403 => Err(fail.with("key_refused")),
        429 => Err(fail.with("rate_limited")),
        400..=499 => Err(fail.with("bad_answer")),
        _ => Err(fail.with("unreachable")),
    }
}

/// The network follows redirects by itself. What comes from another place is not the provider's answer.
fn stayed(fail: &Fail, asked: &str, r: &NetResponse) -> Result<()> {
    let home = |u: &str| url::Url::parse(u).map(|u| u.origin()).ok();
    if home(asked) == home(&r.url) { Ok(()) } else { Err(fail.with("moved")) }
}

fn read(fail: &Fail, r: NetResponse) -> Result<Value> {
    serde_json::from_slice(&r.body).map_err(|_| fail.with("bad_answer"))
}

/// The list under `v`, each entry with its excerpt from `field`. No list is not the same as an empty one.
fn pages(fail: &Fail, v: &Value, field: &str) -> Result<Vec<Value>> {
    let list = v.as_array().ok_or_else(|| fail.with("bad_answer"))?;
    Ok(list.iter().map(|r| json!({"title": r["title"], "url": r["url"], "snippet": r[field]})).collect())
}

fn tavily(cx: &Outbound, fail: &Fail, key: &str, q: &str, limit: u64) -> Result<Vec<Value>> {
    let req = NetRequest::get("https://api.tavily.com/search").header("authorization", &format!("Bearer {key}"));
    let body = json!({"query": q, "search_depth": "basic", "max_results": limit, "include_answer": false, "include_raw_content": false, "include_images": false});
    let v = read(fail, send(cx, fail, req, Some(body))?)?;
    pages(fail, &v["results"], "content")
}

fn brave(cx: &Outbound, fail: &Fail, key: &str, q: &str, limit: u64) -> Result<Vec<Value>> {
    const AT: &str = "https://api.search.brave.com/res/v1/web/search";
    // Brave takes its key only in a header of its own, and the network carries such a header along to wherever it is sent on. So look
    // first, without the key and the question, whether this address still answers itself. Goes when `NetRequest` can refuse redirects.
    let look = NetRequest { max_bytes: 1 << 10, timeout_ms: 10_000, ..NetRequest::get(AT) };
    stayed(fail, AT, &cx.net()?.fetch(&look).map_err(|_| fail.with("unreachable"))?)?;
    let u = url::Url::parse_with_params(AT, [("q", q), ("count", &limit.to_string())]).map_err(|_| fail.with("bad_answer"))?;
    let req = NetRequest::get(u.as_str()).header("accept", "application/json").header("x-subscription-token", key);
    let v = read(fail, send(cx, fail, req, None)?)?;
    // Brave leaves `web` out when it found nothing
    if v.is_object() && v["web"].is_null() {
        return Ok(vec![]);
    }
    pages(fail, &v["web"]["results"], "description")
}

/// Call the search tool of a public MCP server: say hello, say we are ready, ask. It answers plain JSON or an event stream.
fn mcp(cx: &Outbound, fail: &Fail, url: &str, tool: &str, arguments: Value) -> Result<Value> {
    let mut session: Option<String> = None;
    let mut rpc = |id: Option<u64>, method: &str, params: Value| -> Result<Value> {
        let mut msg = json!({"jsonrpc": "2.0", "method": method, "params": params});
        if let Some(id) = id {
            msg["id"] = json!(id);
        }
        let mut req = NetRequest::get(url).header("accept", "application/json, text/event-stream");
        if let Some(s) = &session {
            req = req.header("mcp-session-id", s);
        }
        let r = send(cx, fail, req, Some(msg))?;
        if let Some(s) = r.header("mcp-session-id") {
            session = Some(s.to_string());
        }
        let Some(id) = id else { return Ok(Value::Null) };
        let body = String::from_utf8_lossy(&r.body);
        let streamed = r.header("content-type").is_some_and(|t| t.contains("text/event-stream"));
        let said: Vec<&str> = if streamed { body.lines().filter_map(|l| l.trim().strip_prefix("data:")).collect() } else { vec![&*body] };
        let answer = said.iter().filter_map(|d| serde_json::from_str::<Value>(d.trim()).ok()).find(|v| v["id"] == id);
        answer.map(|a| a["result"].clone()).filter(|r| r.is_object() && r["isError"] != true).ok_or_else(|| fail.with("bad_answer"))
    };
    rpc(Some(1), "initialize", json!({"protocolVersion": PROTOCOL, "capabilities": {}, "clientInfo": {"name": "nuah", "version": "0.1.0"}}))?;
    rpc(None, "notifications/initialized", json!({}))?;
    rpc(Some(2), "tools/call", json!({"name": tool, "arguments": arguments}))
}

fn said(r: &Value) -> impl Iterator<Item = &str> {
    r["content"].as_array().into_iter().flatten().filter_map(|c| c["text"].as_str())
}

/// Exa answers one text: `Title:`, `URL:`, some lines, then `Highlights:` and the excerpt; `---` stands between pages.
fn exa(cx: &Outbound, fail: &Fail, _: &str, q: &str, limit: u64) -> Result<Vec<Value>> {
    let r = mcp(cx, fail, "https://mcp.exa.ai/mcp", "web_search_exa", json!({"query": q, "objective": q, "numResults": limit}))?;
    let all = said(&r).collect::<Vec<_>>().join("\n");
    let mut out = vec![];
    for block in all.split("\n---") {
        let (mut title, mut url, mut body, mut after) = ("", "", vec![], false);
        for line in block.lines().map(str::trim) {
            if let Some(t) = line.strip_prefix("Title:").filter(|_| !after) {
                title = t.trim();
            } else if let Some(u) = line.strip_prefix("URL:").filter(|_| !after) {
                url = u.trim();
            } else if let Some(rest) = ["Highlights:", "Text:", "Summary:"].iter().find_map(|h| line.strip_prefix(h)) {
                after = true;
                body.push(rest);
            } else if after {
                body.push(line);
            }
        }
        if !url.is_empty() {
            out.push(json!({"title": title, "url": url, "snippet": body.join(" ")}));
        }
    }
    Ok(out)
}

/// Parallel answers its results as data, or the same data as text.
fn parallel(cx: &Outbound, fail: &Fail, _: &str, q: &str, _: u64) -> Result<Vec<Value>> {
    let r = mcp(cx, fail, "https://mcp.parallel.ai/mcp", "web_search", json!({"objective": q, "search_queries": [q]}))?;
    let v = if r["structuredContent"].is_object() { r["structuredContent"].clone() } else { said(&r).find_map(|t| serde_json::from_str(t).ok()).unwrap_or_default() };
    let mut out = pages(fail, &v["results"], "excerpts")?;
    for p in &mut out {
        p["snippet"] = json!(p["snippet"].as_array().into_iter().flatten().filter_map(|e| e.as_str()).collect::<Vec<_>>().join(" "));
    }
    Ok(out)
}
