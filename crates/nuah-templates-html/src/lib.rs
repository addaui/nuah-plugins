// SPDX-License-Identifier: Apache-2.0
//! `@nuah/templates-html`: templates that are one HTML page.
//!
//! The page marks where its data goes with `<script src="template:data"></script>` and then reads `window.template.data`. It may ask for
//! Preact and htm with `<script src="template:preact"></script>` and then has `window.htmPreact`. Filling it in replaces those two marks and
//! nothing else, so whoever gives the data writes no markup, and the result is one file that opens without a network.
//!
//! What a page may reach is decided by whoever shows it (a locked frame, a policy). The check here only keeps a page honest about working alone.
use nuah_kernel::*;
use serde_json::{json, Value};

pub const DATA: &str = r#"<script src="template:data"></script>"#;
pub const PREACT: &str = r#"<script src="template:preact"></script>"#;
/// htm 3.1.1 with Preact and its hooks (htm/preact/standalone.umd.js), as published.
const LIBRARY: &str = include_str!("preact.js");
const MAX_PAGE: usize = 500_000;

pub struct TemplatesHtml;

/// The page with its data in it. Everything in the data stays data: `<` is written out, so no word in it can end the script it is in.
pub fn fill(body: &str, data: &Value, template: &Value) -> String {
    let about = json!({"data": data, "name": template["name"], "version": template["version"]});
    let about = about.to_string().replace('<', "\\u003c").replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029");
    // the library first: what the data holds is never looked at for marks
    let page = body.replace(PREACT, &format!("<script>/* htm 3.1.1 (Apache-2.0) with Preact (MIT) */\n{}</script>", LIBRARY.trim_end()));
    page.replacen(DATA, &format!("<script>window.template={about};</script>"), 1)
}

/// Why this page cannot be a template, in words.
pub fn problems(body: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let low = body.to_ascii_lowercase();
    if !low.trim_start().starts_with("<!doctype html>") {
        out.push("the page does not start with <!doctype html>".into());
    }
    match body.matches(DATA).count() {
        1 => {}
        0 => out.push(format!("the page never takes its data: put {DATA} before the script that reads window.template.data")),
        _ => out.push("the page takes its data more than once".into()),
    }
    if body.len() > MAX_PAGE {
        out.push("the page is larger than 500 KB".into());
    }
    for what in outside(&low) {
        out.push(format!("the page loads {what} from the internet: put it inside the page, so that the file opens without a network"));
    }
    for call in ["fetch(", "xmlhttprequest", "new websocket", "new eventsource", "sendbeacon("] {
        if low.contains(call) {
            out.push(format!("the page uses {}: it has no connection, everything it shows comes from its data", call.trim_end_matches('(')));
        }
    }
    out
}

/// The parts a page (in lower case) would ask the network for.
fn outside(low: &str) -> Vec<&'static str> {
    const PARTS: [(&str, &str); 11] = [("script", "a script"), ("link", "a style or font"), ("img", "a picture"), ("image", "a picture"), ("iframe", "a frame"), ("object", "an object"), ("embed", "an object"), ("video", "a film"), ("audio", "a sound"), ("source", "a picture, film or sound"), ("base", "its addresses")];
    let mut out = vec![];
    for (tag, what) in PARTS {
        let mut rest = low;
        while let Some(at) = rest.find(&format!("<{tag}")) {
            rest = &rest[at + 1 + tag.len()..];
            if rest.starts_with(|c: char| c.is_whitespace()) && attributes(rest).iter().any(|(k, v)| ["src", "href", "xlink:href", "data", "poster", "srcset"].contains(&k.as_str()) && far(v)) {
                out.push(what);
                break;
            }
        }
    }
    let mut css = low;
    while let Some(at) = css.find("url(") {
        css = &css[at + 4..];
        if far(css.trim_start().trim_start_matches(['"', '\''])) {
            out.push("a picture or font of its style");
            break;
        }
    }
    if low.contains("@import") {
        out.push("a style with @import");
    }
    out
}

fn far(address: &str) -> bool {
    let a = address.trim_start();
    a.starts_with("http:") || a.starts_with("https:") || a.starts_with("//")
}

/// The attributes of a tag, from after its name to its end; a `>` inside quotes does not end it.
fn attributes(tag: &str) -> Vec<(String, String)> {
    let (mut out, mut rest) = (vec![], tag);
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        if rest.is_empty() || rest.starts_with('>') {
            return out;
        }
        let end = rest.find(|c: char| c.is_whitespace() || c == '=' || c == '>').unwrap_or(rest.len());
        // a stray `=` first is a name of its own, so that every round takes something
        let end = if end == 0 { 1 } else { end };
        let name = rest[..end].to_string();
        rest = rest[end..].trim_start();
        let mut value = "";
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            match after.chars().next().filter(|q| *q == '"' || *q == '\'') {
                Some(q) => {
                    let inner = &after[1..];
                    let to = inner.find(q).unwrap_or(inner.len());
                    value = &inner[..to];
                    rest = inner.get(to + 1..).unwrap_or("");
                }
                None => {
                    let to = after.find(|c: char| c.is_whitespace() || c == '>').unwrap_or(after.len());
                    value = &after[..to];
                    rest = &after[to..];
                }
            }
        }
        out.push((name, value.to_string()));
    }
}

impl Plugin for TemplatesHtml {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({
            "id": "@nuah/templates-html", "version": "0.1.0", "name": "Templates: HTML pages", "namespaces": ["templates-html"],
            "description": "Templates that are one HTML page: the data goes in, and one file that opens without a network comes out",
            "requires": {"extension_points": ["templates.kind@^1"]},
            "provides": [{"extension_point": "templates.kind"}]
        }))
        .expect("the templates-html manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.provide("templates.kind", |_, i| {
            let body = i["body"].as_str().unwrap_or("");
            Ok(match i["action"].as_str() {
                Some("about") => json!({"kind": "html", "title": "Page"}),
                Some("check") if i["kind"] == "html" => json!({"problems": problems(body)}),
                Some("fill") if i["kind"] == "html" => json!({"text": fill(body, &i["data"], &i["template"]), "type": "text/html", "extension": "html"}),
                _ => Value::Null,
            })
        });
    }
}
