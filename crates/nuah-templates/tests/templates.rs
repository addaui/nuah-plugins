// SPDX-License-Identifier: Apache-2.0
//! A person's templates: drafts, versions, the lock, and the kinds that fill them.
use nuah_adapters::*;
use nuah_kernel::*;
use nuah_templates::Templates;
use serde_json::{json, Value};
use std::sync::Arc;

/// A kind for the tests: the body with `{name}` replaced.
struct Plain;
impl Plugin for Plain {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/plain", "version": "1.0.0", "namespaces": ["plain"], "requires": {"extension_points": ["templates.kind@^1"]}, "provides": [{"extension_point": "templates.kind"}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("templates.kind", |_, i| {
            Ok(match (i["action"].as_str().unwrap(), i["kind"].as_str()) {
                ("about", _) => json!({"kind": "plain", "title": "Plain words"}),
                ("check", Some("plain")) => json!({"problems": if i["body"].as_str().unwrap().contains("{name}") { json!([]) } else { json!(["the body never says {name}"]) }}),
                ("fill", Some("plain")) => json!({"text": format!("{} (v{})", i["body"].as_str().unwrap().replace("{name}", i["data"]["name"].as_str().unwrap()), i["template"]["version"]), "type": "text/plain", "extension": "txt"}),
                _ => Value::Null,
            })
        });
    }
}

/// A product with one ready template.
struct Ready(&'static str, i64);
impl Plugin for Ready {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/ready", "version": "1.0.0", "namespaces": ["ready"], "requires": {"extension_points": ["templates.starter@^1"]}, "provides": [{"extension_point": "templates.starter"}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let mut t = content(self.0);
        t["key"] = json!("hello");
        t["version"] = json!(self.1);
        b.provide("templates.starter", move |_, _| Ok(json!({"templates": [t.clone()]})));
    }
}

fn content(body: &str) -> Value {
    json!({"name": "Hello", "description": "When someone is greeted", "kind": "plain", "body": body, "example": {"name": "Ann"},
        "inputs": {"type": "object", "required": ["name"], "properties": {"name": {"type": "string"}}}})
}

fn core(extra: Vec<Arc<dyn Plugin>>) -> Core {
    let mut enabled: Vec<String> = ["@nuah/db-memory", "@nuah/auth-local", "@nuah/policy-roles", "@nuah/clock-system", "@nuah/ids-random", "@nuah/templates"].map(String::from).to_vec();
    enabled.extend(extra.iter().map(|p| p.manifest().id));
    let mut list: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyRoles), Arc::new(StdClock), Arc::new(StdIds), Arc::new(Templates)];
    list.extend(extra);
    Core::start(&Distribution { name: "t".into(), catalog: Catalog(list), profile: Profile { name: "t".into(), enabled, ..Default::default() } }).unwrap_or_else(|p| panic!("{p:#?}"))
}
fn plain() -> Core {
    core(vec![Arc::new(Plain)])
}
fn who(n: &str) -> Identity {
    Identity::new(n, n, &["member"])
}
fn ask(c: &Core, w: &str, op: &str, i: Value) -> Result<Value> {
    c.call_as(&who(w), op, i, None).map(|r| r.output)
}
fn ok(c: &Core, op: &str, i: Value) -> Value {
    ask(c, "ann", op, i).unwrap_or_else(|e| panic!("{op}: {e:?}"))
}
fn no(c: &Core, op: &str, i: Value) -> Error {
    ask(c, "ann", op, i).expect_err(op)
}
/// A saved and approved template.
fn made(c: &Core, body: &str) -> String {
    let id = ok(c, "templates.save", content(body))["id"].as_str().unwrap().to_string();
    ok(c, "templates.approve", json!({"id": id}));
    id
}
/// The next version of it, approved.
fn next(c: &Core, id: &str, body: &str) {
    let mut t = content(body);
    t["id"] = json!(id);
    ok(c, "templates.save", t);
    ok(c, "templates.approve", json!({"id": id}));
}
fn filled(c: &Core, id: &str) -> String {
    ok(c, "templates.fill", json!({"id": id, "data": {"name": "Bo"}}))["text"].as_str().unwrap().to_string()
}

