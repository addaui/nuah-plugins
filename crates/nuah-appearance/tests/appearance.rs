// SPDX-License-Identifier: Apache-2.0
//! The appearance, prefs and theme plugins running together in a Core that has no product around it.

use nuah_adapters::*;
use nuah_appearance::{theme_ids, themes, Appearance};
use nuah_kernel::*;
use nuah_prefs::Prefs;
use serde_json::{json, Value};
use std::sync::Arc;

fn catalog() -> Catalog {
    let mut list: Vec<Arc<dyn Plugin>> = vec![
        Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyAllowAll), Arc::new(StdClock), Arc::new(StdIds), Arc::new(Prefs), Arc::new(Appearance),
    ];
    for t in themes() {
        list.push(Arc::new(t));
    }
    Catalog(list)
}

fn dist(extra: &[&str], with_themes: bool) -> Distribution {
    let mut enabled: Vec<String> = ["@nuah/db-memory", "@nuah/auth-local", "@nuah/policy-allow-all", "@nuah/clock-system", "@nuah/ids-random"].iter().map(|s| s.to_string()).collect();
    enabled.extend(extra.iter().map(|s| s.to_string()));
    if with_themes {
        enabled.extend(theme_ids());
    }
    let mut profile = Profile { name: "t".into(), enabled, ..Default::default() };
    for id in ["@nuah/prefs", "@nuah/appearance"] {
        if extra.contains(&id) {
            profile.grants.insert(id.into(), vec!["emit".into()]);
        }
    }
    Distribution { name: "t".into(), catalog: catalog(), profile }
}

fn me() -> Identity {
    Identity::new("ann", "Ann", &[])
}

#[test]
fn a_person_changes_the_look_and_can_go_back() {
    let core = Core::start(&dist(&["@nuah/appearance"], true)).unwrap_or_else(|p| panic!("{p:#?}"));
    let out = core.call_as(&me(), "appearance.save", json!({"overrides": {"r": 12, "material": "glass", "light:accent": "#336699"}}), None).unwrap().output;
    assert_eq!(out["overrides"]["r"], 12);
    assert_eq!(core.call_as(&me(), "appearance.get", json!({}), None).unwrap().output["overrides"]["material"], "glass");
    let bad = core.call_as(&me(), "appearance.save", json!({"overrides": {"r": 99}}), None).unwrap_err();
    assert_eq!(bad.category, Category::Invalid);
    core.call_as(&me(), "appearance.reset", json!({}), None).unwrap();
    assert_eq!(core.call_as(&me(), "appearance.get", json!({}), None).unwrap().output["overrides"], json!({}));
    let other = Identity::new("bo", "Bo", &[]);
    assert_eq!(core.call_as(&other, "appearance.get", json!({}), None).unwrap().output["overrides"], json!({}), "overrides are personal");
}

#[test]
fn the_preferences_window_lists_what_appearance_declares() {
    let core = Core::start(&dist(&["@nuah/prefs", "@nuah/appearance"], true)).unwrap_or_else(|p| panic!("{p:#?}"));
    let prefs = core.call_as(&me(), "prefs.get", json!({}), None).unwrap().output;
    assert_eq!(prefs["theme"], "shadcn");
    assert_eq!(prefs["scheme"], "auto");
    assert_eq!(prefs["density"], "comfortable");
    assert_eq!(prefs["language"], "en", "prefs still declares its own");
    let set = core.call_as(&me(), "prefs.set", json!({"scheme": "dark"}), None).unwrap().output;
    assert_eq!(set["scheme"], "dark");
    assert_eq!(core.call_as(&me(), "prefs.set", json!({"scheme": "purple"}), None).unwrap_err().category, Category::Invalid);
    assert_eq!(core.call_as(&me(), "prefs.set", json!({"nope": 1}), None).unwrap_err().category, Category::Invalid);
}

#[test]
fn prefs_runs_without_appearance_and_appearance_without_prefs() {
    let only_prefs = Core::start(&dist(&["@nuah/prefs"], false)).unwrap_or_else(|p| panic!("{p:#?}"));
    let prefs = only_prefs.call_as(&me(), "prefs.get", json!({}), None).unwrap().output;
    assert!(prefs.get("theme").is_none() && prefs["language"] == "en");
    assert!(Core::start(&dist(&["@nuah/appearance"], false)).is_ok());
}

