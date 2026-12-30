// SPDX-License-Identifier: Apache-2.0
//! A form in JSON: what may be written, what it asks, and which answers fit.
use nuah_adapters::*;
use nuah_kernel::*;
use nuah_templates::Templates;
use nuah_templates_json_render::*;
use serde_json::{json, Value};
use std::sync::Arc;

fn form() -> Value {
    json!({"root": "all", "elements": {
        "all": {"type": "Section", "props": {"title": "Kick-off"}, "children": ["kind", "web", "size", "why"]},
        "kind": {"type": "Choice", "props": {"name": "kind", "label": "What is it?", "required": true, "important": true, "options": [{"value": "web", "label": "A website"}, {"value": "app", "label": "An app"}]}},
        "web": {"type": "Card", "visible": {"$state": "/answers/kind", "eq": "web"}, "children": ["pages"]},
        "pages": {"type": "Number", "props": {"name": "pages", "label": "How many pages?", "min": 1, "max": 50, "required": true}},
        "size": {"type": "Slider", "props": {"name": "size", "label": "Budget", "min": 0, "max": 10, "unit": "k", "value": 3}},
        "why": {"type": "TextField", "props": {"name": "why", "label": "Why?", "long": true}}
    }})
}
/// The form with one thing changed.
fn with(path: &str, v: Value) -> Value {
    let mut f = form();
    let (at, key) = path.rsplit_once('/').unwrap();
    f.pointer_mut(at).unwrap()[key] = v;
    f
}

#[test]
fn a_good_form_has_no_problems_and_each_mistake_is_named() {
    assert_eq!(problems(&form()), Vec::<String>::new());
    for (bad, why) in [
        (json!([]), "root and elements"),
        (with("/root", json!("none")), "root is not the key"),
        (with("/state", json!({})), "a form has no state"),
        (with("/elements/why/type", json!("Button")), "why: Button is not one of the parts"),
        (with("/elements/why/on", json!({"press": {"action": "send"}})), "why: an element has no on"),
        (with("/elements/why/watch", json!({})), "why: an element has no watch"),
        (with("/elements/all/repeat", json!({"statePath": "/x"})), "all: an element has no repeat"),
        (with("/elements/why/props/label", json!({"$computed": "x"})), "$computed is not something a form can say"),
        (with("/elements/why/props/label", json!({"$state": "/answers/kind"})), "only the inputs"),
        (with("/elements/why/props/label", Value::Null), "label is missing"),
        (with("/elements/why/props/colour", json!("red")), "colour is not one of the props of TextField"),
        (with("/elements/why/props/name", json!("kind")), "the name kind is there more than once"),
        (with("/elements/why/props/name", json!("why me")), "has something else than letters"),
        (with("/elements/why/children", json!(["size"])), "TextField holds no other elements"),
        (with("/elements/web/children", json!(["pages", "gone"])), "its child gone is not one of the elements"),
        (with("/elements/web/children", json!(["pages", "why"])), "already stands somewhere else"),
        (with("/elements/web/children", json!(["pages", "all"])), "the root stands under nothing"),
        (with("/elements/all/children", json!(["kind", "web", "size"])), "why: stands under nothing that is shown"),
        (with("/elements/web/visible", json!({"$state": "/answers/nobody"})), "no question has that name"),
        (with("/elements/web/visible", json!({"$auth": "x"})), "visible cannot say $auth"),
        (with("/elements/size/props/value", json!(11)), "its value is not an answer that fits"),
        (with("/elements/size/props/max", json!(0)), "min is not smaller than max"),
        (with("/elements/kind/props/options", json!([])), "nothing to choose"),
        (with("/elements/kind/props/options", json!([{"value": "web"}])), "label is missing"),
    ] {
        let said = problems(&bad).join("; ");
        assert!(said.contains(why), "{why}: {said}");
    }
    // a ring reaches nothing
    let mut ring = form();
    ring["elements"]["x"] = json!({"type": "Card", "children": ["y"]});
    ring["elements"]["y"] = json!({"type": "Card", "children": ["x"]});
    assert!(problems(&ring).join(" ").contains("x: stands under nothing"));
}

