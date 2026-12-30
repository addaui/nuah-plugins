// SPDX-License-Identifier: Apache-2.0
//! `@nuah/templates-json-render`: templates that are a form, described in JSON.
//!
//! The description is json-render's (https://github.com/vercel-labs/json-render, 0.24): `{root, elements}`, each element with a `type`, its
//! `props`, its `children` and when it is `visible`. Whoever shows it brings the components. What may be written here is less than the
//! library takes: only the parts below, and nothing that acts, watches, repeats or computes, so a description is only ever something to look at
//! and to answer.
//!
//! The functions are for whoever keeps such a form while it is answered: what is wrong with it, what it asks, and which answers fit.
use nuah_kernel::*;
use nuah_templates::inputs;
use serde_json::{json, Map, Value};

pub const KIND: &str = "form";
/// The most elements in a form, and the most a page inside one may weigh.
const MOST: usize = 200;
const MAX_PAGE: usize = 300_000;
/// The longest answer in words, and the longest value a page inside the form may give (as JSON).
const MAX_ANSWER: usize = 4000;
const DEEPEST: usize = 12;

/// How to write one, for a model.
pub const HOW: &str = r#"A form is {"root": "<key>", "elements": {"<key>": {"type", "props", "children": ["<key>"], "visible"}}}. `children` only for Section, Card and Columns; every element stands in one place, under the root.
Parts and their props (* is needed):
- Section {title, text}, Card {title}, Columns {}: hold others
- Text {text*}, Note {text*, tone: info|good|warning}, Table {columns*: [text], rows*: [[text]]}
- Questions, all with {name*, label*, hint, required, value}; `name` is short and unique, `value` is a first answer:
  TextField {long, placeholder}, Number {min, max, step, unit}, Slider {min*, max*, step, unit}, Switch {}, Date {} (YYYY-MM-DD)
  Choice {options*: [{value*, label*, hint}], many, important}: one, or several with `many`
  Compare {options*: [{value*, label*, html*}], important}: designs side by side as small whole pages, one is chosen
  Applet {html*, height}: a small whole page the person plays with; it gives its value with harness.submit(value)
`important`: choosing it sends the answers at once. Use it only when what comes next depends on it.
`visible` shows an element only for some answers: {"$state": "/answers/<name>", "eq": <value>} (or "neq", or "not": true, or nothing for any answer), or a list of these that must all hold. Use it for what you know now; it costs no further step.
Pages inside a form work without the internet, and take their colours from var(--background), var(--foreground), var(--primary), var(--primary-foreground), var(--muted-foreground) and var(--border)."#;

/// How a template of this kind takes its inputs, for a model that writes one.
pub const HOW_TEMPLATE: &str = r#"In a template any prop, or an entry of a list in it, can be {"$state": "/data/<input>"} (the input itself) or {"$template": "Words with ${/data/<input>}"}. A prop whose input was not given is left out."#;

pub struct TemplatesJsonRender;

/// A part: what its props are, whether it holds others, whether it asks something.
struct Part {
    props: Value,
    holds: bool,
    asks: bool,
}

fn part(kind: &str) -> Option<Part> {
    let word = |n: usize| json!({"type": "string", "maxLength": n});
    let (number, yes) = (|| json!({"type": "number"}), || json!({"type": "boolean"}));
    let list = |most: usize, items: Value| json!({"type": "array", "maxItems": most, "items": items});
    let option = |required: Value, more: Value| {
        let mut p = json!({"value": word(100), "label": word(200), "hint": word(300)});
        join(&mut p, more);
        json!({"type": "object", "required": required, "properties": p})
    };
    let measure = || json!({"min": number(), "max": number(), "step": number(), "unit": word(20)});
    let (required, props, holds, asks) = match kind {
        "Section" => (vec![], json!({"title": word(200), "text": word(4000)}), true, false),
        "Card" => (vec![], json!({"title": word(200)}), true, false),
        "Columns" => (vec![], json!({}), true, false),
        "Text" => (vec!["text"], json!({"text": word(4000)}), false, false),
        "Note" => (vec!["text"], json!({"text": word(2000), "tone": {"type": "string", "enum": ["info", "good", "warning"]}}), false, false),
        "Table" => (vec!["columns", "rows"], json!({"columns": list(12, word(100)), "rows": list(200, list(12, word(500)))}), false, false),
        "TextField" => (vec![], json!({"long": yes(), "placeholder": word(200)}), false, true),
        "Number" => (vec![], measure(), false, true),
        "Slider" => (vec!["min", "max"], measure(), false, true),
        "Switch" | "Date" => (vec![], json!({}), false, true),
        "Choice" => (vec!["options"], json!({"options": list(50, option(json!(["value", "label"]), json!({}))), "many": yes(), "important": yes()}), false, true),
        "Compare" => (vec!["options"], json!({"options": list(6, option(json!(["value", "label", "html"]), json!({"html": word(MAX_PAGE)}))), "important": yes()}), false, true),
        "Applet" => (vec!["html"], json!({"html": word(MAX_PAGE), "height": number()}), false, true),
        _ => return None,
    };
    let (mut all, mut needed) = (props, required);
    if asks {
        needed.extend(["name", "label"]);
        // what fits as an answer is looked at by `fits`
        join(&mut all, json!({"name": word(40), "label": word(300), "hint": word(500), "required": yes(), "value": {}}));
    }
    Some(Part { props: json!({"type": "object", "required": needed, "properties": all}), holds, asks })
}

