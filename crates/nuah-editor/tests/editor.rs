// SPDX-License-Identifier: Apache-2.0
use nuah_adapters::*;
use nuah_editor::{check_elements, check_elements_since, Editor};
use nuah_kernel::*;
use nuah_prefs::{pref_answer, Prefs};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

/// An element plugin that is only its Manifest and its module.
struct El(Value);
impl Plugin for El {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(self.0.clone()).unwrap()
    }
    fn browser_files(&self) -> &'static [(&'static str, &'static [u8])] {
        &[("index.js", b"export default function register() {}")]
    }
}
fn element_plugin(id: &str, kinds: Value) -> El {
    let ns = id.split('/').nth(1).unwrap().replace('-', "");
    El(json!({"id": id, "version": "1.0.0", "namespaces": [ns], "requires": {"extension_points": ["editor.element@^1"]},
        "provides": [{"extension_point": "editor.element", "data": {"kinds": kinds}}], "browser": {"editor.element": "index.js"}}))
}
fn decl(kind: &str, extra: Value) -> Value {
    let mut d = json!({"kind": kind, "version": 1, "shape": "card", "placement": "block", "label": {"en": kind}});
    for (k, v) in extra.as_object().unwrap() {
        d[k] = v.clone();
    }
    d
}
fn start(extra: Vec<Arc<dyn Plugin>>, on: &[&str]) -> Core {
    let mut list: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyRoles), Arc::new(StdClock), Arc::new(StdIds)];
    list.extend(extra);
    let mut enabled: Vec<String> = ["@nuah/db-memory", "@nuah/auth-local", "@nuah/policy-roles", "@nuah/clock-system", "@nuah/ids-random"].map(String::from).to_vec();
    enabled.extend(on.iter().map(|s| s.to_string()));
    Core::start(&Distribution { name: "t".into(), catalog: Catalog(list), profile: Profile { name: "t".into(), enabled, ..Default::default() } }).unwrap_or_else(|p| panic!("{p:#?}"))
}
fn who(roles: &[&str]) -> Identity {
    Identity::new("p1", "p1", roles)
}

#[test]
fn elements_lists_kinds_from_provides_data() {
    let core = start(vec![
        Arc::new(Editor),
        Arc::new(element_plugin("@t/mermaid", json!([decl("@t/mermaid/diagram", json!({"state": "text", "accepts": [".mmd"]}))]))),
        Arc::new(element_plugin("@t/live", json!([decl("@t/live/chart", json!({"opens": ["@t/mermaid/diagram@1"]}))]))),
    ], &["@nuah/editor", "@t/mermaid", "@t/live"]);
    let out = core.call_as(&who(&["member"]), "editor.elements", json!({}), None).unwrap().output;
    let kinds = out["kinds"].as_array().unwrap();
    let d = kinds.iter().find(|k| k["kind"] == "@t/mermaid/diagram").unwrap();
    assert_eq!(d["plugin"], "@t/mermaid");
    assert!(d["module"].as_str().unwrap().starts_with("/plugins/t/mermaid/index.js?v="));
    assert_eq!(d["openers"], json!(["@t/mermaid", "@t/live"]));
    assert_eq!(d["default"], Value::Null);
    assert_eq!(d["accepts"], json!([".mmd"]));
    assert_eq!(out["runners"], json!([]));
}

#[test]
fn opener_default_set_by_owner_only() {
    let core = start(vec![
        Arc::new(Editor),
        Arc::new(element_plugin("@t/mermaid", json!([decl("@t/mermaid/diagram", json!({}))]))),
        Arc::new(element_plugin("@t/live", json!([decl("@t/live/chart", json!({"opens": ["@t/mermaid/diagram@1"]}))]))),
    ], &["@nuah/editor", "@t/mermaid", "@t/live"]);
    let set = |roles: &[&str], plugin: Value| core.call_as(&who(roles), "editor.opener.set", json!({"kind": "@t/mermaid/diagram", "plugin": plugin}), None);
    assert!(set(&["member"], json!("@t/live")).is_err());
    set(&["owner"], json!("@t/live")).unwrap();
    let out = core.call_as(&who(&["member"]), "editor.elements", json!({}), None).unwrap().output;
    let d = out["kinds"].as_array().unwrap().iter().find(|k| k["kind"] == "@t/mermaid/diagram").unwrap().clone();
    assert_eq!(d["default"], "@t/live");
    // a plugin that cannot open the kind is refused
    assert!(set(&["owner"], json!("@t/nobody")).is_err());
    set(&["admin"], Value::Null).unwrap();
    let out = core.call_as(&who(&["member"]), "editor.elements", json!({}), None).unwrap().output;
    assert_eq!(out["kinds"].as_array().unwrap().iter().find(|k| k["kind"] == "@t/mermaid/diagram").unwrap()["default"], Value::Null);
}