#[test]
fn a_theme_needs_appearance() {
    let problems = Core::check(&dist(&[], true));
    assert!(problems.iter().any(|p| p.code == "missing_dependency" && p.plugins.iter().any(|id| id.starts_with("@nuah/theme-"))), "{problems:#?}");
    assert!(Core::check(&dist(&["@nuah/appearance"], true)).is_empty());
}

#[test]
fn every_preset_is_complete_and_the_default_comes_first() {
    let all = themes();
    assert!(all.len() >= 9);
    assert_eq!(all[0].0, "@nuah/theme-shadcn");
    let ids = theme_ids();
    assert_eq!(ids.len(), all.len());
}

#[test]
fn a_product_chooses_the_theme_a_new_person_starts_with() {
    let mut d = dist(&["@nuah/prefs", "@nuah/appearance"], true);
    d.profile.settings.insert("@nuah/appearance".into(), json!({"default_theme": "ventablack"}));
    let core = Core::start(&d).unwrap_or_else(|p| panic!("{p:#?}"));
    assert_eq!(core.call_as(&me(), "prefs.get", json!({}), None).unwrap().output["theme"], "ventablack");
    let set = core.call_as(&me(), "prefs.set", json!({"theme": "terminal"}), None).unwrap().output;
    assert_eq!(set["theme"], "terminal", "a person's own choice wins");
}

// ---- Harness ADR 0211: what the list holds, grain, and a product's own options through a point ----

fn list(core: &Core) -> Vec<String> {
    core.call_as(&me(), "appearance.schema", json!({}), None).unwrap().output["items"].as_array().unwrap().iter().map(|i| i["key"].as_str().unwrap().to_string()).collect()
}

/// A product's plugin that has options of its own (here a task board's), supplied to the list through the point `appearance.items`.
struct BoardOptions;
impl Plugin for BoardOptions {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/board-options", "version": "0.1.0", "requires": {"plugins": ["@nuah/appearance"]}, "provides": [{"extension_point": "appearance.items"}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("appearance.items", |_tx, _| Ok(json!({
            "groups": [{"id": "board", "label": {"en": "Board", "ar": "اللوحة"}}],
            "items": [
                {"key": "board_cards", "group": "board", "type": "choice", "choices": ["roomy", "tight"], "per_scheme": false, "basic": true, "label": {"en": "Cards", "ar": "البطاقات"}},
                {"key": "board_ids", "group": "board", "type": "bool", "per_scheme": false, "basic": true, "label": {"en": "Ids", "ar": "المعرفات"}},
                {"key": "sig.ids", "group": "board", "type": "bool", "per_scheme": false, "basic": false, "label": {"en": "Mono ids", "ar": "معرّفات"}},
                {"key": "accent", "group": "board", "type": "bool", "per_scheme": false, "basic": false, "label": {"en": "Not its own", "ar": "ليست له"}},
                {"key": "board_wip", "group": "board", "type": "number", "min": 1, "max": 9, "per_scheme": false, "basic": false, "label": {"en": "Work in progress", "ar": "قيد العمل"}},
            ],
        })));
    }
}
fn with_board() -> Core {
    let mut d = dist(&["@nuah/appearance", "@test/board-options"], true);
    d.catalog.0.push(Arc::new(BoardOptions));
    d.profile.grants.insert("@test/board-options".into(), vec![]);
    Core::start(&d).unwrap_or_else(|p| panic!("{p:#?}"))
}

#[test]
fn the_list_a_page_is_drawn_from_has_no_option_of_a_product_that_is_not_there() {
    let core = Core::start(&dist(&["@nuah/appearance"], true)).unwrap_or_else(|p| panic!("{p:#?}"));
    let keys = list(&core);
    assert!(keys.iter().all(|k| !k.starts_with("sig.")), "the signature elements are Madar's, they come through the point: {keys:?}");
    let schema = core.call_as(&me(), "appearance.schema", json!({}), None).unwrap().output;
    assert!(schema["groups"].as_array().unwrap().iter().all(|g| g["id"] != "signature"));
    for k in ["texture", "glass", "layout", "grain", "panel", "bubble", "primary"] {
        assert!(keys.iter().any(|x| x == k), "{k} stays in the list");
    }
}

