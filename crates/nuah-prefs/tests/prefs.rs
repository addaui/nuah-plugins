// SPDX-License-Identifier: Apache-2.0
//! The list of preferences from both sources: declarations in Manifests and answers of `prefs.item`.

use nuah_adapters::*;
use nuah_kernel::*;
use nuah_prefs::{lbl, pref_answer, Prefs};
use serde_json::{json, Value};
use std::sync::Arc;

/// A plugin that is only its Manifest; `items` is what it answers to `prefs.item`, when it provides it.
struct Test {
    manifest: Value,
    items: Vec<Value>,
}
impl Plugin for Test {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(self.manifest.clone()).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        if !self.items.is_empty() {
            let items = self.items.clone();
            b.provide("prefs.item", move |_tx, _| Ok(pref_answer(items.clone())));
        }
    }
}

const SHOW: &str = "reading.show_time";
const SIZE: &str = "reading.columns";
const ORDER: &str = "reading.order";
const NOTE: &str = "reading.note";
const SIGNED: &str = "reading.signature";
const MARK: &str = "reading.mark";

fn reading() -> Test {
    let label = |en: &str| json!({"en": en});
    Test {
        manifest: json!({"id": "@test/reading", "version": "1.0.0", "namespaces": ["reading"], "person_settings": {"type": "object", "properties": {
            SHOW: {"type": "boolean", "default": true, "x-label": {"en": "Show reading time", "ar": "إظهار وقت القراءة"}},
            SIZE: {"type": "integer", "minimum": 1, "maximum": 4, "default": 2, "x-label": label("Columns"), "x-group": "text", "x-about": "looks", "x-drawn-by": "product"},
            ORDER: {"type": "string", "enum": ["new", "old"], "default": "new", "x-label": label("Order"), "x-choices": {"new": {"en": "Newest"}, "old": {"en": "Oldest"}}, "x-drawn-by": "product"},
            NOTE: {"type": "string", "maxLength": 3, "default": "", "x-label": label("Note")},
            SIGNED: {"type": "string", "maxLength": 80, "default": "me", "x-label": label("Signature")},
            MARK: {"type": "string", "x-kind": "color", "default": "", "x-label": label("Mark"), "x-drawn-by": "reading.panel"},
        }}}),
        items: vec![],
    }
}

/// A plugin that answers `prefs.item`.
fn code(items: Vec<Value>) -> Test {
    Test {
        manifest: json!({"id": "@test/code", "version": "1.0.0", "provides": [{"extension_point": "prefs.item", "optional": true}]}),
        items,
    }
}

fn switch(key: &str, locked: bool) -> Value {
    json!({"key": key, "group": "behaviour", "type": "boolean", "default": false, "label": lbl("Switch", "مفتاح"), "locked": locked})
}

fn face(name: &str, offers: Option<Value>) -> Test {
    let mut manifest = json!({"id": format!("@test/{name}"), "version": "1.0.0", "face": name});
    if let Some(offers) = offers {
        manifest["offers"] = offers;
    }
    Test { manifest, items: vec![] }
}

/// A Core with prefs and `plugins`; `db` keeps the data in a file.
fn start(plugins: Vec<Test>, db: Option<&std::path::Path>) -> Core {
    let mut enabled: Vec<String> = ["@nuah/auth-local", "@nuah/policy-allow-all", "@nuah/clock-system", "@nuah/ids-random", "@nuah/prefs"].iter().map(|s| s.to_string()).collect();
    let mut list: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(AdapterSqlite), Arc::new(AuthLocal), Arc::new(PolicyAllowAll), Arc::new(StdClock), Arc::new(StdIds), Arc::new(Prefs)];
    for p in plugins {
        enabled.push(p.manifest().id);
        list.push(Arc::new(p));
    }
    let mut profile = Profile { name: "t".into(), enabled, ..Default::default() };
    match db {
        Some(path) => {
            profile.enabled.push("@nuah/db-sqlite".into());
            profile.settings.insert("@nuah/db-sqlite".into(), json!({"path": path}));
        }
        None => profile.enabled.push("@nuah/db-memory".into()),
    }
    profile.grants.insert("@nuah/prefs".into(), vec!["emit".into()]);
    let d = Distribution { name: "t".into(), catalog: Catalog(list), profile };
    Core::start(&d).unwrap_or_else(|p| panic!("{p:#?}"))
}