fn join(to: &mut Value, more: Value) {
    if let (Some(to), Value::Object(more)) = (to.as_object_mut(), more) {
        to.extend(more);
    }
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

/// Whether something in here waits for an input of the template.
fn open(v: &Value) -> bool {
    match v {
        Value::Object(o) => o.contains_key("$state") || o.contains_key("$template") || o.values().any(open),
        Value::Array(a) => a.iter().any(open),
        _ => false,
    }
}

/// An expression that is none we know, anywhere in the props.
fn foreign(v: &Value) -> Option<String> {
    match v {
        Value::Object(o) => match o.keys().find(|k| k.starts_with('$')) {
            Some(k) if k != "$state" && k != "$template" => Some(format!("{k} is not something a form can say")),
            Some(k) if o.len() > 1 => Some(format!("{k} stands alone in its object")),
            Some(k) => match o[k].as_str() {
                Some(p) if k == "$state" && !p.starts_with("/data/") => Some("$state in props reads only the inputs, /data/...".into()),
                Some(_) => None,
                None => Some(format!("{k} takes text")),
            },
            None => o.values().find_map(foreign),
        },
        Value::Array(a) => a.iter().find_map(foreign),
        _ => None,
    }
}

fn good_name(n: &str) -> bool {
    n.starts_with(|c: char| c.is_ascii_alphabetic()) && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// The conditions of an element, each on its own.
fn conditions(e: &Value) -> Vec<&Value> {
    match &e["visible"] {
        Value::Null => vec![],
        Value::Array(all) => all.iter().collect(),
        one => vec![one],
    }
}

fn condition_problem(c: &Value, names: &[String]) -> Option<String> {
    let Some(o) = c.as_object() else { return Some("visible is a condition on an answer, or a list of them".into()) };
    if let Some(k) = o.keys().find(|k| !["$state", "eq", "neq", "not"].contains(&k.as_str())) {
        return Some(format!("visible cannot say {k}"));
    }
    match s(c, "$state").strip_prefix("/answers/") {
        Some(n) if names.iter().any(|x| x == n) => None,
        Some(n) => Some(format!("visible asks for the answer {n}, and no question has that name")),
        None => Some("visible reads an answer: {\"$state\": \"/answers/<name>\"}".into()),
    }
}

/// Everything wrong with a form, in words. Props that wait for an input are looked at once it is there.
pub fn problems(form: &Value) -> Vec<String> {
    let mut out = vec![];
    let (Some(o), Some(elements)) = (form.as_object(), form["elements"].as_object()) else { return vec!["a form is an object with root and elements".into()] };
    if let Some(k) = o.keys().find(|k| *k != "root" && *k != "elements") {
        out.push(format!("a form has no {k}, only root and elements"));
    }
    if elements.len() > MOST {
        return vec![format!("the form has more than {MOST} elements")];
    }
    let root = s(form, "root");
    if !elements.contains_key(root) {
        return vec!["root is not the key of one of the elements".into()];
    }
    let names: Vec<String> = elements.values().filter(|e| part(s(e, "type")).is_some_and(|p| p.asks)).map(|e| s(&e["props"], "name").to_string()).collect();
    let mut under: Map<String, Value> = Map::new();
    for (key, e) in elements {
        let mut say = |what: String| out.push(format!("{key}: {what}"));
        let Some(fields) = e.as_object() else {
            say("is not an element".into());
            continue;
        };
        if let Some(k) = fields.keys().find(|k| !["type", "props", "children", "visible"].contains(&k.as_str())) {
            say(format!("an element has no {k}, only type, props, children and visible"));
        }
        let kind = s(e, "type");
        let Some(p) = part(kind) else {
            say(format!("{} is not one of the parts", if kind.is_empty() { "nothing" } else { kind }));
            continue;
        };
        let none = json!({});
        let props = if e["props"].is_null() { &none } else { &e["props"] };
        if let Some(why) = foreign(props) {
            say(why);
            continue;
        }
        // what waits for an input is neither missing nor wrong yet
        let (mut now, mut rules) = (props.clone(), p.props.clone());
        let waiting: Vec<String> = props.as_object().into_iter().flatten().filter(|(_, v)| open(v)).map(|(k, _)| k.clone()).collect();
        for k in &waiting {
            if !rules["properties"].as_object().is_some_and(|r| r.contains_key(k)) {
                say(format!("{k} is not one of the props of {kind}"));
            }
            now.as_object_mut().map(|n| n.remove(k));
            if let Some(r) = rules["required"].as_array_mut() {
                r.retain(|x| x != k);
            }
        }
        inputs::problems(&rules, &now).into_iter().for_each(|w| say(format!("{kind}, {w}").replace("is not one of the inputs", &format!("is not one of the props of {kind}"))));
        if p.asks {
            let name = s(props, "name");
            if waiting.iter().any(|k| k == "name") {
                say("a name is written out, not taken from an input".into());
            } else if !name.is_empty() && !good_name(name) {
                say(format!("the name {name} has something else than letters, digits, _ and -, or does not start with a letter"));
            } else if !name.is_empty() && names.iter().filter(|n| *n == name).count() > 1 {
                say(format!("the name {name} is there more than once"));
            }
            if waiting.is_empty() && !props["value"].is_null() && !fits(kind, props, &props["value"]) {
                say("its value is not an answer that fits".into());
            }
            if let (Some(min), Some(max)) = (props["min"].as_f64(), props["max"].as_f64()) {
                if min >= max {
                    say("min is not smaller than max".into());
                }
            }
            if props["options"].as_array().is_some_and(|l| l.is_empty()) {
                say("there is nothing to choose".into());
            }
        }
        if let Some(why) = conditions(e).into_iter().find_map(|c| condition_problem(c, &names)) {
            say(why);
        }
        let children = e["children"].as_array().cloned().unwrap_or_default();
        if !children.is_empty() && !p.holds {
            say(format!("{kind} holds no other elements"));
        }
        for c in &children {
            match c.as_str().filter(|c| elements.contains_key(*c)) {
                None => say(format!("its child {} is not one of the elements", c.as_str().unwrap_or("?"))),
                Some(c) if c == root => say("the root stands under nothing".into()),
                Some(c) => {
                    if under.insert(c.into(), json!(key)).is_some() {
                        say(format!("its child {c} already stands somewhere else"));
                    }
                }
            }
        }
    }
    if out.is_empty() {
        // each has one place, so what the root does not reach stands nowhere, or in a ring
        let mut seen = vec![];
        reach(form, root, 0, &mut |k, _| seen.push(k.to_string()));
        for k in elements.keys().filter(|k| !seen.contains(k)) {
            out.push(format!("{k}: stands under nothing that is shown: name it in the children of another, at most {DEEPEST} deep"));
        }
    }
    if out.len() > 10 {
        let more = out.len() - 10;
        out.truncate(10);
        out.push(format!("and {more} more"));
    }
    out
}

/// Every element from here down, in the order it is shown.
fn reach<'a>(form: &'a Value, key: &'a str, depth: usize, each: &mut impl FnMut(&'a str, &'a Value)) {
    if depth > DEEPEST {
        return;
    }
    let e = &form["elements"][key];
    each(key, e);
    for c in e["children"].as_array().into_iter().flatten().filter_map(|c| c.as_str()) {
        reach(form, c, depth + 1, each);
    }
}

/// The form with the inputs in it: no prop waits for anything any more.
pub fn fill(form: &Value, data: &Value) -> Value {
    let mut out = form.clone();
    for e in out["elements"].as_object_mut().into_iter().flat_map(|e| e.values_mut()) {
        if let Some(p) = e.get_mut("props") {
            *p = put_in(p, data).unwrap_or_else(|| json!({}));
        }
    }
    out
}

fn put_in(v: &Value, data: &Value) -> Option<Value> {
    let at = |path: &str| data.pointer(path.strip_prefix("/data").unwrap_or(path)).filter(|x| !x.is_null()).cloned();
    match v {
        Value::Object(o) => {
            if let Some(path) = o.get("$state").and_then(|p| p.as_str()) {
                return at(path);
            }
            if let Some(words) = o.get("$template").and_then(|p| p.as_str()) {
                let (mut out, mut rest) = (String::new(), words);
                while let Some((before, tail)) = rest.split_once("${") {
                    let Some((path, after)) = tail.split_once('}') else { break };
                    out.push_str(before);
                    match at(path.trim()) {
                        Some(Value::String(w)) => out.push_str(&w),
                        Some(x) => out.push_str(&x.to_string()),
                        None => {}
                    }
                    rest = after;
                }
                out.push_str(rest);
                return Some(json!(out));
            }
            Some(o.iter().filter_map(|(k, x)| Some((k.clone(), put_in(x, data)?))).collect::<Map<_, _>>().into())
        }
        Value::Array(a) => Some(a.iter().filter_map(|x| put_in(x, data)).collect()),
        x => Some(x.clone()),
    }
}

fn empty(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::String(t) => t.trim().is_empty(),
        Value::Array(a) => a.is_empty(),
        _ => false,
    }
}

