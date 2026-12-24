// SPDX-License-Identifier: Apache-2.0
//! A tiny product: a Face that says what it draws, and a page (`tiny/page.js`) that draws settings by their type.
//! `tiny/items.json` is the answer the page is tested with (packages/theme-engine/test/tiny.test.ts); it is compared
//! with the real one here, so the two cannot drift apart.

use nuah_adapters::*;
use nuah_kernel::*;
use nuah_prefs::Prefs;
use serde_json::{json, Value};
use std::sync::Arc;

/// A plugin that is only its Manifest.
struct Only(Value);
impl Plugin for Only {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(self.0.clone()).unwrap()
    }
    fn bind(&self, _: &mut Bindings) {}
}

fn face() -> Only {
    Only(json!({"id": "@test/tiny", "version": "1.0.0", "face": "tiny", "offers": {"settings": {"reading.width": true}}}))
}

fn reading() -> Only {
    Only(json!({"id": "@test/reading", "version": "1.0.0", "namespaces": ["reading"], "person_settings": {"type": "object", "properties": {
        "reading.time": {"type": "boolean", "default": true, "x-label": {"en": "Show reading time", "ar": "إظهار وقت القراءة"}},
        "reading.width": {"type": "integer", "minimum": 40, "maximum": 100, "default": 70, "x-label": {"en": "Line width", "ar": "عرض السطر"}, "x-drawn-by": "product"},
        "reading.cover": {"type": "string", "x-kind": "color", "default": "", "x-label": {"en": "Cover colour", "ar": "لون الغلاف"}, "x-drawn-by": "product"},
    }}}))
}

fn second() -> Only {
    Only(json!({"id": "@test/second", "version": "1.0.0", "namespaces": ["second"], "person_settings": {"type": "object", "properties": {
        "second.greeting": {"type": "string", "maxLength": 20, "default": "hello", "x-label": {"en": "Greeting"}},
    }}}))
}

/// What the tiny product is told when `plugins` run beside it.
fn shown(plugins: Vec<Only>) -> Vec<Value> {
    let mut enabled: Vec<String> = ["@nuah/auth-local", "@nuah/policy-allow-all", "@nuah/clock-system", "@nuah/ids-random", "@nuah/db-memory", "@nuah/prefs"].iter().map(|s| s.to_string()).collect();
    let mut list: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyAllowAll), Arc::new(StdClock), Arc::new(StdIds), Arc::new(Prefs)];
    for p in plugins {
        enabled.push(p.manifest().id);
        list.push(Arc::new(p));
    }
    let mut profile = Profile { name: "t".into(), enabled, ..Default::default() };
    profile.grants.insert("@nuah/prefs".into(), vec!["emit".into()]);
    let core = Core::start(&Distribution { name: "t".into(), catalog: Catalog(list), profile }).unwrap_or_else(|p| panic!("{p:#?}"));
    let out = core.call_as(&Identity::new("ann", "ann", &[]), "prefs.schema", json!({"face": "tiny"}), None).unwrap().output;
    out["items"].as_array().unwrap().clone()
}

#[test]
fn a_product_shows_a_plugin_it_never_heard_of() {
    let fixture: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/tiny/items.json")).expect("tiny/items.json exists")).expect("it is JSON");

    let first = shown(vec![face(), reading()]);
    let used = |key: &str| first.iter().find(|i| i["key"] == key).unwrap_or_else(|| panic!("{key} is not listed"))["used"].clone();
    assert_eq!([used("reading.time"), used("reading.width"), used("reading.cover")], [json!(true), json!(true), json!(false)]);
    let without_second: Vec<Value> = fixture.iter().filter(|i| i["plugin"] != "@test/second").cloned().collect();
    assert_eq!(first, without_second);

    // another plugin is added, and the Face stays as it was
    assert_eq!(shown(vec![face(), reading(), second()]), fixture);
}
