// SPDX-License-Identifier: Apache-2.0
//! The formats services speak, as a library: what is sent, and how the answer reads. A vendor names one of them. Nothing here knows of
//! accounts, people or permissions, and whatever comes back has the key taken out of it before it is read.
use nuah_kernel::*;
use serde_json::{json, Value};

/// The version Anthropic's documentation names; it goes with every call.
const ANTHROPIC_VERSION: &str = "2026-10-21";
/// Anthropic's format wants a limit; this one stands when nobody gave any.
const MOST_WORDS: u64 = 4096;
const LISTED: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wire {
    /// The chat format most services and model servers share.
    OpenAi,
    /// Anthropic's Messages.
    Anthropic,
}

pub const NAMES: [&str; 2] = ["openai", "anthropic"];

impl Wire {
    pub fn named(name: &str) -> Option<Wire> {
        match name {
            "openai" => Some(Wire::OpenAi),
            "anthropic" => Some(Wire::Anthropic),
            _ => None,
        }
    }
}

/// One service, as one account reaches it.
pub struct Line<'a> {
    pub net: &'a dyn Net,
    pub wire: Wire,
    pub address: &'a str,
    pub key: Option<&'a str>,
    /// Whether the person may read what the service says of a refusal: it may name the organisation behind the key.
    pub tell: bool,
}

fn refusal(category: Category, reason: &str, message: impl Into<String>) -> Error {
    Error::new(category, reason, message).with_reason(reason)
}

fn unreadable() -> Error {
    refusal(Category::Internal, "aiaccounts.bad_answer", "The service answered something that is not in the format this account speaks")
}

/// Scheme, host and port.
fn origin(url: &str) -> String {
    let (scheme, rest) = url.split_once("://").unwrap_or(("", url));
    let host = rest.split(['/', '?', '#']).next().unwrap_or("").to_lowercase();
    let port = if scheme == "https" { ":443" } else { ":80" };
    format!("{scheme}://{}", host.strip_suffix(port).unwrap_or(&host))
}

impl Line<'_> {
    fn send(&self, path: &str, body: Option<Value>) -> Result<Value> {
        let url = format!("{}/{path}", self.address.trim_end_matches('/'));
        let mut req = NetRequest::get(&url);
        if let Some(b) = &body {
            req.method = "POST".into();
            req.body = Some(b.to_string().into_bytes());
            req = req.header("content-type", "application/json");
        }
        if self.wire == Wire::Anthropic {
            req = req.header("anthropic-version", ANTHROPIC_VERSION);
        }
        // both formats take it here, and it is the one header a client drops when a service sends it on to another address
        if let Some(k) = self.key {
            req = req.header("authorization", &format!("Bearer {k}"));
        }
        req.timeout_ms = if body.is_some() { 120_000 } else { 30_000 };
        req.max_bytes = 8 << 20;
        let r = self.net.fetch(&req).map_err(|_| match body {
            Some(_) => refusal(Category::Internal, "aiaccounts.no_answer", "The service did not answer. Whether it did the work, and charged for it, is not known").with_params(json!({"outcome": "unknown"})),
            None => refusal(Category::Internal, "aiaccounts.no_answer", "The service did not answer"),
        })?;
        if origin(&r.url) != origin(&url) {
            return Err(refusal(Category::Invalid, "aiaccounts.moved", "The service sent the request on to another address. Give that address if you trust it, and a new key: this one may have gone along"));
        }
        // a careless service repeats the key it was sent
        let mut said = String::from_utf8_lossy(&r.body).to_string();
        if let Some(k) = self.key.filter(|k| !k.is_empty()) {
            said = said.replace(k, "[secret]");
        }
        let v: Option<Value> = serde_json::from_str(&said).ok().filter(|_| !r.truncated);
        if (200..300).contains(&r.status) {
            return v.ok_or_else(unreadable);
        }
        let (category, reason, what) = match r.status {
            401 => (Category::Invalid, "aiaccounts.key_refused", "The service did not accept the key"),
            403 => (Category::Invalid, "aiaccounts.not_covered", "The service knows the key, but it does not cover this use"),
            404 | 405 | 410 => (Category::Invalid, "aiaccounts.not_there", "The service has nothing at that address, or no such model"),
            402 | 429 => (Category::Internal, "aiaccounts.busy", "The service takes no more for now: too many requests, or no credit left"),
            400..=499 => (Category::Invalid, "aiaccounts.refused", "The service refused the request"),
            _ => (Category::Internal, "aiaccounts.failed", "The service failed"),
        };
        let more = v.as_ref().filter(|_| self.tell).and_then(|v| [&v["error"]["message"], &v["error"], &v["message"]].into_iter().find_map(|m| m.as_str()));
        let message = more.map_or(what.to_string(), |m| format!("{what}: {}", m.chars().take(300).collect::<String>()));
        Err(refusal(category, reason, message).with_params(json!({"status": r.status})))
    }

    /// The models the service offers: `{model, name?, context?, price?}`, the price for a million tokens.
    pub fn models(&self) -> Result<Vec<Value>> {
        let v = self.send(if self.wire == Wire::Anthropic { "models?limit=1000" } else { "models" }, None)?;
        let list = v["data"].as_array().ok_or_else(unreadable)?;
        let mut out: Vec<Value> = list.iter().take(LISTED).filter_map(listed).collect();
        out.sort_by(|a, b| a["model"].as_str().cmp(&b["model"].as_str()));
        Ok(out)
    }

    /// One question, answered whole: `{text, usage: {input, output}, cut?, charged?}`.
    pub fn ask(&self, model: &str, messages: &[Value], max: Option<u64>) -> Result<Value> {
        let path = if self.wire == Wire::Anthropic { "messages" } else { "chat/completions" };
        read(self.wire, &self.send(path, Some(body(self.wire, model, messages, max)))?)
    }
}