#[test]
fn a_draft_is_never_filled_and_approving_it_makes_a_version() {
    let c = plain();
    let id = ok(&c, "templates.save", content("Hi {name}"))["id"].as_str().unwrap().to_string();
    assert_eq!(no(&c, "templates.fill", json!({"id": id, "data": {"name": "Bo"}})).reason.as_deref(), Some("templates.not_approved"));
    assert_eq!(ok(&c, "templates.list", json!({"usable": true}))["templates"], json!([]));
    let row = ok(&c, "templates.list", json!({}))["templates"][0].clone();
    assert_eq!((&row["draft"], &row["version"], &row["available"]), (&json!(true), &Value::Null, &json!(true)));
    ok(&c, "templates.approve", json!({"id": id}));
    assert_eq!(filled(&c, &id), "Hi Bo (v1)");
    assert_eq!(no(&c, "templates.approve", json!({"id": id})).reason.as_deref(), Some("templates.no_draft"));
    let out = ok(&c, "templates.fill", json!({"id": id, "data": {"name": "Bo"}}));
    assert_eq!(out["template"], json!({"id": id, "name": "Hello", "version": 1}));
    assert_eq!((out["type"].as_str(), out["extension"].as_str()), (Some("text/plain"), Some("txt")));
}

#[test]
fn the_newest_version_is_used_until_one_is_locked_and_a_new_one_never_moves_the_lock() {
    let c = plain();
    let id = made(&c, "One {name}");
    next(&c, &id, "Two {name}");
    assert_eq!(filled(&c, &id), "Two Bo (v2)");
    ok(&c, "templates.lock", json!({"id": id, "version": 1}));
    assert_eq!(filled(&c, &id), "One Bo (v1)", "rolled back");
    next(&c, &id, "Three {name}");
    assert_eq!(filled(&c, &id), "One Bo (v1)");
    let row = ok(&c, "templates.list", json!({}))["templates"][0].clone();
    assert_eq!((&row["version"], &row["locked"], &row["newest"]), (&json!(1), &json!(true), &json!(3)));
    ok(&c, "templates.lock", json!({"id": id, "version": null}));
    assert_eq!(filled(&c, &id), "Three Bo (v3)");
    assert_eq!(no(&c, "templates.lock", json!({"id": id, "version": 9})).reason.as_deref(), Some("templates.no_version"));
    let v = ok(&c, "templates.versions", json!({"id": id}))["versions"].clone();
    assert_eq!(v.as_array().unwrap().iter().map(|v| v["version"].as_i64().unwrap()).collect::<Vec<_>>(), [3, 2, 1]);
    assert_eq!(ok(&c, "templates.get", json!({"id": id, "version": 2}))["body"], "Two {name}");
}

#[test]
fn a_draft_can_be_read_dropped_and_leaves_the_version_in_use_alone() {
    let c = plain();
    let id = made(&c, "One {name}");
    let mut t = content("Draft {name}");
    t["id"] = json!(id);
    ok(&c, "templates.save", t);
    assert_eq!(filled(&c, &id), "One Bo (v1)");
    assert_eq!(ok(&c, "templates.get", json!({"id": id, "draft": true}))["body"], "Draft {name}");
    assert_eq!(ok(&c, "templates.get", json!({"id": id}))["body"], "One {name}");
    ok(&c, "templates.draft.drop", json!({"id": id}));
    assert_eq!(ok(&c, "templates.list", json!({}))["templates"][0]["draft"], false);
    // a template that never had a version goes with its draft
    let only = ok(&c, "templates.save", content("x {name}"))["id"].clone();
    ok(&c, "templates.draft.drop", json!({"id": only}));
    assert_eq!(no(&c, "templates.get", json!({"id": only, "draft": true})).reason.as_deref(), Some("templates.none"));
}

#[test]
fn a_fork_is_a_template_of_its_own() {
    let c = plain();
    let id = made(&c, "One {name}");
    next(&c, &id, "Two {name}");
    let copy = ok(&c, "templates.fork", json!({"id": id, "version": 1, "name": "Mine"}))["id"].as_str().unwrap().to_string();
    next(&c, &id, "Three {name}");
    let out = ok(&c, "templates.fill", json!({"id": copy, "data": {"name": "Bo"}}));
    assert_eq!((out["text"].as_str(), out["template"]["name"].as_str()), (Some("One Bo (v1)"), Some("Mine")));
    ok(&c, "templates.remove", json!({"id": id}));
    assert_eq!(filled(&c, &copy), "One Bo (v1)");
    assert_eq!(no(&c, "templates.fill", json!({"id": id, "data": {"name": "Bo"}})).reason.as_deref(), Some("templates.none"));
}