fn call(core: &Core, who: &str, op: &str, input: Value) -> Result<Value> {
    core.call_as(&Identity::new(who, who, &[]), op, input, None).map(|o| o.output)
}

fn items(core: &Core, input: Value) -> Vec<Value> {
    call(core, "ann", "prefs.schema", input).unwrap()["items"].as_array().unwrap().clone()
}

fn item(list: &[Value], key: &str) -> Value {
    list.iter().find(|i| i["key"] == key).unwrap_or_else(|| panic!("{key} is not listed")).clone()
}

#[test]
fn a_declared_setting_is_listed_read_and_saved() {
    let core = start(vec![reading()], None);
    let list = items(&core, json!({}));
    assert_eq!(item(&list, SHOW), json!({"key": SHOW, "plugin": "@test/reading", "group": "other", "about": "behaviour", "type": "boolean", "default": true,
        "label": {"en": "Show reading time", "ar": "إظهار وقت القراءة"}}));
    assert_eq!(item(&list, SIZE), json!({"key": SIZE, "plugin": "@test/reading", "group": "text", "about": "looks", "type": "integer", "default": 2, "min": 1, "max": 4,
        "label": {"en": "Columns"}}));
    let order = item(&list, ORDER);
    assert_eq!(order["type"], "choice");
    assert_eq!(order["choices"], json!([{"value": "new", "label": {"en": "Newest"}}, {"value": "old", "label": {"en": "Oldest"}}]));
    let note = item(&list, NOTE);
    assert_eq!((&note["type"], &note["max_length"]), (&json!("string"), &json!(3)));
    assert_eq!(item(&list, MARK)["type"], "color");

    let before = call(&core, "ann", "prefs.get", json!({})).unwrap();
    assert_eq!((&before[SHOW], &before[SIZE], &before[ORDER], &before[NOTE]), (&json!(true), &json!(2), &json!("new"), &json!("")));

    let new = json!({SHOW: false, SIZE: 4, ORDER: "old", NOTE: "ééé", SIGNED: "a".repeat(80), MARK: "#1a2b3c"});
    let set = call(&core, "ann", "prefs.set", new.clone()).unwrap();
    let got = call(&core, "ann", "prefs.get", json!({})).unwrap();
    for (key, value) in new.as_object().unwrap() {
        assert_eq!((&set[key], &got[key]), (value, value), "{key}");
    }
    call(&core, "ann", "prefs.set", json!({NOTE: "", MARK: ""})).expect("empty is allowed where the default is empty");

    for bad in [json!({SHOW: "no"}), json!({SIZE: 5}), json!({SIZE: 0}), json!({ORDER: "best"}), json!({NOTE: "four"}), json!({SIGNED: ""}), json!({MARK: "red"}), json!({MARK: 1})] {
        let e = call(&core, "ann", "prefs.set", bad.clone()).expect_err(&bad.to_string());
        assert_eq!(e.category, Category::Invalid, "{bad}");
    }
    // one refused key refuses the whole change
    call(&core, "ann", "prefs.set", json!({SHOW: true, SIZE: 9})).unwrap_err();
    assert_eq!(call(&core, "ann", "prefs.get", json!({})).unwrap()[SHOW], false);
}

#[test]
fn the_declaration_wins_over_code_for_the_same_key() {
    let core = start(vec![reading(), code(vec![switch(SIZE, false)])], None);
    let list = items(&core, json!({}));
    assert_eq!(list.iter().filter(|i| i["key"] == SIZE).count(), 1);
    assert_eq!(item(&list, SIZE)["type"], "integer");
    assert_eq!(call(&core, "ann", "prefs.get", json!({})).unwrap()[SIZE], 2);
    call(&core, "ann", "prefs.set", json!({SIZE: 3})).unwrap();
}

