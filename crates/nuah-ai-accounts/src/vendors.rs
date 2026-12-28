// SPDX-License-Identifier: Apache-2.0
//! The vendors that come with AI accounts, one plugin each, so an instance offers only those it switches on. Each is nothing but its
//! description: the format it speaks, where it is, what it asks for, and its ways.
use crate::POINT;
use nuah_kernel::*;
use serde_json::{json, Value};

fn key() -> Value {
    json!({"key": "key", "title": "Key", "kind": "secret", "required": true, "hint": "Kept sealed and never shown again"})
}

fn call(name: &str, method: &str, path: &str, paid: bool) -> Value {
    json!({"name": name, "method": method, "path": path, "paid": paid})
}

fn described(id: &str, name: &str, description: &str, data: Value) -> Manifest {
    let chooses = data["fields"].as_array().into_iter().flatten().any(|f| f["kind"] == "choice");
    let point = match data["calls"].is_array() {
        _ if data["calls"].as_array().into_iter().flatten().any(|c| c["method"] == "SOCKET") => "aiaccounts.vendor@^1.6",
        _ if data["calls"].as_array().into_iter().flatten().any(|c| c["at"] == "server") => "aiaccounts.vendor@^1.5",
        _ if chooses => "aiaccounts.vendor@^1.3",
        true => "aiaccounts.vendor@^1.2",
        false => "aiaccounts.vendor@^1",
    };
    // each has a version of its own: a server takes a changed description only under a new one
    let version = match id {
        "@nuah/ai-vendor-openrouter" => "0.4.1",
        "@nuah/ai-vendor-opencode-go" => "0.1.1",
        _ => "0.1.0",
    };
    serde_json::from_value(json!({
        "id": id, "version": version, "name": name, "description": description,
        "requires": {"extension_points": [point]},
        "provides": [{"extension_point": POINT, "data": data}]
    }))
    .expect("a valid manifest")
}

macro_rules! vendor {
    ($(#[$doc:meta])* $plugin:ident, $id:literal, $name:literal, $description:literal, $data:expr) => {
        $(#[$doc])*
        pub struct $plugin;
        impl Plugin for $plugin {
            fn manifest(&self) -> Manifest {
                described($id, $name, $description, $data)
            }
            fn bind(&self, b: &mut Bindings) {
                b.provide(POINT, |_, _| Ok(json!({})));
            }
        }
    };
}

vendor!(
    /// Anthropic, at its own address.
    VendorAnthropic, "@nuah/ai-vendor-anthropic", "Anthropic", "Anthropic as a vendor for AI accounts",
    json!({"id": "anthropic", "title": "Anthropic", "wire": "anthropic", "address": "https://api.anthropic.com/v1", "fields": [key()]})
);

vendor!(
    /// Any other service that speaks Anthropic's format.
    VendorAnthropicCompatible, "@nuah/ai-vendor-anthropic-compatible", "Anthropic-compatible services", "Services that speak Anthropic's format as a vendor for AI accounts",
    json!({"id": "anthropic-compatible", "title": "Any service that speaks Anthropic's format", "wire": "anthropic", "fields": [
        {"key": "address", "title": "Address", "kind": "text", "required": true, "hint": "For example https://api.example.com, with or without /v1"},
        {"key": "key", "title": "Key", "kind": "secret", "required": false, "hint": "Kept sealed and never shown again"},
        {"key": "key_in", "title": "How the service takes the key", "kind": "choice", "required": false, "hint": "Its instructions name one of these two. If the key is refused, try the other",
            "options": [{"value": "authorization", "title": "As a bearer token (Authorization)"}, {"value": "x-api-key", "title": "As an API key (x-api-key)"}]}]})
);

vendor!(
    /// Google's Gemini, at its own address.
    VendorGemini, "@nuah/ai-vendor-gemini", "Gemini", "Google's Gemini as a vendor for AI accounts",
    json!({"id": "gemini", "title": "Google Gemini", "wire": "gemini", "address": "https://generativelanguage.googleapis.com/v1beta", "fields": [key()]})
);

vendor!(
    /// OpenRouter: many companies' models behind one key. It says what each answer cost, also afterwards.
    VendorOpenRouter, "@nuah/ai-vendor-openrouter", "OpenRouter", "OpenRouter as a vendor for AI accounts",
    json!({"id": "openrouter", "title": "OpenRouter", "wire": "openai", "address": "https://openrouter.ai/api/v1", "charges": true, "charge_path": "generation?id=",
        "cache_marks": ["anthropic/", "~anthropic/"], "session_header": "x-session-id",
        "calls": [call("images", "POST", "/images", true), call("image_models", "GET", "/images/models", false), call("key", "GET", "/key", false), call("search", "POST", "/chat/completions", true),
            call("speech", "POST", "/audio/speech", true), call("transcriptions", "POST", "/audio/transcriptions", true),
            json!({"name": "live_models", "method": "GET", "path": "/api/alpha/realtime/models", "paid": false, "at": "server"}),
            json!({"name": "live", "method": "SOCKET", "path": "/api/alpha/realtime", "paid": true, "at": "server", "protocol": "openrouter-events"})], "fields": [key()]})
);

vendor!(
    /// OpenCode Go: a plan with limits of its own. Past them it can spend the owner's balance, which only the owner can switch off.
    VendorOpenCodeGo, "@nuah/ai-vendor-opencode-go", "OpenCode Go", "OpenCode Go as a vendor for AI accounts",
    json!({"id": "opencode-go", "title": "OpenCode Go", "wire": "openai", "address": "https://opencode.ai/inference/go/v1", "also": ["https://opencode.ai/inference/go", "https://opencode.ai/zen/go"], "cache_marks": ["claude-"], "session_header": "x-opencode-session",
        "calls": [call("usage", "GET", "/usage", false)],
        "fields": [key(), {"key": "confirmed", "title": "I turned off Use balance in my OpenCode account", "kind": "confirm", "required": true,
            "hint": "Use balance spends your money once a limit of the plan is reached. Switch it off on the Go page of the OpenCode console first"}]})
);