fn kinds() -> BTreeMap<String, Value> {
    BTreeMap::from([("@t/mermaid/diagram".to_string(), decl("@t/mermaid/diagram", json!({"schema": {"type": "object", "properties": {"theme": {"enum": ["default", "dark"]}}, "additionalProperties": false}})))])
}
fn body(attrs: Value) -> Value {
    json!({"type": "doc", "content": [{"type": "paragraph"}, {"type": "element", "attrs": attrs}]})
}

#[test]
fn check_elements_accepts_unknown_kind() {
    check_elements(&body(json!({"kind": "@x/y/z", "plugin": "@x/y", "data": {"anything": [1, 2]}})), &kinds()).unwrap();
}

#[test]
fn check_elements_refuses_bad_data() {
    check_elements(&body(json!({"kind": "@t/mermaid/diagram", "plugin": "@t/mermaid", "data": {"theme": "dark", "x:@other/p": {"kept": true}}})), &kinds()).unwrap();
    let e = check_elements(&body(json!({"kind": "@t/mermaid/diagram", "plugin": "@t/mermaid", "data": {"theme": "neon"}})), &kinds()).unwrap_err();
    assert_eq!(e.category, Category::Invalid);
}

#[test]
fn an_unchanged_element_does_not_block_the_rest_of_the_page() {
    // stored before its schema got stricter; the person only typed in a paragraph
    let stale = json!({"blockId": "e1", "kind": "@t/mermaid/diagram", "plugin": "@t/mermaid", "v": 1, "data": {"theme": "neon"}});
    let before = body(stale.clone());
    let mut after = body(stale);
    after["content"][0] = json!({"type": "paragraph", "content": [{"type": "text", "text": "typed"}]});
    check_elements_since(&after, Some(&before), &kinds()).unwrap();
    // its settings changed in this push: checked
    let mut changed = after.clone();
    changed["content"][1]["attrs"]["data"]["theme"] = json!("neon2");
    assert!(check_elements_since(&changed, Some(&before), &kinds()).is_err());
    // a new element is always checked
    assert!(check_elements_since(&after, None, &kinds()).is_err());
}

#[test]
fn an_element_of_another_version_is_not_held_to_this_versions_schema() {
    let mut k = kinds();
    k.get_mut("@t/mermaid/diagram").unwrap()["version"] = json!(2);
    let old = body(json!({"blockId": "e1", "kind": "@t/mermaid/diagram", "plugin": "@t/mermaid", "v": 1, "data": {"color": "red"}}));
    check_elements_since(&old, None, &k).unwrap();
    let current = body(json!({"blockId": "e1", "kind": "@t/mermaid/diagram", "plugin": "@t/mermaid", "v": 2, "data": {"color": "red"}}));
    assert!(check_elements_since(&current, None, &k).is_err());
}

#[test]
fn check_elements_refuses_kind_plugin_mismatch() {
    assert!(check_elements(&body(json!({"kind": "@t/mermaid/diagram", "plugin": "@evil/p", "data": {}})), &kinds()).is_err());
    assert!(check_elements(&body(json!({"kind": "not a kind", "plugin": "", "data": {}})), &kinds()).is_err());
}

#[test]
fn reimplementation_satisfies_element_plugins() {
    // another editor that defines the same point at a version the element plugins accept
    struct Other;
    impl Plugin for Other {
        fn manifest(&self) -> Manifest {
            serde_json::from_value(json!({"id": "@t/editor", "version": "1.0.0", "namespaces": ["editor"],
                "defines": {"extension_points": {"editor.element": {"policy": "many", "browser": true, "version": "1.2.0", "input": {}}}}})).unwrap()
        }
    }
    let el = || Arc::new(element_plugin("@t/mermaid", json!([decl("@t/mermaid/diagram", json!({}))])));
    start(vec![Arc::new(Other), el()], &["@t/editor", "@t/mermaid"]);
    start(vec![Arc::new(Editor), el()], &["@nuah/editor", "@t/mermaid"]);
}

#[test]
fn plugins_with_a_module_and_no_kinds_are_listed_too() {
    let core = start(vec![Arc::new(Editor), Arc::new(element_plugin("@t/talk", json!([])))], &["@nuah/editor", "@t/talk"]);
    let out = core.call_as(&who(&["member"]), "editor.elements", json!({}), None).unwrap().output;
    assert_eq!(out["kinds"], json!([]));
    assert_eq!(out["modules"][0]["plugin"], "@t/talk");
    assert!(out["modules"][0]["module"].as_str().unwrap().starts_with("/plugins/t/talk/index.js?v="));
}

#[test]
fn inputs_lists_the_kinds_that_declare_an_input_with_its_schema() {
    let input = json!({"schema": {"type": "object", "properties": {"source": {"type": "string"}}}, "content": "source"});
    let core = start(vec![
        Arc::new(Editor),
        Arc::new(element_plugin("@t/mermaid", json!([decl("@t/mermaid/diagram", json!({"state": "text", "input": input})), decl("@t/mermaid/other", json!({}))]))),
    ], &["@nuah/editor", "@t/mermaid"]);
    let out = core.call_as(&who(&["member"]), "editor.inputs", json!({}), None).unwrap().output;
    assert_eq!(out["kinds"], json!([{"kind": "@t/mermaid/diagram", "label": "@t/mermaid/diagram", "shape": "card", "input": input["schema"]}]));
}