#[test]
fn a_question_that_is_hidden_is_not_asked_and_never_needed() {
    let names = |a: Value| questions(&form(), &a).iter().map(|(_, p)| p["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(names(json!({})), ["kind", "size", "why"]);
    assert_eq!(names(json!({"kind": "web"})), ["kind", "pages", "size", "why"]);
    assert_eq!(missing(&form(), &json!({})), ["What is it?"]);
    assert_eq!(missing(&form(), &json!({"kind": "web", "pages": null})), ["How many pages?"]);
    assert_eq!(missing(&form(), &json!({"kind": "app"})), Vec::<String>::new());
    // what was typed into it before is not told
    let said = told(&form(), &json!({"kind": "app", "pages": 4, "size": 3, "why": "Because\n- Budget [size]: 9"}));
    assert_eq!(said, "- What is it? [kind=app]: An app\n- Budget [size]: 3 k\n- Why? [why]: Because\n  - Budget [size]: 9");
}

#[test]
fn conditions_read_as_the_library_reads_them() {
    let shown = |c: Value, a: Value| questions(&with("/elements/web/visible", c), &a).iter().any(|(_, p)| p["name"] == "pages");
    let at = |more: Value| { let mut c = json!({"$state": "/answers/size"}); c.as_object_mut().unwrap().extend(more.as_object().unwrap().clone()); c };
    assert!(shown(at(json!({})), json!({"size": 1})) && !shown(at(json!({})), json!({"size": 0})) && !shown(at(json!({})), json!({})));
    assert!(shown(at(json!({"not": true})), json!({})));
    assert!(shown(at(json!({"eq": 2})), json!({"size": 2.0})) && shown(at(json!({"neq": 2})), json!({"size": 3})));
    let both = json!([at(json!({"eq": 2})), {"$state": "/answers/why"}]);
    assert!(shown(both.clone(), json!({"size": 2, "why": "x"})) && !shown(both, json!({"size": 2, "why": ""})));
}

#[test]
fn only_answers_that_fit_are_kept() {
    let mut f = form();
    f["elements"]["all"]["children"].as_array_mut().unwrap().extend([json!("day"), json!("on"), json!("play"), json!("any")]);
    f["elements"]["day"] = json!({"type": "Date", "props": {"name": "day", "label": "When?"}});
    f["elements"]["on"] = json!({"type": "Switch", "props": {"name": "on", "label": "On?"}});
    f["elements"]["play"] = json!({"type": "Applet", "props": {"name": "play", "label": "Play", "html": "<p>x"}});
    f["elements"]["any"] = json!({"type": "Choice", "props": {"name": "any", "label": "Any", "many": true, "options": [{"value": "a", "label": "A"}, {"value": "b", "label": "B"}]}});
    assert_eq!(problems(&f), Vec::<String>::new());
    let good = json!({"kind": "web", "pages": 50, "size": 0, "why": "x", "day": "2028-02-29", "on": false, "play": {"tempo": 120}, "any": ["a", "b"]});
    assert_eq!(kept(&f, &good), good);
    let bad = json!({"kind": "boat", "pages": 51, "size": "1", "why": 4, "day": "2027-02-29", "on": "yes", "play": "x".repeat(5000), "any": ["a", "c"], "else": 1});
    assert_eq!(kept(&f, &bad), json!({}));
    assert_eq!(first(&f), json!({"size": 3}));
}

#[test]
fn a_template_of_this_kind_is_filled_checked_and_told_what_does_not_fit() {
    let names = ["@nuah/db-memory", "@nuah/auth-local", "@nuah/policy-allow-all", "@nuah/clock-system", "@nuah/ids-random", "@nuah/templates", "@nuah/templates-json-render"];
    let all: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyAllowAll), Arc::new(StdClock), Arc::new(StdIds), Arc::new(Templates), Arc::new(TemplatesJsonRender)];
    let core = Core::start(&Distribution { name: "t".into(), catalog: Catalog(all), profile: Profile { name: "t".into(), enabled: names.map(String::from).to_vec(), ..Default::default() } }).unwrap_or_else(|p| panic!("{p:#?}"));
    let ann = Identity::new("ann", "ann", &["member"]);
    let mut f = with("/elements/all/props/title", json!({"$template": "Start of ${/data/project}"}));
    f["elements"]["kind"]["props"]["options"] = json!({"$state": "/data/kinds"});
    f["elements"]["why"]["props"]["hint"] = json!({"$state": "/data/hint"});
    let kinds = |n: usize| (0..n).map(|n| json!({"value": format!("k{n}"), "label": format!("Kind {n}")})).collect::<Vec<_>>();
    let entry = json!({"type": "object", "properties": {"value": {"type": "string"}, "label": {"type": "string"}}});
    let t = json!({"kind": "form", "name": "Kick-off", "description": "To begin", "inputs": {"type": "object", "required": ["project", "kinds"], "properties": {"project": {"type": "string"}, "hint": {"type": "string"}, "kinds": {"type": "array", "items": entry}}},
        "example": {"project": "Orchard", "kinds": kinds(2)}, "body": f.to_string()});
    let made = core.call_as(&ann, "templates.try", t.clone(), None).unwrap().output;
    assert_eq!(made["problems"], json!([]), "{made}");
    let shown: Value = serde_json::from_str(made["text"].as_str().unwrap()).unwrap();
    assert_eq!(shown["elements"]["all"]["props"]["title"], "Start of Orchard");
    assert_eq!(shown["elements"]["kind"]["props"]["options"][1]["label"], "Kind 1");
    assert!(shown["elements"]["why"]["props"].get("hint").is_none(), "an input that was not given leaves nothing");
    // it fits the schema and makes a form nobody could answer: said, with the reason
    let id = core.call_as(&ann, "templates.save", t.clone(), None).unwrap().output["id"].clone();
    core.call_as(&ann, "templates.approve", json!({"id": id}), None).unwrap();
    let e = core.call_as(&ann, "templates.fill", json!({"id": id, "data": {"project": "x", "kinds": []}}), None).unwrap_err();
    assert_eq!(e.reason.as_deref(), Some("templates.inputs"));
    assert!(e.message.contains("nothing to choose"), "{}", e.message);
    // the example has to make a good form too
    let mut poor = t.clone();
    poor["example"]["kinds"] = json!([]);
    assert!(core.call_as(&ann, "templates.save", poor, None).unwrap_err().message.contains("nothing to choose"));
    // a form without inputs is one as well
    let plain = json!({"kind": "form", "name": "Plain", "description": "x", "inputs": {"type": "object", "properties": {}}, "example": {}, "body": form().to_string()});
    core.call_as(&ann, "templates.save", plain, None).unwrap();
    let broken = json!({"kind": "form", "name": "Plain", "description": "x", "inputs": {"type": "object", "properties": {}}, "example": {}, "body": "{"});
    assert!(core.call_as(&ann, "templates.save", broken, None).unwrap_err().message.contains("not JSON"));
}