/// A day that is one: 2028-02-29.
fn day(t: &str) -> bool {
    let n: Vec<Option<u32>> = t.split('-').map(|p| p.parse().ok()).collect();
    let [Some(y), Some(m), Some(d)] = n[..] else { return false };
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let last = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    t.len() == 10 && t.is_ascii() && (1..=12).contains(&m) && d >= 1 && d <= last[m as usize - 1]
}

/// Whether this is an answer to a question of this type.
fn fits(kind: &str, props: &Value, v: &Value) -> bool {
    let offered = |v: &Value| v.is_string() && props["options"].as_array().into_iter().flatten().any(|o| o["value"] == *v);
    match kind {
        "TextField" => v.as_str().is_some_and(|t| t.chars().count() <= MAX_ANSWER),
        "Number" | "Slider" => v.as_f64().is_some_and(|n| props["min"].as_f64().is_none_or(|m| n >= m) && props["max"].as_f64().is_none_or(|m| n <= m)),
        "Switch" => v.is_boolean(),
        "Date" => v.as_str().is_some_and(|t| t.is_empty() || day(t)),
        "Choice" if props["many"] == true => v.as_array().is_some_and(|a| a.len() <= 50 && a.iter().all(offered)),
        "Choice" | "Compare" => offered(v),
        "Applet" => v.to_string().len() <= MAX_ANSWER,
        _ => false,
    }
}