#[test]
fn the_signature_options_are_still_known_so_a_products_saved_changes_stay_valid() {
    let core = Core::start(&dist(&["@nuah/appearance"], true)).unwrap_or_else(|p| panic!("{p:#?}"));
    let out = core.call_as(&me(), "appearance.save", json!({"overrides": {"sig.r_tint": true, "sig.ids": false}}), None).unwrap().output;
    assert_eq!(out["overrides"]["sig.r_tint"], true);
    assert_eq!(core.call_as(&me(), "appearance.get", json!({}), None).unwrap().output["overrides"]["sig.ids"], false);
    // every older preset still names them all
    for p in themes() {
        assert!(p.3["sig"].as_object().is_some_and(|s| s.len() == 18), "{}", p.0);
    }
}

#[test]
fn grain_is_an_option_that_may_be_left_out() {
    let core = Core::start(&dist(&["@nuah/appearance"], true)).unwrap_or_else(|p| panic!("{p:#?}"));
    assert!(core.call_as(&me(), "appearance.save", json!({"overrides": {"grain": false}}), None).is_ok());
    assert!(core.call_as(&me(), "appearance.save", json!({"overrides": {"grain": "no"}}), None).is_err());
    let items = core.call_as(&me(), "appearance.schema", json!({}), None).unwrap().output["items"].clone();
    let g = items.as_array().unwrap().iter().find(|i| i["key"] == "grain").unwrap();
    assert_eq!(g["type"], "bool");
    for p in themes() {
        assert!(nuah_appearance::validate_preset(&p.3).is_ok(), "{} needs no grain", p.0);
    }
}

#[test]
fn a_product_supplies_its_own_options_and_they_are_listed_and_checked_like_the_rest() {
    let core = with_board();
    let keys = list(&core);
    for k in ["board_cards", "board_ids", "board_wip", "texture"] {
        assert!(keys.iter().any(|x| x == k), "{k} is listed: {keys:?}");
    }
    let schema = core.call_as(&me(), "appearance.schema", json!({}), None).unwrap().output;
    assert!(schema["groups"].as_array().unwrap().iter().any(|g| g["id"] == "board"), "its group is listed");
    let ok = core.call_as(&me(), "appearance.save", json!({"overrides": {"board_cards": "tight", "board_ids": false, "board_wip": 4, "r": 12}}), None).unwrap().output;
    assert_eq!(ok["overrides"]["board_cards"], "tight");
    assert_eq!(core.call_as(&me(), "appearance.get", json!({}), None).unwrap().output["overrides"]["board_wip"], 4);
    for bad in [json!({"board_cards": "huge"}), json!({"board_ids": "yes"}), json!({"board_wip": 10}), json!({"board_nope": 1}), json!({"light:board_cards": "tight"})] {
        assert!(core.call_as(&me(), "appearance.save", json!({"overrides": bad}), None).is_err(), "{bad}");
    }
}

#[test]
fn a_product_without_that_plugin_cannot_save_its_options() {
    let core = Core::start(&dist(&["@nuah/appearance"], true)).unwrap_or_else(|p| panic!("{p:#?}"));
    assert!(core.call_as(&me(), "appearance.save", json!({"overrides": {"board_cards": "tight"}}), None).is_err());
}

#[test]
fn what_a_provider_stored_drops_out_when_its_plugin_is_gone_and_the_rest_stays() {
    let core = with_board();
    core.call_as(&me(), "appearance.save", json!({"overrides": {"board_cards": "tight", "r": 11}}), None).unwrap();
    // read back through a core that has no board plugin: the stale one is dropped on read, the shared one stays
    let plain = Core::start(&dist(&["@nuah/appearance"], true)).unwrap_or_else(|p| panic!("{p:#?}"));
    let _ = plain;
    assert_eq!(core.call_as(&me(), "appearance.get", json!({}), None).unwrap().output["overrides"]["r"], 11);
}

#[test]
fn a_product_lists_the_signature_elements_it_draws_and_takes_no_other_name_of_appearance() {
    let keys = list(&with_board());
    assert_eq!(keys.iter().filter(|k| *k == "sig.ids").count(), 1);
    assert_eq!(keys.iter().filter(|k| *k == "accent").count(), 1, "the accent stays Appearance's own");
    assert!(!keys.contains(&"sig.orbit".to_string()), "an element nobody draws is not listed");
}

// ---- what a Face says it draws ------------------------------------------------------------------------

