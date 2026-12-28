// SPDX-License-Identifier: Apache-2.0
//! The chat format most services and model servers share.
use super::*;

const EFFORTS: [&str; 7] = ["none", "minimal", "low", "medium", "high", "xhigh", "max"];

/// `marks` are the beginnings of model names whose cache wants to be told what to keep; the others keep by themselves. `max_as` is what the
/// service calls the most tokens an answer may have.
pub fn body(q: &Value, stream: bool, marks: &[Value], max_as: &str) -> Value {
    let all = list(q, "messages");
    let marked = q["cache"] == true && marks.iter().filter_map(Value::as_str).any(|m| text(q, "model").starts_with(m));
    let (lasting, end) = lasting(all);
    let last = all.iter().rposition(|m| m["role"] == "user").filter(|_| end);
    let messages: Vec<Value> = all.iter().enumerate().map(|(n, m)| {
        let mut out = json!({"role": m["role"], "content": m["content"]});
        if m["content"].is_array() {
            out["content"] = pieces(&m["content"]).iter().map(|p| match p["type"] == "image" {
                true => json!({"type": "image_url", "image_url": {"url": format!("data:{};base64,{}", text(p, "mime"), text(p, "data"))}}),
                false => only(p, &["type", "text"]),
            }).collect();
        }
        if marked && (m["role"] == "system" || Some(n) == last || Some(n) == lasting) {
            if let Some(words) = m["content"].as_str() {
                out["content"] = json!([{"type": "text", "text": words}]);
            }
            if let Some(p) = out["content"].as_array_mut().and_then(|c| c.iter_mut().rev().find(|p| p["type"] == "text")) {
                p["cache_control"] = json!({"type": "ephemeral"});
            }
        }
        if m["role"] == "tool" {
            out["tool_call_id"] = m["tool_call_id"].clone();
        }
        let calls = list(m, "tool_calls");
        if !calls.is_empty() {
            out["tool_calls"] = calls.iter().map(|c| json!({"id": c["id"], "type": "function", "function": {"name": c["name"], "arguments": c["arguments"].to_string()}})).collect();
        }
        out
    }).collect();
    let mut out = json!({"model": q["model"], "messages": messages});
    if q["max"].is_u64() {
        out[max_as] = q["max"].clone();
    }
    if let Some(("effort", level)) = thinking(q).filter(|(_, l)| EFFORTS.contains(l)) {
        out["reasoning_effort"] = json!(level);
    }
    let tools = list(q, "tools");
    if !tools.is_empty() {
        out["tools"] = tools.iter().map(|t| json!({"type": "function", "function": {"name": t["name"], "description": t["description"], "parameters": t["schema"]}})).collect();
    }
    if stream {
        out["stream"] = json!(true);
        out["stream_options"] = json!({"include_usage": true});
    }
    out
}

fn common(a: &mut Answer, v: &Value) {
    let u = &v["usage"];
    a.used.input = u["prompt_tokens"].as_u64().or(a.used.input);
    a.used.output = u["completion_tokens"].as_u64().or(a.used.output);
    a.used.cached = u["prompt_tokens_details"]["cached_tokens"].as_u64().or(a.used.cached);
    a.used.cache_write = u["prompt_tokens_details"]["cache_write_tokens"].as_u64().or(a.used.cache_write);
    a.charged = u["cost"].as_f64().filter(|c| *c >= 0.0).or(a.charged);
    if let Some(id) = v["id"].as_str().filter(|i| !i.is_empty()) {
        a.id = Some(id.into());
    }
    // a router names who it chose outright, or in its own notes
    let chosen = list(&v["openrouter_metadata"]["endpoints"], "available").iter().find(|e| e["selected"] == true);
    a.provider = named(&v["provider"]).or_else(|| named(&chosen?["provider"])).or(a.provider.take());
    a.list_cost = u["opencode"]["list_cost"].as_f64().filter(|c| *c >= 0.0).or(a.list_cost);
    a.end = match v["choices"][0]["finish_reason"].as_str() {
        Some("length") => Some(End::Limit),
        Some("content_filter") => Some(End::Filter),
        Some(_) => Some(End::Done),
        None => a.end,
    };
    if !v["error"].is_null() {
        let words = v["error"]["message"].as_str().or(v["error"].as_str()).unwrap_or("no reason given");
        a.error = Some((text(&v["error"], "type").into(), words.into()));
    }
}