/// A plugin that is only its Manifest; `items` is what it answers to `prefs.item`, and `asker.ask` gives back what every
/// other provider answers.
struct Code {
    manifest: Value,
    items: Vec<Value>,
}
impl Plugin for Code {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(self.manifest.clone()).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        if self.manifest["operations"].is_object() {
            b.op("asker.ask", |tx, _| tx.extension_call("prefs.item", json!({})));
        } else {
            let items = self.items.clone();
            b.provide("prefs.item", move |_tx, _| Ok(pref_answer(items.clone())));
        }
    }
}

/// A Core with a data file, so that what one start saved the next one reads.
fn start_saved(db: &std::path::Path, plugins: Vec<Arc<dyn Plugin>>) -> Core {
    let mut list: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterSqlite), Arc::new(AuthLocal), Arc::new(PolicyAllowAll), Arc::new(StdClock), Arc::new(StdIds), Arc::new(Prefs)];
    let mut enabled: Vec<String> = ["@nuah/db-sqlite", "@nuah/auth-local", "@nuah/policy-allow-all", "@nuah/clock-system", "@nuah/ids-random", "@nuah/prefs"].map(String::from).to_vec();
    for p in plugins {
        enabled.push(p.manifest().id);
        list.push(p);
    }
    let mut profile = Profile { name: "t".into(), enabled, ..Default::default() };
    profile.settings.insert("@nuah/db-sqlite".into(), json!({"path": db}));
    profile.grants.insert("@nuah/prefs".into(), vec!["emit".into()]);
    Core::start(&Distribution { name: "t".into(), catalog: Catalog(list), profile }).unwrap_or_else(|p| panic!("{p:#?}"))
}

const SWITCHES: [&str; 2] = ["editor.selection_bar", "editor.element_type_in_tab"];

#[test]
fn the_two_switches_are_declared_with_their_old_keys() {
    let declared = Editor.manifest().person_settings;
    let switch = |en: &str, ar: &str| json!({"type": "boolean", "default": false, "x-label": {"en": en, "ar": ar},
        "x-about": "looks", "x-group": "appearance", "x-drawn-by": "face.editor"});
    assert_eq!(declared["properties"], json!({
        "editor.selection_bar": switch("Show a formatting bar over selected text", "إظهار شريط تنسيق فوق النص المحدد"),
        "editor.element_type_in_tab": switch("Show the element's type under the Element tab's name", "إظهار نوع العنصر تحت اسم تبويب العنصر"),
    }));

    // code answers the openers only
    let asker = Code { manifest: json!({"id": "@t/asker", "version": "1.0.0", "namespaces": ["asker", "prefs"], "requires": {"extension_points": ["prefs.item"]},
        "defines": {"extension_points": {"prefs.item": {"policy": "many", "input": {"type": "object"}}}},
        "operations": {"asker.ask": {"kind": "query", "output": {"type": "array"}}}}), items: vec![] };
    let core = start(vec![
        Arc::new(asker),
        Arc::new(Editor),
        Arc::new(element_plugin("@t/mermaid", json!([decl("@t/mermaid/diagram", json!({}))]))),
        Arc::new(element_plugin("@t/live", json!([decl("@t/live/chart", json!({"opens": ["@t/mermaid/diagram@1"]}))]))),
    ], &["@t/asker", "@nuah/editor", "@t/mermaid", "@t/live"]);
    let answers = core.call_as(&who(&["member"]), "asker.ask", json!({}), None).unwrap().output;
    let answer = answers.as_array().unwrap().iter().find(|a| a["provider"] == "@nuah/editor").expect("the editor answers");
    let keys: Vec<&str> = answer["output"]["items"].as_array().unwrap().iter().map(|i| i["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["editor.opener.@t/mermaid/diagram"]);
}

#[test]
fn a_switch_saved_while_it_came_from_code_is_still_read() {
    let dir = std::env::temp_dir().join(format!("nuah-editor-switches-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("t.db");
    let call = |core: &Core, op: &str, input: Value| core.call_as(&who(&["member"]), op, input, None).unwrap().output;
    let old = Code {
        manifest: json!({"id": "@t/old-editor", "version": "1.0.0", "provides": [{"extension_point": "prefs.item", "optional": true}]}),
        items: SWITCHES.map(|key| json!({"key": key, "group": "appearance", "type": "boolean", "default": false, "label": {"en": key}})).to_vec(),
    };
    call(&start_saved(&db, vec![Arc::new(old)]), "prefs.set", json!({SWITCHES[0]: true, SWITCHES[1]: true}));
    let got = call(&start_saved(&db, vec![Arc::new(Editor)]), "prefs.get", json!({}));
    assert_eq!(SWITCHES.map(|key| got[key].clone()), [json!(true), json!(true)]);
    std::fs::remove_dir_all(&dir).unwrap();
}