/// Whether a condition holds, as the library reads it.
fn holds(c: &Value, answers: &Value) -> bool {
    let v = s(c, "$state").strip_prefix("/answers/").map(|n| &answers[n]).unwrap_or(&Value::Null);
    let same = |a: &Value, b: &Value| a == b || (a.is_number() && a.as_f64() == b.as_f64());
    let truth = match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(t) => !t.is_empty(),
        Value::Number(n) => n.as_f64() != Some(0.0),
        _ => true,
    };
    let is = if let Some(x) = c.get("eq") { same(v, x) } else if let Some(x) = c.get("neq") { !same(v, x) } else { truth };
    is != (c["not"] == true)
}

/// The questions that are shown with these answers, in the order they are shown: `(type, props)`.
pub fn questions<'a>(form: &'a Value, answers: &Value) -> Vec<(&'a str, &'a Value)> {
    fn look<'a>(form: &'a Value, key: &'a str, answers: &Value, depth: usize, out: &mut Vec<(&'a str, &'a Value)>) {
        let e = &form["elements"][key];
        if depth > DEEPEST || !conditions(e).into_iter().all(|c| holds(c, answers)) {
            return;
        }
        if part(s(e, "type")).is_some_and(|p| p.asks) {
            out.push((s(e, "type"), &e["props"]));
        }
        for c in e["children"].as_array().into_iter().flatten().filter_map(|c| c.as_str()) {
            look(form, c, answers, depth + 1, out);
        }
    }
    let mut out = vec![];
    look(form, s(form, "root"), answers, 0, &mut out);
    out
}