#[test]
fn used_is_said_only_when_a_face_is_named() {
    let web = face("web", Some(json!({"settings": {SIZE: true}, "points": ["reading.panel"]})));
    let bare = face("bare", Some(json!({"settings": {}})));
    let quiet = face("quiet", None);
    let silent = face("silent", Some(json!({"points": ["reading.panel"]})));
    let core = start(vec![reading(), web, bare, quiet, silent], None);
    for input in [json!({}), json!({"face": "gone"}), json!({"face": "quiet"}), json!({"face": "silent"})] {
        let list = items(&core, input.clone());
        assert!(list.iter().all(|i| i.get("used").is_none()), "{input}: {list:?}");
    }
    let used = |name: &str| {
        let list = items(&core, json!({"face": name}));
        [SHOW, SIZE, ORDER, MARK].map(|k| item(&list, k)["used"].clone())
    };
    assert_eq!(used("web"), [json!(true), json!(true), json!(false), json!(true)]);
    assert_eq!(used("bare"), [json!(true), json!(false), json!(false), json!(false)]);
}

#[test]
fn code_items_count_as_used() {
    let core = start(vec![code(vec![switch("own.switch", false)]), face("bare", Some(json!({"settings": {}})))], None);
    let list = items(&core, json!({"face": "bare"}));
    for key in ["own.switch", "language"] {
        let it = item(&list, key);
        assert_eq!(it["used"], true, "{key}");
        assert!(it.get("about").is_none() && it.get("plugin").is_none(), "{it}");
    }
    assert!(item(&items(&core, json!({})), "language").get("used").is_none());
}

#[test]
fn another_person_keeps_their_own() {
    let core = start(vec![reading()], None);
    call(&core, "ann", "prefs.set", json!({SIZE: 4})).unwrap();
    assert_eq!(call(&core, "bo", "prefs.get", json!({})).unwrap()[SIZE], 2);
    call(&core, "bo", "prefs.set", json!({SIZE: 1})).unwrap();
    assert_eq!(call(&core, "ann", "prefs.get", json!({})).unwrap()[SIZE], 4);
}

#[test]
fn a_value_survives_its_plugin_being_off() {
    let dir = std::env::temp_dir().join(format!("nuah-prefs-off-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("t.db");
    call(&start(vec![reading()], Some(&db)), "ann", "prefs.set", json!({SIZE: 4})).unwrap();
    {
        let core = start(vec![], Some(&db));
        assert!(call(&core, "ann", "prefs.get", json!({})).unwrap().get(SIZE).is_none());
        let set = call(&core, "ann", "prefs.set", json!({"language": "ar"})).unwrap();
        assert!(set.get(SIZE).is_none());
    }
    let got = call(&start(vec![reading()], Some(&db)), "ann", "prefs.get", json!({})).unwrap();
    assert_eq!((&got[SIZE], &got["language"]), (&json!(4), &json!("ar")));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_locked_item_answers_its_default_and_refuses_a_change() {
    let dir = std::env::temp_dir().join(format!("nuah-prefs-lock-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("t.db");
    let with = |locked| start(vec![code(vec![switch("own.switch", locked)])], Some(&db));
    call(&with(false), "ann", "prefs.set", json!({"own.switch": true})).unwrap();
    {
        let core = with(true);
        assert_eq!(item(&items(&core, json!({})), "own.switch")["locked"], true);
        assert_eq!(call(&core, "ann", "prefs.get", json!({})).unwrap()["own.switch"], false);
        for value in [true, false] {
            let e = call(&core, "ann", "prefs.set", json!({"own.switch": value, "language": "ar"})).unwrap_err();
            assert_eq!(e.reason.as_deref(), Some("prefs.locked"));
        }
        let set = call(&core, "ann", "prefs.set", json!({"calendar": "both"})).unwrap();
        assert_eq!((&set["own.switch"], &set["language"]), (&json!(false), &json!("en")));
    }
    assert_eq!(call(&with(false), "ann", "prefs.get", json!({})).unwrap()["own.switch"], true);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_value_that_no_longer_fits_gives_the_default() {
    let dir = std::env::temp_dir().join(format!("nuah-prefs-fit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("t.db");
    call(&start(vec![reading()], Some(&db)), "ann", "prefs.set", json!({SIZE: 4})).unwrap();
    {
        let mut narrower = reading();
        narrower.manifest["person_settings"]["properties"][SIZE]["maximum"] = json!(3);
        let core = start(vec![narrower], Some(&db));
        assert_eq!(call(&core, "ann", "prefs.get", json!({})).unwrap()[SIZE], 2);
        assert_eq!(call(&core, "ann", "prefs.set", json!({"language": "ar"})).unwrap()[SIZE], 2);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