#[test]
fn templates_are_the_persons_own() {
    let c = plain();
    let id = made(&c, "One {name}");
    assert_eq!(ask(&c, "bob", "templates.list", json!({})).unwrap()["templates"], json!([]));
    for op in ["templates.get", "templates.versions", "templates.approve", "templates.remove", "templates.fork"] {
        assert_eq!(ask(&c, "bob", op, json!({"id": id})).expect_err(op).reason.as_deref(), Some("templates.none"), "{op}");
    }
}

#[test]
fn a_kind_that_is_off_is_shown_and_not_offered() {
    let c = core(vec![Arc::new(Ready("Hi {name}", 1))]);
    let row = ok(&c, "templates.list", json!({}))["templates"][0].clone();
    assert_eq!((&row["name"], &row["available"]), (&json!("Hello"), &json!(false)));
    assert_eq!(ok(&c, "templates.list", json!({"usable": true}))["templates"], json!([]));
    assert_eq!(no(&c, "templates.fill", json!({"id": row["id"], "data": {"name": "Bo"}})).reason.as_deref(), Some("templates.kind_off"));
    assert_eq!(no(&c, "templates.save", content("Hi {name}")).reason.as_deref(), Some("templates.kind_off"));
}

#[test]
fn wrong_inputs_are_told_and_make_nothing() {
    let c = plain();
    let id = made(&c, "Hi {name}");
    let e = no(&c, "templates.fill", json!({"id": id, "data": {"nam": "Bo"}}));
    assert_eq!(e.reason.as_deref(), Some("templates.inputs"));
    assert!(e.message.contains("name is missing") && e.message.contains("nam is not one of the inputs"), "{}", e.message);
}

#[test]
fn a_template_that_does_not_work_with_its_own_example_is_not_saved() {
    let c = plain();
    let mut t = content("Hi {name}");
    t["example"] = json!({});
    assert!(no(&c, "templates.save", t.clone()).message.contains("the example: name is missing"));
    let e = no(&c, "templates.save", content("Hi"));
    assert_eq!(e.reason.as_deref(), Some("templates.problems"));
    assert!(e.message.contains("the body never says {name}"));
    assert_eq!(ok(&c, "templates.list", json!({}))["templates"], json!([]));
    // the same without keeping anything, for a look before a yes
    let seen = ok(&c, "templates.try", content("Hi {name}"));
    assert_eq!((&seen["problems"], &seen["text"]), (&json!([]), &json!("Hi Ann (vnull)")));
    assert_eq!(ok(&c, "templates.try", t)["text"], Value::Null);
    assert_eq!(ok(&c, "templates.list", json!({}))["templates"], json!([]));
}

#[test]
fn a_ready_template_needs_no_saving_and_a_changed_one_is_the_persons() {
    let c = core(vec![Arc::new(Plain), Arc::new(Ready("Ready {name}", 4))]);
    let row = ok(&c, "templates.list", json!({"usable": true}))["templates"][0].clone();
    assert_eq!((&row["starter"], &row["version"]), (&json!(true), &json!(4)));
    let id = row["id"].as_str().unwrap().to_string();
    assert_eq!(filled(&c, &id), "Ready Bo (v4)");
    next(&c, &id, "Mine {name}");
    assert_eq!(filled(&c, &id), "Mine Bo (v5)");
    ok(&c, "templates.lock", json!({"id": id, "version": 4}));
    assert_eq!(filled(&c, &id), "Ready Bo (v4)");
    assert_eq!(ok(&c, "templates.list", json!({}))["templates"].as_array().unwrap().len(), 1);
    // somebody else still has the ready one
    assert_eq!(ask(&c, "bob", "templates.fill", json!({"id": id, "data": {"name": "Bo"}})).unwrap()["text"], "Ready Bo (v4)");
    ok(&c, "templates.remove", json!({"id": id}));
    assert_eq!(ok(&c, "templates.list", json!({}))["templates"], json!([]), "a removed one stays away");
}
