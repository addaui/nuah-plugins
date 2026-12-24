// SPDX-License-Identifier: Apache-2.0
//! `@nuah/features` (ADR 0080, 0099): the Owner changes feature plugins, never a platform plugin, and the class is the Core's,
//! not the caller's. The catalog here is nuah-plugins' own: a few features and the platform plugins an instance needs.

use nuah_adapters::*;
use nuah_kernel::*;
use nuah_shell::edit::{write_profile, ProfileStore};
use serde_json::{json, Value};
use std::sync::Arc;

struct Rig {
    core: Core,
    path: std::path::PathBuf,
}

fn admin() -> Identity {
    Identity::new("root", "root", &["admin"])
}

fn catalog() -> Catalog {
    Catalog(vec![
        Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyRoles), Arc::new(TestClock(FixedClock::at(1_700_000_000_000))), Arc::new(TestIds),
        Arc::new(NetPublic::default()), Arc::new(nuah_prefs::Prefs), Arc::new(nuah_emoji::Emoji), Arc::new(nuah_gifs::Gifs), Arc::new(nuah_gifs_giphy::GifsGiphy),
        Arc::new(nuah_link_analyzer::LinkAnalyzer::default()), Arc::new(nuah_features::Features), Arc::new(Notes),
        Arc::new(Board("@test/board")), Arc::new(Cards),
    ])
}