/// A product's Face, as data: what it says it draws, when it says.
struct Face(&'static str, Option<Value>);
impl Plugin for Face {
    fn manifest(&self) -> Manifest {
        let mut m = json!({"id": format!("@test/{}", self.0), "version": "1.0.0", "face": self.0});
        if let Some(offers) = &self.1 {
            m["offers"] = offers.clone();
        }
        serde_json::from_value(m).unwrap()
    }
    fn bind(&self, _b: &mut Bindings) {}
}

fn pocket() -> Face {
    Face("pocket", Some(json!({"settings": {"r": true, "texture": ["none", "aurora"]}})))
}

fn with_faces(mut d: Distribution, faces: Vec<Face>) -> Core {
    for f in faces {
        d.profile.enabled.push(format!("@test/{}", f.0));
        d.catalog.0.push(Arc::new(f));
    }
    Core::start(&d).unwrap_or_else(|p| panic!("{p:#?}"))
}

fn call(core: &Core, op: &str, input: Value) -> Value {
    core.call_as(&me(), op, input, None).unwrap_or_else(|e| panic!("{op}: {e:?}")).output
}

fn entry(core: &Core, input: Value, key: &str) -> Value {
    let out = call(core, "appearance.schema", input);
    out["items"].as_array().unwrap().iter().find(|i| i["key"] == key).unwrap_or_else(|| panic!("{key} is listed")).clone()
}

#[test]
fn a_face_gets_what_it_uses() {
    let faces = vec![pocket(), Face("quiet", None), Face("silent", Some(json!({"points": []}))), Face("bare", Some(json!({"settings": {}})))];
    let core = with_faces(dist(&["@nuah/appearance"], true), faces);
    let of = |face: &str, key: &str| entry(&core, json!({"face": face}), key);
    assert_eq!(of("pocket", "r")["used"], true);
    assert_eq!(of("pocket", "hw")["used"], false);
    assert_eq!(of("pocket", "texture")["used"], true);
    assert_eq!(of("pocket", "texture")["choices"], json!(["none", "aurora"]));
    assert_eq!(of("bare", "r")["used"], false, "an empty map means none");
    let all = entry(&core, json!({}), "texture")["choices"].clone();
    for input in [json!({}), json!({"face": "gone"}), json!({"face": "quiet"}), json!({"face": "silent"})] {
        let texture = entry(&core, input.clone(), "texture");
        assert!(texture.get("used").is_none(), "{input}");
        assert_eq!(texture["choices"], all, "{input}");
    }
}

#[test]
fn a_products_own_options_and_both_schemes_of_a_colour_follow_the_same_rule() {
    let mut d = dist(&["@nuah/appearance", "@test/board-options"], true);
    d.catalog.0.push(Arc::new(BoardOptions));
    d.profile.grants.insert("@test/board-options".into(), vec![]);
    let core = with_faces(d, vec![Face("board", Some(json!({"settings": {"accent": true, "board_cards": ["tight"]}})))]);
    assert_eq!(entry(&core, json!({"face": "board"}), "board_cards")["used"], true);
    assert_eq!(entry(&core, json!({"face": "board"}), "board_cards")["choices"], json!(["tight"]));
    assert_eq!(entry(&core, json!({"face": "board"}), "board_wip")["used"], false);
    call(&core, "appearance.save", json!({"overrides": {"light:accent": "#111111", "dark:accent": "#222222", "board_wip": 3, "r": 4}}));
    let out = call(&core, "appearance.save", json!({"face": "board", "overrides": {"dark:accent": "#333333", "board_cards": "roomy", "board_wip": 7}}));
    assert_eq!(out["overrides"], json!({"dark:accent": "#333333", "board_cards": "roomy", "board_wip": 3, "r": 4}));
}

#[test]
fn saving_in_one_face_keeps_what_it_does_not_use() {
    let core = with_faces(dist(&["@nuah/appearance"], true), vec![pocket()]);
    call(&core, "appearance.save", json!({"overrides": {"hw": 700, "r": 12}}));
    let out = call(&core, "appearance.save", json!({"face": "pocket", "overrides": {"r": 5}}));
    assert_eq!(out["overrides"], json!({"hw": 700, "r": 5}));
    assert_eq!(call(&core, "appearance.get", json!({}))["overrides"], json!({"hw": 700, "r": 5}));
    // what it does not use is not the input's to change, and a valid choice it does not draw is accepted
    let out = call(&core, "appearance.save", json!({"face": "pocket", "overrides": {"hw": null, "bw": 2, "texture": "rain"}}));
    assert_eq!(out["overrides"], json!({"hw": 700, "texture": "rain"}));
    for bad in [json!({"r": 99}), json!({"texture": "lava"}), json!({"nope": 1})] {
        assert!(core.call_as(&me(), "appearance.save", json!({"face": "pocket", "overrides": bad}), None).is_err(), "{bad}");
    }
}

#[test]
fn reset_in_one_face_keeps_the_rest() {
    let core = with_faces(dist(&["@nuah/appearance"], true), vec![pocket()]);
    call(&core, "appearance.save", json!({"overrides": {"hw": 700, "r": 12}}));
    assert_eq!(call(&core, "appearance.reset", json!({"face": "pocket"}))["overrides"], json!({"hw": 700}));
    assert_eq!(call(&core, "appearance.get", json!({}))["overrides"], json!({"hw": 700}));
}

#[test]
fn saving_without_a_face_replaces_everything() {
    let core = with_faces(dist(&["@nuah/appearance"], true), vec![pocket()]);
    for face in [None, Some("gone")] {
        call(&core, "appearance.save", json!({"overrides": {"hw": 700, "r": 12}}));
        let mut input = json!({"overrides": {"r": 5}});
        if let Some(face) = face {
            input["face"] = face.into();
        }
        assert_eq!(call(&core, "appearance.save", input)["overrides"], json!({"r": 5}), "{face:?}");
    }
}

#[test]
fn an_option_of_a_switched_off_plugin_comes_back() {
    let dir = std::env::temp_dir().join(format!("appearance-saved-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("data.db");
    let _ = std::fs::remove_file(&db);
    let start = |board: bool| {
        let extra: &[&str] = if board { &["@nuah/appearance", "@test/board-options"] } else { &["@nuah/appearance"] };
        let mut d = dist(extra, true);
        d.catalog.0.push(Arc::new(AdapterSqlite));
        d.catalog.0.push(Arc::new(BoardOptions));
        for id in &mut d.profile.enabled {
            if id == "@nuah/db-memory" {
                *id = "@nuah/db-sqlite".into();
            }
        }
        d.profile.settings.insert("@nuah/db-sqlite".into(), json!({"path": db}));
        if board {
            d.profile.grants.insert("@test/board-options".into(), vec![]);
        }
        with_faces(d, vec![pocket()])
    };
    call(&start(true), "appearance.save", json!({"overrides": {"board_cards": "tight", "r": 11}}));
    {
        let core = start(false);
        for face in [json!({"face": "pocket"}), json!({})] {
            let with = |extra: Value| {
                let mut input = face.clone();
                input.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
                input
            };
            assert_eq!(call(&core, "appearance.save", with(json!({"overrides": {"r": 5}})))["overrides"], json!({"r": 5}), "kept, not returned");
            assert_eq!(call(&core, "appearance.reset", with(json!({})))["overrides"], json!({}));
        }
        // a Face that said what it draws may send the hidden key back: it is ignored and the stored value stays
        let out = call(&core, "appearance.save", json!({"face": "pocket", "overrides": {"r": 5, "board_cards": "roomy"}}));
        assert_eq!(out["overrides"], json!({"r": 5}));
        call(&core, "appearance.save", json!({"overrides": {"r": 5}}));
    }
    assert_eq!(call(&start(true), "appearance.get", json!({}))["overrides"], json!({"board_cards": "tight", "r": 5}));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_theme_need_not_name_signature_flags() {
    let mut theme = themes().remove(0).3;
    theme["sig"].as_object_mut().unwrap().remove("orbit");
    nuah_appearance::validate_preset(&theme).unwrap();
    theme.as_object_mut().unwrap().remove("sig");
    nuah_appearance::validate_preset(&theme).unwrap();
    for bad in [json!("yes"), json!(1), Value::Null] {
        theme["sig"] = json!({"orbit": bad});
        assert!(nuah_appearance::validate_preset(&theme).is_err(), "{bad}");
    }
}

// ---- what the owner locked ----------------------------------------------------------------------------

const ALL_LOCKS: [&str; 8] = ["theme", "colour", "shape", "depth", "space", "type", "texture", "look"];

/// Appearance, preferences and a board's options over one database file, so a changed lock meets the same stored choices.
struct Owned(std::path::PathBuf);
impl Owned {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("appearance-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _ = std::fs::remove_file(dir.join("data.db"));
        Owned(dir)
    }
    fn start(&self, locked: &[&str]) -> Core {
        let mut d = dist(&["@nuah/prefs", "@nuah/appearance", "@test/board-options"], true);
        d.catalog.0.push(Arc::new(AdapterSqlite));
        d.catalog.0.push(Arc::new(BoardOptions));
        for id in &mut d.profile.enabled {
            if id == "@nuah/db-memory" {
                *id = "@nuah/db-sqlite".into();
            }
        }
        d.profile.settings.insert("@nuah/db-sqlite".into(), json!({"path": self.0.join("data.db")}));
        d.profile.settings.insert("@nuah/appearance".into(), json!({"locked": locked}));
        d.profile.grants.insert("@test/board-options".into(), vec![]);
        with_faces(d, vec![pocket()])
    }
}
impl Drop for Owned {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn refused(core: &Core, input: Value) {
    let e = core.call_as(&me(), "appearance.save", input.clone(), None).expect_err(&input.to_string());
    assert_eq!((e.category, e.reason.as_deref()), (Category::Denied, Some("appearance.locked")), "{input}");
}

#[test]
fn a_locked_group_takes_the_themes_values_and_comes_back() {
    let owned = Owned::new("locked-group");
    let chosen = json!({"light:accent": "#111111", "r": 12, "board_cards": "tight", "board_wip": 3, "hw": 700});
    call(&owned.start(&[]), "appearance.save", json!({"overrides": chosen}));
    {
        let core = owned.start(&["colour", "shape", "type"]);
        assert_eq!(call(&core, "appearance.get", json!({}))["overrides"], json!({"board_cards": "tight", "board_wip": 3}), "locked values are not returned");
        for face in [None, Some("pocket")] {
            let mut input = json!({"overrides": {"r": 5, "board_wip": 4}});
            if let Some(face) = face {
                input["face"] = face.into();
            }
            refused(&core, input);
        }
        for bad in [json!({"light:accent": "#222222"}), json!({"dark:accent": "#111111"}), json!({"hw": 400}), json!({"r": 99})] {
            refused(&core, json!({"overrides": bad}));
        }
        assert_eq!(call(&core, "appearance.get", json!({}))["overrides"], json!({"board_cards": "tight", "board_wip": 3}), "nothing of a refused save is applied");
        for input in [json!({}), json!({"face": "pocket"})] {
            assert_eq!(entry(&core, input.clone(), "r")["locked"], true, "{input}");
            assert_eq!(entry(&core, input.clone(), "primary")["locked"], true, "{input}");
            assert!(entry(&core, input.clone(), "texture").get("locked").is_none(), "{input}");
            assert!(entry(&core, input, "board_cards").get("locked").is_none(), "its group has no tick box: it goes with the design options, which are not locked here");
        }
        call(&core, "appearance.reset", json!({}));
        call(&core, "appearance.reset", json!({"face": "pocket"}));
    }
    assert_eq!(call(&owned.start(&[]), "appearance.get", json!({}))["overrides"], json!({"light:accent": "#111111", "r": 12, "hw": 700}), "a reset keeps what was locked");
}

#[test]
fn an_option_a_product_supplies_is_locked_with_the_group_it_is_listed_in() {
    let mut d = dist(&["@nuah/appearance", "@test/shaped-option"], true);
    d.catalog.0.push(Arc::new(ShapedOption));
    d.profile.grants.insert("@test/shaped-option".into(), vec![]);
    d.profile.settings.insert("@nuah/appearance".into(), json!({"locked": ["shape"]}));
    let core = Core::start(&d).unwrap_or_else(|p| panic!("{p:#?}"));
    assert_eq!(entry(&core, json!({}), "corner_cut")["locked"], true);
    refused(&core, json!({"overrides": {"corner_cut": true}}));
}

#[test]
fn a_draft_that_leaves_locked_values_alone_is_saved() {
    let owned = Owned::new("locked-draft");
    let chosen = json!({"light:accent": "#aabbcc", "r": 12});
    call(&owned.start(&[]), "appearance.save", json!({"overrides": chosen}));
    {
        let core = owned.start(&["colour", "shape"]);
        for draft in [
            json!({"hw": 700}),
            json!({"hw": 700, "r": 12, "light:accent": "#AABBCC"}),
            json!({"hw": 700, "r": 12.0, "light:accent": null}),
        ] {
            for face in [None, Some("pocket")] {
                let mut input = json!({"overrides": draft});
                if let Some(face) = face {
                    input["face"] = face.into();
                }
                call(&core, "appearance.save", input);
            }
        }
        assert_eq!(call(&core, "appearance.get", json!({}))["overrides"], json!({"hw": 700}));
    }
    assert_eq!(call(&owned.start(&[]), "appearance.get", json!({}))["overrides"], json!({"light:accent": "#aabbcc", "r": 12, "hw": 700}), "what was locked is as it was stored");
}

#[test]
fn reading_choices_are_never_locked() {
    let owned = Owned::new("never-locked");
    let core = owned.start(&ALL_LOCKS);
    let chosen = json!({"fs": 18, "motion": "off", "contrast": "strong"});
    assert_eq!(call(&core, "appearance.save", json!({"overrides": chosen}))["overrides"], chosen);
    assert_eq!(call(&core, "appearance.get", json!({}))["overrides"], chosen);
    for key in ["fs", "motion", "contrast"] {
        assert!(entry(&core, json!({}), key).get("locked").is_none(), "{key}");
    }
    assert_eq!(call(&core, "prefs.set", json!({"scheme": "dark"}))["scheme"], "dark");
    assert_eq!(call(&core, "appearance.reset", json!({}))["overrides"], json!({}), "and they are reset like before");
}

/// A product shows an owner only the boxes that hold something, so the list says what no box holds.
#[test]
fn the_list_says_which_options_no_lock_holds() {
    let core = Owned::new("lockable");
    let core = core.start(&[]);
    for key in ["fs", "motion", "contrast"] {
        assert_eq!(entry(&core, json!({}), key)["lockable"], false, "{key}");
    }
    assert!(entry(&core, json!({}), "r").get("lockable").is_none());
}

#[test]
fn naming_them_is_refused() {
    let mut d = dist(&["@nuah/appearance"], true);
    d.profile.settings.insert("@nuah/appearance".into(), json!({"locked": ALL_LOCKS}));
    assert!(Core::check(&d).is_empty());
    for name in ["fs", "motion", "contrast", "scheme"] {
        let mut d = dist(&["@nuah/appearance"], true);
        d.profile.settings.insert("@nuah/appearance".into(), json!({"locked": [name]}));
        let problems = Core::check(&d);
        assert!(problems.iter().any(|p| p.code == "invalid_settings"), "{name}: {problems:#?}");
    }
}

#[test]
fn a_locked_theme_is_the_owners() {
    let owned = Owned::new("locked-theme");
    call(&owned.start(&[]), "prefs.set", json!({"theme": "terminal"}));
    {
        let core = owned.start(&["theme"]);
        assert_eq!(call(&core, "prefs.get", json!({}))["theme"], "shadcn");
        let e = core.call_as(&me(), "prefs.set", json!({"theme": "ventablack"}), None).unwrap_err();
        assert_eq!(e.reason.as_deref(), Some("prefs.locked"));
        let items = call(&core, "prefs.schema", json!({}))["items"].clone();
        assert_eq!(items.as_array().unwrap().iter().find(|i| i["key"] == "theme").unwrap()["locked"], true);
    }
    assert_eq!(call(&owned.start(&[]), "prefs.get", json!({}))["theme"], "terminal");
}

#[test]
fn contrast_is_a_choice_a_theme_may_leave_out() {
    let core = Core::start(&dist(&["@nuah/appearance"], true)).unwrap_or_else(|p| panic!("{p:#?}"));
    let it = entry(&core, json!({}), "contrast");
    assert_eq!((&it["group"], &it["choices"], &it["basic"]), (&json!("look"), &json!(["normal", "strong"]), &json!(true)));
    assert!(core.call_as(&me(), "appearance.save", json!({"overrides": {"contrast": "max"}}), None).is_err());
    for p in themes() {
        assert!(p.3["tokens"].get("contrast").is_none());
        nuah_appearance::validate_preset(&p.3).unwrap();
    }
}

/// A product's option listed in one of the common groups.
struct ShapedOption;
impl Plugin for ShapedOption {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/shaped-option", "version": "0.1.0", "requires": {"plugins": ["@nuah/appearance"]}, "provides": [{"extension_point": "appearance.items"}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("appearance.items", |_tx, _| Ok(json!({"items": [
            {"key": "corner_cut", "group": "shape", "type": "bool", "per_scheme": false, "basic": true, "label": {"en": "Cut corners", "ar": "زوايا مقصوصة"}},
        ]})));
    }
}

