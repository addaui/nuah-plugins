// SPDX-License-Identifier: Apache-2.0
//! Anthropic's Messages.
use super::*;

/// The version Anthropic's documentation names; it goes with every call.
pub const VERSION: &str = "2026-10-21";
/// The format wants a limit; this one stands when nobody gave any. Thinking counts against it, so a model told to think gets more.
const MOST: u64 = 4096;
const MOST_THINKING: u64 = 16_000;
const BUDGET: std::ops::RangeInclusive<u64> = 1024..=128_000;
const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

fn mark() -> Value {
    json!({"type": "ephemeral"})
}

/// What a person says joins the turn only where a tool's result stands: that one has to be answered first, in the same turn.
fn said(turns: &mut Vec<(&'static str, Vec<Value>)>, blocks: Vec<Value>) {
    match turns.last() {
        Some((_, there)) if there.iter().any(|b| b["type"] == "tool_result") => turn(turns, "user", blocks),
        _ if blocks.is_empty() => {}
        _ => turns.push(("user", blocks)),
    }
}

/// Have the service keep everything up to the end of what is there.
fn keep(turns: &mut [(&str, Vec<Value>)], wanted: bool) {
    if let Some(b) = turns.last_mut().and_then(|(_, b)| b.last_mut()).filter(|b| wanted && !text(b, "type").contains("thinking")) {
        b["cache_control"] = mark();
    }
}

/// The most tokens the answer may have: this format always says a number.
pub fn most(q: &Value) -> u64 {
    match (q["max"].as_u64(), thinking(q)) {
        (Some(n), _) => n,
        (None, None) => MOST,
        // with room for the answer behind the thoughts
        (None, Some(("budget", n))) => n.parse::<u64>().ok().filter(|n| BUDGET.contains(n)).map_or(0, |n| n + MOST).max(MOST_THINKING),
        (None, Some(_)) => MOST_THINKING,
    }
}

pub fn body(q: &Value, stream: bool) -> Value {
    let model = text(q, "model");
    let mut turns = vec![];
    let cache = q["cache"] == true;
    let (lasting, end) = lasting(list(q, "messages"));
    for (n, m) in list(q, "messages").iter().enumerate() {
        match text(m, "role") {
            "user" => said(&mut turns, pieces(&m["content"]).iter().map(|p| match p["type"] == "image" {
                true => json!({"type": "image", "source": {"type": "base64", "media_type": p["mime"], "data": p["data"]}}),
                false => only(p, &["type", "text"]),
            }).collect()),
            "assistant" => {
                // a turn in which the model thought is taken back only whole, unchanged and in its order
                let kept = state(m, Wire::Anthropic, model, |p| (p["type"] == "tool_use").then(|| &p["id"]), "id").map(|parts| parts.iter().filter_map(|p| Some(only(p, match text(p, "type") {
                    "thinking" => &["type", "thinking", "signature"],
                    "redacted_thinking" => &["type", "data"],
                    "text" => &["type", "text"],
                    "tool_use" => &["type", "id", "name", "input"],
                    _ => return None,
                }))).collect::<Vec<_>>());
                turn(&mut turns, "assistant", kept.unwrap_or_else(|| {
                    let calls = list(m, "tool_calls").iter().map(|c| json!({"type": "tool_use", "id": c["id"], "name": c["name"], "input": c["arguments"]}));
                    pieces(&m["content"]).into_iter().chain(calls).collect()
                }));
            }
            "tool" => turn(&mut turns, "user", vec![json!({"type": "tool_result", "tool_use_id": m["tool_call_id"], "content": m["content"]})]),
            _ => {}
        }
        if Some(n) == lasting {
            keep(&mut turns, cache);
        }
    }
    for (_, blocks) in &mut turns {
        // the format refuses words ahead of a tool's result
        blocks.sort_by_key(|b| b["type"] != "tool_result");
    }
    // all that was said until now, for the next question to find
    keep(&mut turns, cache && end);
    let think = thinking(q);
    let most = most(q);
    let mut out = json!({"model": model});
    match think {
        Some((way @ ("effort" | "adaptive"), level)) if EFFORTS.contains(&level) => {
            out["output_config"] = json!({"effort": level});
            if way == "adaptive" {
                // without the word the newer models think and tell nothing of it
                out["thinking"] = json!({"type": "adaptive", "display": "summarized"});
            }
        }
        Some(("budget", n)) => {
            if let Some(n) = n.parse::<u64>().ok().filter(|n| BUDGET.contains(n)) {
                // it has to leave room for the answer
                let n = n.min(most.saturating_sub(1024));
                if n >= 1024 {
                    out["thinking"] = json!({"type": "enabled", "budget_tokens": n});
                }
            }
        }
        _ => {}
    }
    out["max_tokens"] = json!(most);
    let system = system(q);
    if !system.is_empty() {
        out["system"] = if cache { json!([{"type": "text", "text": system, "cache_control": mark()}]) } else { json!(system) };
    }
    let tools = list(q, "tools");
    if !tools.is_empty() {
        out["tools"] = tools.iter().map(|t| json!({"name": t["name"], "description": t["description"], "input_schema": t["schema"]})).collect();
    } else {
        // calls in what was said before want their tools named, also when none may be used now
        let mut used: Vec<&Value> = vec![];
        for b in turns.iter().flat_map(|(_, b)| b).filter(|b| b["type"] == "tool_use") {
            if !used.contains(&&b["name"]) {
                used.push(&b["name"]);
            }
        }
        if !used.is_empty() {
            out["tools"] = used.iter().map(|n| json!({"name": n, "input_schema": {"type": "object"}})).collect();
            out["tool_choice"] = json!({"type": "none"});
        }
    }
    // a plain text goes as one: every service that copies the format understands that
    out["messages"] = turns.into_iter().map(|(role, blocks)| match blocks.as_slice() {
        [b] if b["type"] == "text" && b.get("cache_control").is_none() => json!({"role": role, "content": b["text"]}),
        _ => json!({"role": role, "content": blocks}),
    }).collect();
    if stream {
        out["stream"] = json!(true);
    }
    out
}

fn used(a: &mut Answer, u: &Value) {
    let n = |k: &str| u[k].as_u64();
    if n("input_tokens").is_some() {
        // what was read from or put in a cache is input too
        a.used.cached = n("cache_read_input_tokens");
        a.used.cache_write = n("cache_creation_input_tokens");
        a.used.input = Some(n("input_tokens").unwrap_or(0) + a.used.cached.unwrap_or(0) + a.used.cache_write.unwrap_or(0));
    }
    a.used.output = n("output_tokens").or(a.used.output);
}

fn ended(a: &mut Answer, why: &Value) {
    a.end = match why.as_str() {
        Some("max_tokens" | "model_context_window_exceeded" | "server_timeout") => Some(End::Limit),
        Some("refusal") => Some(End::Filter),
        Some(_) => Some(End::Done),
        None => a.end,
    };
}

fn block(a: &mut Answer, at: u64, b: &Value) {
    match text(b, "type") {
        "text" => {
            a.write(text(b, "text"));
            a.parts.push((at, only(b, &["type", "text"])));
        }
        "tool_use" => {
            // while it is written the input is an empty object, and what it will be comes in pieces
            let input = if b["input"].as_object().is_some_and(|o| !o.is_empty()) { b["input"].to_string() } else { String::new() };
            a.calls.push(Call { at, id: text(b, "id").into(), name: text(b, "name").into(), input });
            a.parts.push((at, only(b, &["type", "id", "name", "input"])));
        }
        "thinking" => a.parts.push((at, json!({"type": "thinking", "thinking": text(b, "thinking"), "signature": text(b, "signature")}))),
        "redacted_thinking" => a.parts.push((at, only(b, &["type", "data"]))),
        _ => {}
    }
}

pub fn take(a: &mut Answer, v: &Value) {
    let at = v["index"].as_u64().unwrap_or(0);
    match text(v, "type") {
        "message_start" => {
            used(a, &v["message"]["usage"]);
            // what it has written at the start is not what it will have written
            a.used.output = None;
            a.id = v["message"]["id"].as_str().map(String::from);
        }
        "content_block_start" => block(a, at, &v["content_block"]),
        "content_block_delta" => {
            let d = &v["delta"];
            let (field, piece) = match text(d, "type") {
                "text_delta" => ("text", text(d, "text")),
                "thinking_delta" => ("thinking", text(d, "thinking")),
                "signature_delta" => ("signature", text(d, "signature")),
                "input_json_delta" => {
                    if let Some(c) = a.calls.iter_mut().rev().find(|c| c.at == at) {
                        c.input.push_str(text(d, "partial_json"));
                    }
                    return;
                }
                _ => return,
            };
            if field == "text" {
                a.write(piece);
                if !a.parts.iter().any(|(n, p)| *n == at && p["type"] == "text") {
                    a.parts.push((at, json!({"type": "text", "text": ""})));
                }
            }
            if let Some(Value::String(s)) = a.parts.iter_mut().rev().find(|(n, _)| *n == at).and_then(|(_, p)| p.get_mut(field)) {
                s.push_str(piece);
            }
        }
        "message_delta" => {
            used(a, &json!({"output_tokens": v["usage"]["output_tokens"]}));
            ended(a, &v["delta"]["stop_reason"]);
        }
        "message_stop" => a.end = a.end.or(Some(End::Done)),
        "error" => a.error = Some((text(&v["error"], "type").into(), text(&v["error"], "message").into())),
        _ => {}
    }
}

pub fn whole(a: &mut Answer, v: &Value) {
    for (at, b) in list(v, "content").iter().enumerate() {
        block(a, at as u64, b);
    }
    used(a, &v["usage"]);
    ended(a, &v["stop_reason"]);
    a.id = v["id"].as_str().map(String::from);
}