fn rig(name: &str) -> Rig {
    rig_with(name, |_| {})
}
fn rig_with(name: &str, change: impl Fn(&mut Profile)) -> Rig {
    rig_of(name, catalog(), change)
}
fn rig_of(name: &str, catalog: Catalog, change: impl Fn(&mut Profile)) -> Rig {
    let enabled = ["@nuah/db-memory", "@nuah/auth-local", "@nuah/policy-roles", "@nuah/clock-fixed", "@nuah/ids-sequential", "@nuah/prefs", "@nuah/emoji", "@nuah/features"];
    let mut p = Profile { name: "test".into(), enabled: enabled.iter().map(|s| s.to_string()).collect(), ..Default::default() };
    p.grants.insert("@nuah/features".into(), vec!["shell".into()]);
    p.grants.insert("@nuah/prefs".into(), vec!["emit".into()]);
    change(&mut p);
    let dir = std::env::temp_dir().join(format!("nuah-features-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("nuah.json");
    write_profile(&path, &p).unwrap();
    let dist = Distribution { name: "test".into(), catalog, profile: p.clone() };
    let store = Arc::new(ProfileStore::new("test", dist.catalog.clone(), p, path.clone()));
    let core = Core::start(&dist).unwrap_or_else(|e| panic!("{e:#?}"));
    core.attach_shell(store);
    Rig { core, path }
}

impl Rig {
    fn call(&self, who: &Identity, op: &str, input: Value) -> Result<Value> {
        self.core.call_as(who, op, input, None).map(|r| r.output)
    }
    fn ok(&self, op: &str, input: Value) -> Value {
        self.call(&admin(), op, input.clone()).unwrap_or_else(|e| panic!("{op} {input} failed: {e}"))
    }
    fn err(&self, op: &str, input: Value) -> Error {
        self.call(&admin(), op, input).expect_err("expected a failure")
    }
    fn file(&self) -> Value {
        serde_json::from_str(&std::fs::read_to_string(&self.path).unwrap()).unwrap()
    }
    fn on(&self, id: &str) -> bool {
        self.file()["plugins"][id]["enabled"] == true
    }
}

fn ids(list: &Value) -> Vec<String> {
    list.as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap().to_string()).collect()
}

#[test]
fn the_list_splits_the_catalog_by_the_class_the_core_worked_out() {
    let r = rig("list");
    let l = r.ok("features.list", json!({}));
    let (features, platform) = (ids(&l["features"]), ids(&l["platform"]));
    for f in ["@nuah/prefs", "@nuah/emoji", "@nuah/gifs", "@nuah/gifs-giphy"] {
        assert!(features.contains(&f.to_string()), "{f} should be a feature");
    }
    for p in ["@nuah/db-memory", "@nuah/link-analyzer", "@nuah/features", "@nuah/auth-local"] {
        assert!(platform.contains(&p.to_string()), "{p} should be platform");
    }
    let reasons = l["platform"].as_array().unwrap().iter().find(|p| p["id"] == "@nuah/link-analyzer").unwrap()["reasons"].clone();
    assert_eq!(reasons, json!(["needs the capability net"]));
    let on = l["features"].as_array().unwrap().iter().find(|p| p["id"] == "@nuah/prefs").unwrap();
    assert_eq!(on["enabled"], true);
    let off = l["features"].as_array().unwrap().iter().find(|p| p["id"] == "@nuah/gifs").unwrap();
    assert_eq!(off["enabled"], false);
    // a plugin the saved file never named came with a newer version: it is marked new, in both lists; one the file names (even switched off) is not
    assert_eq!(on["new"], false);
    let fresh = |l: &Value, group: &str, id: &str| l[group].as_array().unwrap().iter().find(|p| p["id"] == id).map(|p| p["new"].clone());
    assert!(fresh(&l, "features", "@nuah/gifs").is_some());
}

#[test]
fn switching_a_feature_on_and_off_changes_only_its_entry_and_keeps_the_old_file() {
    let r = rig("switch");
    let before = r.file();
    assert!(!r.on("@nuah/gifs-giphy"));
    // a provider brings the feature it plugs into, and a feature that needs a provider alone is refused
    let e = r.err("features.enable", json!({"id": "@nuah/gifs"}));
    assert_eq!(e.reason.as_deref(), Some("features.problems"), "{e}");
    let out = r.ok("features.enable", json!({"id": "@nuah/gifs-giphy"}));
    assert_eq!(out["changed"], json!(["@nuah/gifs-giphy", "@nuah/gifs"]));
    assert!(r.on("@nuah/gifs-giphy") && r.on("@nuah/gifs"));
    // nothing else moved
    let mut after = r.file();
    after["plugins"].as_object_mut().unwrap().remove("@nuah/gifs");
    after["plugins"].as_object_mut().unwrap().remove("@nuah/gifs-giphy");
    let mut was = before.clone();
    was["contract"] = after["contract"].clone();
    assert_eq!(after, was);
    // the provider is the last one, so the feature falls with it, and the call must say it knows
    let e = r.err("features.disable", json!({"id": "@nuah/gifs-giphy"}));
    assert_eq!(e.reason.as_deref(), Some("features.needed_by"), "{e}");
    assert!(e.message.contains("@nuah/gifs"), "{}", e.message);
    assert!(r.on("@nuah/gifs-giphy"), "nothing was saved");
    let out = r.ok("features.disable", json!({"id": "@nuah/gifs-giphy", "cascade": true}));
    assert_eq!(out["changed"].as_array().unwrap().len(), 2);
    assert!(!r.on("@nuah/gifs-giphy") && !r.on("@nuah/gifs"));
}

/// A feature that reads preferences and hears when one changes, and can do without hearing it.
struct Notes;
impl Plugin for Notes {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/notes", "version": "1", "namespaces": ["notes"], "events": {"notes.made": {}},
            "requires": {"plugins": ["@nuah/prefs"], "capabilities": ["emit", "call:@nuah/prefs:prefs.get"]},
            "listeners": [{"id": "notes.hear", "on": ["prefs.*"], "handler": "notes.hear"}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.listener("notes.hear", |_, _| Ok(()));
    }
}

#[test]
fn a_feature_gets_exactly_what_the_owner_agreed_to_and_nothing_unasked() {
    let r = rig("grants");
    let before = std::fs::read_to_string(&r.path).unwrap();
    let e = r.err("features.enable", json!({"id": "@test/notes"}));
    assert_eq!(e.reason.as_deref(), Some("features.asks"), "{e}");
    assert_eq!(e.params["plugins"], json!([{"id": "@test/notes", "needs": ["emit", "call:@nuah/prefs:prefs.get"], "may": ["event:@nuah/prefs:prefs.changed"]}]));
    // half of it is not enough, more than it asked for is refused, and so is a plugin nobody is switching on
    let e = r.err("features.enable", json!({"id": "@test/notes", "accept": {"@test/notes": ["emit"]}}));
    assert_eq!(e.params["plugins"][0]["needs"], json!(["call:@nuah/prefs:prefs.get"]));
    for accept in [json!({"@test/notes": ["emit", "call:@nuah/prefs:prefs.get", "call:@nuah/prefs:prefs.set"]}), json!({"@test/notes": ["emit", "call:@nuah/prefs:prefs.get"], "@nuah/features": ["net"]})] {
        assert_eq!(r.err("features.enable", json!({"id": "@test/notes", "accept": accept})).category, Category::Invalid);
    }
    assert_eq!(std::fs::read_to_string(&r.path).unwrap(), before, "a refusal saves nothing");
    let l = r.ok("features.list", json!({}));
    let shown = l["features"].as_array().unwrap().iter().find(|p| p["id"] == "@test/notes").unwrap()["asks"].clone();
    assert_eq!(shown[0], json!({"grant": "emit", "optional": false, "held": false}));
    r.ok("features.enable", json!({"id": "@test/notes", "accept": {"@test/notes": ["emit", "call:@nuah/prefs:prefs.get"]}}));
    assert!(r.on("@test/notes"));
    assert_eq!(r.file()["plugins"]["@test/notes"]["grants"], json!(["emit", "call:@nuah/prefs:prefs.get"]), "the optional one was not agreed to");
    // off and on again: what was agreed to still stands
    r.ok("features.disable", json!({"id": "@test/notes"}));
    r.ok("features.enable", json!({"id": "@test/notes"}));
    assert_eq!(r.file()["plugins"]["@test/notes"]["grants"], json!(["emit", "call:@nuah/prefs:prefs.get"]));
}

#[test]
fn a_key_cannot_change_features_and_another_person_approves_where_the_instance_asks_for_that() {
    let r = rig("person");
    let mut key = admin();
    key.via = Some("key-1".into());
    let e = r.call(&key, "features.enable", json!({"id": "@nuah/gifs-giphy"})).expect_err("a key");
    assert_eq!(e.reason.as_deref(), Some("features.not_a_person"), "{e}");
    assert!(!r.on("@nuah/gifs-giphy"));
    let r = rig_with("two", |p| p.changes.approval = nuah_kernel::change::Approval::AnotherPerson);
    // one change is behind us, so the rule holds
    let first = r.call(&admin(), "features.enable", json!({"id": "@nuah/gifs-giphy"}));
    let e = first.and_then(|_| r.call(&admin(), "features.disable", json!({"id": "@nuah/emoji"}))).expect_err("the same person");
    assert_eq!(e.reason.as_deref(), Some("features.same_person"), "{e}");
    assert!(e.params["plan"].as_str().is_some_and(|p| p.len() == 32), "the plan that waits is named: {}", e.params);
    assert!(r.on("@nuah/emoji"));
}

#[test]
fn a_platform_plugin_is_refused_by_every_operation_and_the_file_is_untouched() {
    let r = rig("platform");
    let before = std::fs::read_to_string(&r.path).unwrap();
    for id in ["@nuah/db-memory", "@nuah/link-analyzer", "@nuah/features", "@nuah/auth-local"] {
        for (op, input) in [("features.enable", json!({"id": id})), ("features.disable", json!({"id": id})), ("features.configure", json!({"id": id, "settings": {}}))] {
            let e = r.err(op, input);
            assert_eq!(e.reason.as_deref(), Some("features.platform_plugin"), "{op} {id}: {e}");
        }
    }
    assert_eq!(std::fs::read_to_string(&r.path).unwrap(), before);
}

#[test]
fn nothing_in_the_input_can_name_a_class() {
    let r = rig("class-in-input");
    let e = r.err("features.enable", json!({"id": "@nuah/link-analyzer", "class": "feature"}));
    assert_eq!(e.category, Category::Invalid, "an extra field is refused by the input schema: {e}");
}

#[test]
fn an_unknown_plugin_is_not_found() {
    let r = rig("unknown");
    assert_eq!(r.err("features.enable", json!({"id": "@nobody/nothing"})).category, Category::NotFound);
}

#[test]
fn switching_off_something_another_plugin_needs_is_refused_with_the_reason_and_saves_nothing() {
    let r = rig("needed");
    r.ok("features.enable", json!({"id": "@nuah/gifs-giphy"}));
    let before = std::fs::read_to_string(&r.path).unwrap();
    let e = r.err("features.disable", json!({"id": "@nuah/gifs"}));
    assert_eq!(e.reason.as_deref(), Some("features.needed_by"), "{e}");
    assert!(e.message.contains("@nuah/gifs-giphy"), "{}", e.message);
    assert_eq!(std::fs::read_to_string(&r.path).unwrap(), before);
}

#[test]
fn a_feature_is_configured_by_its_settings_and_a_bad_value_saves_nothing() {
    let r = rig("configure");
    r.ok("features.enable", json!({"id": "@nuah/gifs-giphy"}));
    r.ok("features.configure", json!({"id": "@nuah/gifs-giphy", "settings": {"api_key": "abcdefgh12345678", "rating": "g"}}));
    assert_eq!(r.file()["plugins"]["@nuah/gifs-giphy"]["settings"]["rating"], "g");
    let before = std::fs::read_to_string(&r.path).unwrap();
    let e = r.err("features.configure", json!({"id": "@nuah/gifs-giphy", "settings": {"rating": "x-rated"}}));
    assert_eq!(e.reason.as_deref(), Some("features.problems"), "{e}");
    assert_eq!(std::fs::read_to_string(&r.path).unwrap(), before);
    // the list never hands the secret back
    let l = r.ok("features.list", json!({}));
    let g = l["features"].as_array().unwrap().iter().find(|p| p["id"] == "@nuah/gifs-giphy").unwrap();
    assert!(!g.to_string().contains("abcdefgh12345678"), "{g}");
}

#[test]
fn replace_swaps_two_providers_of_one_point_and_refuses_a_pair_that_shares_none() {
    let r = rig("replace");
    let e = r.err("features.replace", json!({"from": "@nuah/prefs", "to": "@nuah/emoji"}));
    assert_eq!(e.category, Category::Invalid, "{e}");
    let e = r.err("features.replace", json!({"from": "@nuah/gifs-giphy", "to": "@nuah/db-memory"}));
    assert_eq!(e.reason.as_deref(), Some("features.platform_plugin"), "{e}");
}

#[test]
fn only_a_person_with_the_permission_may_change_features() {
    let r = rig("permission");
    let member = Identity::new("sam", "sam", &["member"]);
    let e = r.call(&member, "features.enable", json!({"id": "@nuah/gifs"})).expect_err("denied");
    assert_eq!(e.category, Category::Denied);
    assert!(r.call(&member, "features.list", json!({})).is_err());
    assert!(!r.on("@nuah/gifs"));
}


/// A feature others add cards to, at a point that takes several of them and works with none. Any plugin may offer the same point.
struct Board(&'static str);
impl Plugin for Board {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": self.0, "version": "1", "namespaces": ["board"], "requires": {"extension_points": ["board.card@^1"]},
            "defines": {"extension_points": {"board.card": {"policy": "many", "version": "1.2.0", "input": {"type": "object"}}}}})).unwrap()
    }
}
/// A card: it needs the point at a version, whoever defines it.
struct Cards;
impl Plugin for Cards {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/cards", "version": "1", "requires": {"extension_points": ["board.card@^1"]}, "provides": [{"extension_point": "board.card"}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("board.card", |_, _| Ok(json!({})));
    }
}

