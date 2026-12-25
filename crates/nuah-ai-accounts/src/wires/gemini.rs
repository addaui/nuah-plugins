// SPDX-License-Identifier: Apache-2.0
//! Google's generateContent.
use super::*;

/// What Google documents to stand for the signature of a call that its model did not make while it thought.
const STAND_IN: &str = "skip_thought_signature_validator";
/// How the names begin that are given here to calls Google gives none.
const OURS: &str = "call_";
const LEVELS: [&str; 5] = ["minimal", "low", "medium", "high", "xhigh"];
const REFUSED_WORDS: [&str; 5] = ["additionalProperties", "$schema", "$id", "$ref", "default"];

/// The model is a part of the address, so it is written as one.
pub fn path(model: &str, stream: bool) -> Result<String> {
    if model.chars().all(|c| c == '.') {
        return Err(Error::invalid("model", "is not a model's name"));
    }
    let name: String = model.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    Ok(format!("models/{name}:{}", if stream { "streamGenerateContent?alt=sse" } else { "generateContent" }))
}

/// A schema without the words Google refuses. The names of a tool's own inputs are not such words.
fn schema(v: &Value) -> Value {
    match v {
        Value::Object(o) => Value::Object(o.iter().filter(|(k, _)| !REFUSED_WORDS.contains(&k.as_str())).map(|(k, v)| {
            let v = match (k.as_str(), v) {
                ("properties", Value::Object(p)) => Value::Object(p.iter().map(|(n, s)| (n.clone(), schema(s))).collect()),
                ("enum" | "required", v) => v.clone(),
                _ => schema(v),
            };
            (k.clone(), v)
        }).collect()),
        Value::Array(a) => a.iter().map(schema).collect(),
        other => other.clone(),
    }
}

pub fn body(q: &Value) -> Value {
    let mut turns = vec![];
    let mut names: Vec<(&str, &str)> = vec![];
    let theirs = |id: &str| !id.is_empty() && !id.starts_with(OURS);
    for m in list(q, "messages") {
        match text(m, "role") {
            "user" => turn(&mut turns, "user", pieces(&m["content"]).iter().map(|p| match p["type"] == "image" {
                true => json!({"inlineData": {"mimeType": p["mime"], "data": p["data"]}}),
                false => json!({"text": p["text"]}),
            }).collect()),
            "assistant" => {
                let calls = list(m, "tool_calls");
                names.extend(calls.iter().map(|c| (text(c, "id"), text(c, "name"))));
                let kept = state(m, Wire::Gemini, text(q, "model"), |p| p["functionCall"].is_object().then(|| &p["functionCall"]["name"]), "name");
                turn(&mut turns, "model", match kept {
                    Some(parts) => parts.iter().map(|p| {
                        let mut part = only(p, &["text", "thought", "thoughtSignature"]);
                        if p["functionCall"].is_object() {
                            part["functionCall"] = only(&p["functionCall"], &["name", "args", "id"]);
                        }
                        part
                    }).collect(),
                    None => pieces(&m["content"]).iter().map(|p| json!({"text": p["text"]})).chain(calls.iter().enumerate().map(|(n, c)| {
                        let mut part = json!({"functionCall": {"name": c["name"], "args": c["arguments"]}});
                        if theirs(text(c, "id")) {
                            part["functionCall"]["id"] = c["id"].clone();
                        }
                        if n == 0 {
                            part["thoughtSignature"] = json!(STAND_IN);
                        }
                        part
                    })).collect(),
                });
            }
            "tool" => {
                // the format names the tool a result is of, not only the call
                let id = text(m, "tool_call_id");
                let name = names.iter().rev().find(|(i, _)| *i == id).map_or("tool", |(_, n)| n);
                let mut said = json!({"name": name, "response": {"result": m["content"]}});
                if theirs(id) {
                    said["id"] = json!(id);
                }
                turn(&mut turns, "user", vec![json!({"functionResponse": said})]);
            }
            _ => {}
        }
    }
    let mut out = json!({"contents": turns.into_iter().map(|(role, parts)| json!({"role": role, "parts": parts})).collect::<Vec<_>>()});
    let mut config = json!({});
    if q["max"].is_u64() {
        config["maxOutputTokens"] = q["max"].clone();
    }
    match thinking(q) {
        Some(("level", level)) if LEVELS.contains(&level) => config["thinkingConfig"] = json!({"thinkingLevel": level}),
        Some(("budget", n)) => {
            if let Some(n) = n.parse::<u64>().ok().filter(|n| (128..=24_576).contains(n)) {
                config["thinkingConfig"] = json!({"thinkingBudget": n});
            }
        }
        _ => {}
    }
    if config != json!({}) {
        out["generationConfig"] = config;
    }
    let system = system(q);
    if !system.is_empty() {
        out["systemInstruction"] = json!({"parts": [{"text": system}]});
    }
    let tools = list(q, "tools");
    if !tools.is_empty() {
        let named: Vec<Value> = tools.iter().map(|t| {
            let mut d = json!({"name": t["name"], "description": t["description"]});
            // an object with nothing in it is refused
            if t["schema"]["properties"].as_object().is_some_and(|p| !p.is_empty()) {
                d["parameters"] = schema(&t["schema"]);
            }
            d
        }).collect();
        out["tools"] = json!([{"functionDeclarations": named}]);
    }
    out
}