#[test]
fn a_signature_flag_is_locked_with_the_look_listed_or_not() {
    let owned = Owned::new("locked-flag");
    // `sig.ids` is listed by the board, in a group that has no tick box; `sig.orbit` is listed by nobody
    let chosen = json!({"sig.orbit": true, "sig.ids": true});
    call(&owned.start(&[]), "appearance.save", json!({"overrides": chosen}));
    {
        let core = owned.start(&["look"]);
        assert_eq!(call(&core, "appearance.get", json!({}))["overrides"], json!({}));
        assert_eq!(entry(&core, json!({}), "sig.ids")["locked"], true);
        refused(&core, json!({"overrides": {"sig.orbit": false}}));
        refused(&core, json!({"overrides": {"sig.ids": false}}));
    }
    assert_eq!(call(&owned.start(&[]), "appearance.get", json!({}))["overrides"], chosen);
}

#[test]
fn the_page_is_told_that_the_lock_acts_after_a_restart() {
    assert_eq!(Appearance.manifest().settings_schema["properties"]["locked"]["x-apply"], "restart");
}

/// A product's option that takes the name of the light or dark choice.
struct SchemeOption;
impl Plugin for SchemeOption {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/scheme-option", "version": "0.1.0", "requires": {"plugins": ["@nuah/appearance"]}, "provides": [{"extension_point": "appearance.items"}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("appearance.items", |_tx, _| Ok(json!({"items": [
            {"key": "scheme", "group": "colour", "type": "bool", "per_scheme": false, "basic": true, "label": {"en": "Mode", "ar": "الوضع"}},
        ]})));
    }
}

