// SPDX-License-Identifier: Apache-2.0
//! The inputs of a template: a small JSON Schema, checked with every problem told at once and named by where it is, so that whoever
//! fills it in (often a model) can mend all of it in one go.
use serde_json::Value;

/// The most problems told at a time.
const MOST: usize = 10;
const DEEPEST: usize = 6;
const KNOWN: [&str; 10] = ["type", "title", "description", "properties", "required", "items", "enum", "maxLength", "maxItems", "additionalProperties"];
const TYPES: [&str; 6] = ["object", "array", "string", "number", "integer", "boolean"];

fn at(path: &str, what: &str) -> String {
    if path.is_empty() { what.to_string() } else { format!("{path}: {what}") }
}

fn under(path: &str, key: &str) -> String {
    if path.is_empty() { key.to_string() } else { format!("{path}, {key}") }
}

/// What a schema says that cannot be checked. Empty when it is good.
pub fn schema_problems(schema: &Value) -> Vec<String> {
    let mut out = vec![];
    if schema["type"] != "object" {
        return vec!["the inputs must be an object".into()];
    }
    // one that takes none says so: a form that is the same each time
    if !schema["properties"].is_object() {
        return vec!["the inputs have no properties".into()];
    }
    look(schema, "", 0, &mut out);
    cut(out)
}

fn look(s: &Value, path: &str, depth: usize, out: &mut Vec<String>) {
    let Some(o) = s.as_object() else { return out.push(at(path, "is not a description of an input")) };
    if depth > DEEPEST {
        return out.push(at(path, "is too deep"));
    }
    for k in o.keys().filter(|k| !KNOWN.contains(&k.as_str())) {
        out.push(at(path, &format!("{k} is not something an input can say")));
    }
    let kind = s["type"].as_str().unwrap_or("nothing");
    if !TYPES.contains(&kind) {
        return out.push(at(path, &format!("{kind} is not a type")));
    }
    if kind == "object" {
        let none = Default::default();
        let props = s["properties"].as_object().unwrap_or(&none);
        for r in s["required"].as_array().into_iter().flatten().filter_map(|r| r.as_str()).filter(|r| !props.contains_key(*r)) {
            out.push(at(path, &format!("{r} is required and is not one of the inputs")));
        }
        for (k, v) in props {
            look(v, &under(path, k), depth + 1, out);
        }
    }
    if kind == "array" {
        if s["items"].is_null() { out.push(at(path, "says nothing about its items")) } else { look(&s["items"], path, depth + 1, out) }
    }
}

/// What is wrong with what was given, in words. Empty when it fits.
pub fn problems(schema: &Value, data: &Value) -> Vec<String> {
    if !data.is_object() {
        return vec!["the inputs must be an object".into()];
    }
    let mut out = vec![];
    check(schema, data, "", "", &mut out);
    cut(out)
}

fn cut(mut all: Vec<String>) -> Vec<String> {
    if all.len() > MOST {
        let more = all.len() - MOST;
        all.truncate(MOST);
        all.push(format!("and {more} more"));
    }
    all
}

/// `path` is where the thing is, `name` what it is called there.
fn check(s: &Value, v: &Value, path: &str, name: &str, out: &mut Vec<String>) {
    let mut say = |what: String| out.push(at(path, &if name.is_empty() { what } else { format!("{name} {what}") }));
    match s["type"].as_str().unwrap_or("") {
        "string" => {
            let Some(t) = v.as_str() else { return say("must be text".into()) };
            if let Some(options) = s["enum"].as_array().filter(|o| !o.iter().any(|x| x == v)) {
                return say(format!("must be one of {}", options.iter().filter_map(|o| o.as_str()).collect::<Vec<_>>().join(", ")));
            }
            if let Some(most) = s["maxLength"].as_u64().filter(|m| t.chars().count() as u64 > *m) {
                say(format!("is longer than {most} characters"));
            }
        }
        "integer" if v.as_i64().is_none() => say("must be a whole number".into()),
        "number" if !v.is_number() => say("must be a number".into()),
        "boolean" if !v.is_boolean() => say("must be true or false".into()),
        "array" => {
            let Some(all) = v.as_array() else { return say("must be a list".into()) };
            if let Some(most) = s["maxItems"].as_u64().filter(|m| all.len() as u64 > *m) {
                say(format!("has more than {most} entries"));
            }
            for (n, x) in all.iter().enumerate() {
                let here = if name.is_empty() { format!("{}", n + 1) } else { format!("{name} {}", n + 1) };
                check(&s["items"], x, &under(path, &here), "", out);
            }
        }
        "object" => {
            let Some(o) = v.as_object() else { return say("must be an object".into()) };
            let inside = if name.is_empty() { path.to_string() } else { under(path, name) };
            let none = Default::default();
            let props = s["properties"].as_object().unwrap_or(&none);
            for r in s["required"].as_array().into_iter().flatten().filter_map(|r| r.as_str()) {
                // blank words are none
                if o.get(r).is_none_or(|x| x.is_null() || x.as_str().is_some_and(|t| t.trim().is_empty())) {
                    out.push(at(&inside, &format!("{r} is missing")));
                }
            }
            for (k, x) in o.iter().filter(|(_, x)| !x.is_null()) {
                match props.get(k) {
                    Some(p) => check(p, x, &inside, k, out),
                    None => out.push(at(&inside, &format!("{k} is not one of the inputs"))),
                }
            }
        }
        _ => {}
    }
}
