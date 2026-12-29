// SPDX-License-Identifier: Apache-2.0
//! One page and its data become one file, and nothing in the data gets out of it.
use nuah_adapters::*;
use nuah_kernel::*;
use nuah_templates::Templates;
use nuah_templates_html::{fill, problems, DATA, PREACT};
use serde_json::{json, Value};
use std::sync::Arc;

fn page(more: &str) -> String {
    format!("<!doctype html>\n<html><head><title>x</title></head><body><p id=a></p>{DATA}<script>a.textContent = template.data.name</script>{more}</body></html>")
}

/// The data as a browser would read it: the object between its two marks.
fn read(text: &str) -> Value {
    let from = text.find("window.template=").unwrap() + "window.template=".len();
    let to = from + text[from..].find(";</script>").unwrap();
    serde_json::from_str(&text[from..to]).unwrap()
}

#[test]
fn the_same_inputs_give_the_same_file_and_only_the_marks_change() {
    let about = json!({"id": "t1", "name": "Report", "version": 3});
    let body = page("");
    let one = fill(&body, &json!({"name": "Ann"}), &about);
    assert_eq!(one, fill(&body, &json!({"name": "Ann"}), &about));
    let (before, after) = body.split_once(DATA).unwrap();
    assert!(one.starts_with(before) && one.ends_with(after));
    assert_eq!(read(&one), json!({"data": {"name": "Ann"}, "name": "Report", "version": 3}), "the file says what made it");
}

#[test]
fn words_never_become_code() {
    for words in ["</script><script>alert(1)</script>", "<!--<script>", "\"quoted\" 'and' \\back", "سلام \u{202e} 👋", "a\u{2028}b\u{2029}c", DATA, PREACT] {
        let out = fill(&page(PREACT), &json!({"name": words}), &Value::Null);
        assert_eq!(read(&out)["data"]["name"], words);
        assert_eq!(out.matches("window.template=").count(), 1);
        assert_eq!(out.matches("</script>").count(), 3, "{words}");
        assert!(!out.contains('\u{2028}') && !out.contains('\u{2029}'));
    }
}

#[test]
fn the_library_goes_inside_the_file_with_its_licences() {
    let out = fill(&page(PREACT), &json!({}), &Value::Null);
    assert!(out.contains("htmPreact") && out.contains("MIT") && !out.contains("template:"));
    assert!(!fill(&page(""), &json!({}), &Value::Null).contains("htmPreact"), "and only when it is asked for");
}

#[test]
fn a_page_that_cannot_work_alone_is_refused_with_the_reason() {
    assert_eq!(problems(&page(PREACT)), Vec::<String>::new());
    assert_eq!(problems(&page("<a href=\"https://example.com\">a link to press</a> <img src=\"data:image/png;base64,AA\">")), Vec::<String>::new());
    let no_mark = page("").replace(DATA, "");
    for (bad, why) in [
        (no_mark, "never takes its data"),
        (page(DATA), "takes its data more than once"),
        (page("<script src=\"https://cdn.jsdelivr.net/x.js\"></script>"), "from the internet"),
        (page("<SCRIPT defer SRC='//cdn.example/x.js'></SCRIPT>"), "from the internet"),
        (page("<link rel=stylesheet href=https://fonts.googleapis.com/css2>"), "from the internet"),
        (page("<img alt=\"a > b\" src=\"http://example.com/a.png\">"), "from the internet"),
        (page("<style>@import 'x.css'</style>"), "from the internet"),
        (page("<style>p{background:url( \"https://e.com/a.png\")}</style>"), "from the internet"),
        (page("<script>fetch('/x')</script>"), "no connection"),
        (page("<script>new WebSocket('wss://x')</script>"), "no connection"),
        ("<p>x</p>".to_string() + DATA, "<!doctype html>"),
        (page(&"x".repeat(500_001)), "larger than 500 KB"),
    ] {
        let all = problems(&bad);
        assert!(all.iter().any(|p| p.contains(why)), "{why} in {all:?}");
    }
}

#[test]
fn it_fills_the_templates_of_its_kind() {
    let list: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyAllowAll), Arc::new(StdClock), Arc::new(StdIds), Arc::new(Templates), Arc::new(nuah_templates_html::TemplatesHtml)];
    let enabled = ["@nuah/db-memory", "@nuah/auth-local", "@nuah/policy-allow-all", "@nuah/clock-system", "@nuah/ids-random", "@nuah/templates", "@nuah/templates-html"].map(String::from).to_vec();
    let c = Core::start(&Distribution { name: "t".into(), catalog: Catalog(list), profile: Profile { name: "t".into(), enabled, ..Default::default() } }).unwrap_or_else(|p| panic!("{p:#?}"));
    let call = |op: &str, i: Value| c.call_as(&Identity::new("ann", "Ann", &[]), op, i, None).map(|r| r.output);
    let mut t = json!({"name": "Card", "description": "A card", "kind": "html", "example": {"name": "Ann"}, "body": page(""), "inputs": {"type": "object", "required": ["name"], "properties": {"name": {"type": "string"}}}});
    let id = call("templates.save", t.clone()).unwrap()["id"].clone();
    call("templates.approve", json!({"id": id})).unwrap();
    let out = call("templates.fill", json!({"id": id, "data": {"name": "Bo"}})).unwrap();
    assert_eq!((out["type"].as_str(), out["extension"].as_str()), (Some("text/html"), Some("html")));
    assert_eq!(read(out["text"].as_str().unwrap()), json!({"data": {"name": "Bo"}, "name": "Card", "version": 1}));
    t["body"] = json!("<p>no</p>");
    assert_eq!(call("templates.save", t.clone()).unwrap_err().reason.as_deref(), Some("templates.problems"));
    t["kind"] = json!("docx");
    assert_eq!(call("templates.save", t).unwrap_err().reason.as_deref(), Some("templates.kind_off"));
}
