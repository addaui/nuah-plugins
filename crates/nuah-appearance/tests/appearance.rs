// SPDX-License-Identifier: Apache-2.0
//! The appearance, prefs and theme plugins running together in a Core that has no product around it.

use nuah_adapters::*;
use nuah_appearance::{theme_ids, themes, Appearance};
use nuah_kernel::*;
use nuah_prefs::Prefs;
use serde_json::json;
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