fn needs(r: &Rig, id: &str) -> Value {
    r.ok("features.list", json!({}))["features"].as_array().unwrap().iter().find(|p| p["id"] == id).unwrap()["needs"].clone()
}

#[test]
fn a_feature_that_needs_a_point_brings_the_plugin_that_defines_it_and_falls_with_it() {
    let r = rig("point");
    assert_eq!(needs(&r, "@test/cards"), json!(["@test/board"]));
    assert_eq!(needs(&r, "@test/board"), json!([]), "its own point is no need");
    let out = r.ok("features.enable", json!({"id": "@test/cards"}));
    assert_eq!(out["changed"], json!(["@test/cards", "@test/board"]));
    let e = r.err("features.disable", json!({"id": "@test/board"}));
    assert_eq!(e.reason.as_deref(), Some("features.needed_by"), "{e}");
    assert!(e.message.contains("@test/cards"), "{}", e.message);
    let out = r.ok("features.disable", json!({"id": "@test/board", "cascade": true}));
    assert_eq!(out["changed"], json!(["@test/board", "@test/cards"]));
    // a board without a card is still a board
    r.ok("features.enable", json!({"id": "@test/cards"}));
    assert_eq!(r.ok("features.disable", json!({"id": "@test/cards"}))["changed"], json!(["@test/cards"]));
    assert!(r.on("@test/board"));
}

#[test]
fn whichever_plugin_defines_the_point_will_do_and_between_two_that_are_off_the_person_chooses() {
    let both = || Catalog(catalog().0.into_iter().chain([Arc::new(Board("@test/other-board")) as Arc<dyn Plugin>]).collect());
    let r = rig_of("partner", both(), |p| p.enabled.push("@test/other-board".into()));
    assert_eq!(needs(&r, "@test/cards"), json!(["@test/other-board"]));
    assert_eq!(r.ok("features.enable", json!({"id": "@test/cards"}))["changed"], json!(["@test/cards"]));
    let r = rig_of("choose", both(), |_| {});
    let e = r.err("features.enable", json!({"id": "@test/cards"}));
    assert_eq!(e.reason.as_deref(), Some("features.problems"), "{e}");
    assert!(!r.on("@test/cards"));
}