/// The answers that are answers to this form, shown or not; the rest is dropped.
pub fn kept(form: &Value, answers: &Value) -> Value {
    let mut out = Map::new();
    for e in form["elements"].as_object().into_iter().flat_map(|e| e.values()).filter(|e| part(s(e, "type")).is_some_and(|p| p.asks)) {
        let name = s(&e["props"], "name");
        if let Some(v) = answers.get(name).filter(|v| !v.is_null() && fits(s(e, "type"), &e["props"], v)) {
            out.insert(name.into(), v.clone());
        }
    }
    out.into()
}

/// The first answers a form brings along.
pub fn first(form: &Value) -> Value {
    let all: Map<String, Value> = form["elements"].as_object().into_iter().flat_map(|e| e.values()).filter(|e| !e["props"]["value"].is_null()).map(|e| (s(&e["props"], "name").to_string(), e["props"]["value"].clone())).collect();
    kept(form, &all.into())
}

/// The labels of the questions that are shown, need an answer and have none.
pub fn missing(form: &Value, answers: &Value) -> Vec<String> {
    questions(form, answers).into_iter().filter(|(_, p)| p["required"] == true && empty(&answers[s(p, "name")])).map(|(_, p)| s(p, "label").to_string()).collect()
}

/// The answers to what is shown, one line each, for a model: the label, the name, and what was answered. Lines in an answer are kept inside its
/// own, so that no answer can look like another one.
pub fn told(form: &Value, answers: &Value) -> String {
    let mut out = vec![];
    for (kind, p) in questions(form, answers) {
        let (name, v) = (s(p, "name"), &answers[s(p, "name")]);
        let label_of = |v: &Value| p["options"].as_array().into_iter().flatten().find(|o| o["value"] == *v).map(|o| s(o, "label").to_string()).unwrap_or_default();
        // an option is told by its value too, beside the name: that is what a condition compares with
        let value = match (kind, v) {
            ("Choice", Value::Array(all)) => format!("={}", all.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(",")),
            ("Choice" | "Compare", Value::String(t)) => format!("={t}"),
            _ => String::new(),
        };
        let said = match (kind, v) {
            (_, v) if empty(v) => "no answer".into(),
            ("Choice", Value::Array(all)) => all.iter().map(label_of).collect::<Vec<_>>().join(", "),
            ("Choice" | "Compare", v) => label_of(v),
            (_, Value::Bool(b)) => (if *b { "yes" } else { "no" }).into(),
            (_, Value::String(t)) => t.replace('\n', "\n  "),
            ("Number" | "Slider", v) => format!("{v} {}", s(p, "unit")).trim().into(),
            (_, v) => v.to_string(),
        };
        out.push(format!("- {} [{name}{value}]: {said}", s(p, "label").replace('\n', " ")));
    }
    out.join("\n")
}

fn read(body: &str) -> std::result::Result<Value, String> {
    serde_json::from_str(body).map_err(|e| format!("the form is not JSON: {e}"))
}

impl Plugin for TemplatesJsonRender {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({
            "id": "@nuah/templates-json-render", "version": "0.1.0", "name": "Templates: forms", "namespaces": ["templates-json-render"],
            "description": "Templates that are a form described in JSON, in the format of json-render: the data goes in, and a form whose parts are all known comes out",
            "requires": {"extension_points": ["templates.kind@^1"]},
            "provides": [{"extension_point": "templates.kind"}]
        }))
        .expect("the templates-json-render manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.provide("templates.kind", |_, i| {
            let body = i["body"].as_str().unwrap_or("");
            Ok(match i["action"].as_str() {
                Some("about") => json!({"kind": KIND, "title": "Form"}),
                Some("check") if i["kind"] == KIND => json!({"problems": read(body).map_or_else(|e| vec![e], |f| problems(&f))}),
                Some("fill") if i["kind"] == KIND => match read(body) {
                    Err(e) => json!({"problems": [e]}),
                    Ok(f) => {
                        let form = fill(&f, &i["data"]);
                        json!({"text": form.to_string(), "type": "application/json", "extension": "json", "problems": problems(&form)})
                    }
                },
                _ => Value::Null,
            })
        });
    }
}