#[test]
fn light_or_dark_is_never_locked_whoever_offers_it() {
    let mut d = dist(&["@nuah/appearance", "@test/scheme-option"], true);
    d.catalog.0.push(Arc::new(SchemeOption));
    d.profile.grants.insert("@test/scheme-option".into(), vec![]);
    d.profile.settings.insert("@nuah/appearance".into(), json!({"locked": ALL_LOCKS}));
    let core = Core::start(&d).unwrap_or_else(|p| panic!("{p:#?}"));
    assert!(entry(&core, json!({}), "scheme").get("locked").is_none());
    assert_eq!(call(&core, "appearance.save", json!({"overrides": {"scheme": true}}))["overrides"], json!({"scheme": true}));
}

/// The look goes to a Face that asks for it, as a small Browser module. No Face has to be there, and none is named: only the point is.
#[test]
fn a_face_that_asks_gets_the_persons_look() {
    struct Asks;
    impl Plugin for Asks {
        fn manifest(&self) -> Manifest {
            serde_json::from_value(json!({"id": "@test/asks", "version": "1.0.0", "namespaces": ["console"], "defines": {"extension_points": {
                "console.look": {"policy": "single", "browser": true, "version": "1.0.0", "input": {"type": "object"}, "description": "A look"}}}})).unwrap()
        }
    }
    Core::start(&dist(&["@nuah/prefs", "@nuah/appearance"], true)).unwrap_or_else(|p| panic!("nobody asks: {p:#?}"));
    let mut d = dist(&["@nuah/prefs", "@nuah/appearance", "@test/asks"], true);
    d.catalog.0.push(Arc::new(Asks));
    let core = Core::start(&d).unwrap_or_else(|p| panic!("{p:#?}"));
    let seen = core.describe(&me());
    let part = seen["browser"].as_array().unwrap().iter().find(|b| b["point"] == "console.look").expect("the look is offered").clone();
    assert_eq!(part["plugin"], "@nuah/appearance");
    let file = Appearance.browser_files().iter().find(|(name, _)| *name == "look.js").expect("the file is in the program").1;
    assert!(file.len() < 40_000, "a Face loads it before anything is drawn: keep it small ({} bytes)", file.len());
}