/// A whole answer and a piece of one look the same.
pub fn take(a: &mut Answer, v: &Value) {
    let c = &v["candidates"][0];
    for p in list(&c["content"], "parts") {
        // what it tells of its thoughts is not its answer
        if p["thought"] != true {
            a.write(text(p, "text"));
        }
        let f = &p["functionCall"];
        if f.is_object() {
            let n = a.before + a.calls.len();
            let id = f["id"].as_str().filter(|i| !i.is_empty()).map_or_else(|| format!("{OURS}{n}"), String::from);
            a.calls.push(Call { at: n as u64, id, name: text(f, "name").into(), input: if f["args"].is_object() { f["args"].to_string() } else { String::new() } });
        }
        // words that come in pieces are one part, unless one of them is signed
        let plain = |p: &Value| p["text"].is_string() && p.get("thoughtSignature").is_none();
        match a.parts.last_mut().map(|(_, l)| l) {
            Some(l) if plain(l) && plain(p) && (l["thought"] == true) == (p["thought"] == true) => l["text"] = json!(format!("{}{}", text(l, "text"), text(p, "text"))),
            _ => a.parts.push((0, p.clone())),
        }
    }
    let u = &v["usageMetadata"];
    if u.is_object() {
        a.used.input = u["promptTokenCount"].as_u64().or(a.used.input);
        a.used.cached = u["cachedContentTokenCount"].as_u64().or(a.used.cached);
        // what it thought is paid for as what it said
        let (said, thought) = (u["candidatesTokenCount"].as_u64(), u["thoughtsTokenCount"].as_u64());
        a.used.output = said.map_or(thought, |s| Some(s + thought.unwrap_or(0))).or(a.used.output);
    }
    a.id = v["responseId"].as_str().map(String::from).or(a.id.take());
    a.end = match c["finishReason"].as_str() {
        Some("STOP") => Some(End::Done),
        Some("MAX_TOKENS") => Some(End::Limit),
        Some(_) => Some(End::Filter),
        None if v["promptFeedback"]["blockReason"].is_string() => Some(End::Filter),
        None => a.end,
    };
    if v["error"].is_object() {
        a.error = Some((text(&v["error"], "status").into(), text(&v["error"], "message").into()));
    }
}

pub fn listed(m: &Value) -> Option<Value> {
    if !list(m, "supportedGenerationMethods").iter().any(|g| g == "generateContent") {
        return None;
    }
    let id = m["name"].as_str()?.trim_start_matches("models/");
    openai::listed(&json!({"id": id, "name": m["displayName"], "max_input_tokens": m["inputTokenLimit"]}))
}