pub fn take(a: &mut Answer, v: &Value) {
    common(a, v);
    let d = &v["choices"][0]["delta"];
    a.write(text(d, "content"));
    for c in list(d, "tool_calls") {
        // a service that numbers its calls says which one this belongs to; one that does not sends each whole, with its id
        let at = c["index"].as_u64().unwrap_or(match c["id"].is_string() {
            true => a.calls.len() as u64,
            false => a.calls.last().map_or(0, |c| c.at),
        });
        if !a.calls.iter().any(|c| c.at == at) {
            a.calls.push(Call { at, ..Default::default() });
        }
        let Some(call) = a.calls.iter_mut().find(|c| c.at == at) else { continue };
        if let Some(id) = c["id"].as_str().filter(|i| !i.is_empty()) {
            call.id = id.into();
        }
        call.name.push_str(text(&c["function"], "name"));
        call.input.push_str(text(&c["function"], "arguments"));
    }
}

pub fn whole(a: &mut Answer, v: &Value) {
    common(a, v);
    let m = &v["choices"][0]["message"];
    a.write(text(m, "content"));
    for (at, c) in list(m, "tool_calls").iter().enumerate() {
        a.calls.push(Call { at: at as u64, id: text(c, "id").into(), name: text(&c["function"], "name").into(), input: text(&c["function"], "arguments").into() });
    }
}

/// A model as this format, and Anthropic's, lists it.
pub fn listed(m: &Value) -> Option<Value> {
    let id = m["id"].as_str().filter(|i| !i.is_empty() && i.chars().count() <= 200)?;
    let mut out = json!({"model": id});
    if let Some(n) = m["name"].as_str().or(m["display_name"].as_str()).filter(|n| !n.is_empty()) {
        out["name"] = json!(n.chars().take(200).collect::<String>());
    }
    if let Some(c) = [&m["context_length"], &m["context_window"], &m["max_input_tokens"]].into_iter().find_map(|c| c.as_u64()).filter(|c| (1..=100_000_000).contains(c)) {
        out["context"] = json!(c);
    }
    // the services that tell a price tell it in dollars for one token, as text; a price below nothing is their word for "it depends"
    let price = |k: &str| m["pricing"][k].as_str().and_then(|p| p.parse::<f64>().ok()).or(m["pricing"][k].as_f64()).map(|p| (p * 1e10).round() / 1e4).filter(|p| (0.0..=1e6).contains(p));
    if let (Some(i), Some(o)) = (price("prompt"), price("completion")) {
        out["price"] = json!({"input": i, "output": o, "currency": "USD"});
        // it names a price for everything it takes money for, and each is nothing
        let nothing = |v: &Value| v.as_f64().or(v.as_str().and_then(|p| p.parse().ok())) == Some(0.0);
        if m["pricing"].as_object().is_some_and(|all| all.values().all(nothing)) {
            out["free"] = json!(true);
        }
        for (k, of) in [("cached", "input_cache_read"), ("cache_write", "input_cache_write")] {
            // nothing for the cache of a model that costs something is a price nobody filled in
            if let Some(p) = price(of).filter(|p| *p > 0.0 || i == 0.0) {
                out["price"][k] = json!(p);
            }
        }
    }
    if let Some(kinds) = m["architecture"]["input_modalities"].as_array() {
        out["vision"] = json!(kinds.iter().any(|k| k == "image"));
    }
    if let Some(d) = m["expiration_date"].as_str().filter(|d| d.len() == 10 && d.bytes().enumerate().all(|(n, b)| if n == 4 || n == 7 { b == b'-' } else { b.is_ascii_digit() })) {
        out["expires"] = json!(d);
    }
    Some(out)
}