fn listed(m: &Value) -> Option<Value> {
    let id = m["id"].as_str().filter(|i| !i.is_empty() && i.chars().count() <= 200)?;
    let mut out = json!({"model": id});
    if let Some(n) = m["name"].as_str().or(m["display_name"].as_str()).filter(|n| !n.is_empty()) {
        out["name"] = json!(n.chars().take(200).collect::<String>());
    }
    if let Some(c) = [&m["context_length"], &m["context_window"], &m["max_input_tokens"]].into_iter().find_map(|c| c.as_u64()).filter(|c| (1..=100_000_000).contains(c)) {
        out["context"] = json!(c);
    }
    // the services that tell a price tell it in dollars for one token, as text
    let price = |k: &str| m["pricing"][k].as_str().and_then(|p| p.parse::<f64>().ok()).or(m["pricing"][k].as_f64()).map(|p| (p * 1e10).round() / 1e4).filter(|p| (0.0..=1e6).contains(p));
    if let (Some(i), Some(o)) = (price("prompt"), price("completion")) {
        out["price"] = json!({"input": i, "output": o, "currency": "USD"});
    }
    Some(out)
}

/// What is sent to ask.
pub fn body(wire: Wire, model: &str, messages: &[Value], max: Option<u64>) -> Value {
    let mut out = json!({"model": model});
    match wire {
        Wire::OpenAi => {
            out["messages"] = json!(messages);
            if let Some(n) = max {
                out["max_tokens"] = json!(n);
            }
        }
        Wire::Anthropic => {
            let system: Vec<&str> = messages.iter().filter(|m| m["role"] == "system").filter_map(|m| m["content"].as_str()).collect();
            if !system.is_empty() {
                out["system"] = json!(system.join("\n\n"));
            }
            out["messages"] = messages.iter().filter(|m| m["role"] != "system").cloned().collect();
            out["max_tokens"] = json!(max.unwrap_or(MOST_WORDS));
        }
    }
    out
}

/// A whole answer. An answer with no words in it is none.
pub fn read(wire: Wire, v: &Value) -> Result<Value> {
    let u = &v["usage"];
    let n = |k: &str| u[k].as_u64().unwrap_or(0);
    let (text, input, output, cut) = match wire {
        Wire::OpenAi => {
            let c = &v["choices"][0];
            (c["message"]["content"].as_str().unwrap_or("").to_string(), n("prompt_tokens"), n("completion_tokens"), c["finish_reason"] == "length")
        }
        Wire::Anthropic => {
            let text = v["content"].as_array().into_iter().flatten().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect();
            // what was read from or put in a cache is input too
            (text, n("input_tokens") + n("cache_creation_input_tokens") + n("cache_read_input_tokens"), n("output_tokens"), v["stop_reason"] == "max_tokens")
        }
    };
    if text.is_empty() {
        return Err(unreadable());
    }
    let mut out = json!({"text": text, "usage": {"input": input, "output": output}});
    if cut {
        out["cut"] = json!(true);
    }
    if let Some(c) = u["cost"].as_f64().filter(|c| *c >= 0.0) {
        out["charged"] = json!(c);
    }
    Ok(out)
}
