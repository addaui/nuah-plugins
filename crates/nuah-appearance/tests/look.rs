// SPDX-License-Identifier: Apache-2.0
//! A look copied from another product and pasted here: what it would change and what is left out.

use nuah_adapters::*;
use nuah_appearance::{theme_ids, themes, Appearance, Theme};
use nuah_kernel::*;
use nuah_prefs::Prefs;
use serde_json::{json, Value};
use std::sync::Arc;

/// A product's Face, as data.
struct Face(&'static str, Value);
impl Plugin for Face {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": format!("@test/{}", self.0), "version": "1.0.0", "face": self.0, "offers": {"settings": self.1}})).unwrap()
    }
    fn bind(&self, _b: &mut Bindings) {}
}

/// A plugin with personal settings of its own.
struct Shop;
impl Plugin for Shop {
    fn manifest(&self) -> Manifest {
        let looks = |mut p: Value, label: &str| {
            p["x-label"] = json!({"en": label});
            if p.get("x-about").is_none() {
                p["x-about"] = "looks".into();
            }
            p
        };
        serde_json::from_value(json!({"id": "@test/shop", "version": "1.0.0", "namespaces": ["shop"], "person_settings": {"type": "object", "properties": {
            "shop.tilt": looks(json!({"type": "boolean", "default": false}), "Tilt"),
            "shop.tint": looks(json!({"type": "string", "x-kind": "color", "default": "#000000"}), "Tint"),
            "shop.motto": looks(json!({"type": "string", "maxLength": 20, "default": "hello"}), "Motto"),
            "shop.corners": looks(json!({"type": "string", "enum": ["a", "b"], "default": "a", "x-drawn-by": "product", "x-choices": {"a": {"en": "A"}, "b": {"en": "B"}}}), "Corners"),
            "shop.quiet": looks(json!({"type": "boolean", "default": false, "x-about": "behaviour"}), "Quiet"),
        }}}))
        .unwrap()
    }
    fn bind(&self, _b: &mut Bindings) {}
}

/// A Core with a stored choice that survives a changed lock.
fn start(db: Option<&std::path::Path>, locked: &[&str]) -> Core {
    let mut list: Vec<Arc<dyn Plugin>> = vec![
        Arc::new(AdapterMemory), Arc::new(AdapterSqlite), Arc::new(AuthLocal), Arc::new(PolicyAllowAll), Arc::new(StdClock), Arc::new(StdIds), Arc::new(Prefs), Arc::new(Appearance), Arc::new(Shop),
        Arc::new(Face("pocket", json!({"r": true, "texture": ["none", "aurora"]}))),
        Arc::new(Face("slim", json!({"texture": ["none", "aurora"], "shop.corners": ["a"], "shop.motto": true}))),
        Arc::new(Face("desk", json!({"r": true, "bw": true, "depth": true, "texture": true, "backdrop_media": true}))),
    ];
    for t in themes() {
        list.push(Arc::new(t));
    }
    let other = themes().remove(0).3;
    list.push(Arc::new(Theme("@acme/theme-neon".into(), "Neon".into(), String::new(), other)));
    let store = if db.is_some() { "@nuah/db-sqlite" } else { "@nuah/db-memory" };
    let mut enabled: Vec<String> =
        [store, "@nuah/auth-local", "@nuah/policy-allow-all", "@nuah/clock-system", "@nuah/ids-random", "@nuah/prefs", "@nuah/appearance", "@test/shop", "@test/pocket", "@test/slim", "@test/desk"].map(String::from).to_vec();
    enabled.extend(theme_ids());
    enabled.push("@acme/theme-neon".into());
    let mut profile = Profile { name: "t".into(), enabled, ..Default::default() };
    for id in ["@nuah/prefs", "@nuah/appearance"] {
        profile.grants.insert(id.into(), vec!["emit".into()]);
    }
    if let Some(db) = db {
        profile.settings.insert("@nuah/db-sqlite".into(), json!({"path": db}));
    }
    profile.settings.insert("@nuah/appearance".into(), json!({"locked": locked}));
    Core::start(&Distribution { name: "t".into(), catalog: Catalog(list), profile }).unwrap_or_else(|p| panic!("{p:#?}"))
}

fn plain() -> Core {
    start(None, &[])
}

fn call(core: &Core, op: &str, input: Value) -> Value {
    core.call_as(&Identity::new("ann", "Ann", &[]), op, input, None).unwrap_or_else(|e| panic!("{op}: {e:?}")).output
}

fn input(look: &str, face: Option<&str>) -> Value {
    let mut input = json!({"look": look});
    if let Some(face) = face {
        input["face"] = face.into();
    }
    input
}

/// What a pasted look would do; the draft it answers must be one `appearance.save` takes.
fn preview(core: &Core, look: Value, face: Option<&str>) -> Value {
    let out = call(core, "appearance.preview", input(&look.to_string(), face));
    let mut save = input("", face);
    save.as_object_mut().unwrap().remove("look");
    save["overrides"] = out["overrides"].clone();
    // the draft is saved to show it can be, then the stored look is put back
    let stored = call(core, "appearance.get", json!({}))["overrides"].clone();
    call(core, "appearance.save", save);
    call(core, "appearance.save", json!({"overrides": stored}));
    out
}

fn out_of(list: &[(&str, &str)]) -> Value {
    list.iter().map(|(key, why)| json!({"key": key, "why": why})).collect()
}

/// Another publisher's theme is found by its whole id: cut down to its name, no Face could find it.
#[test]
fn a_theme_of_another_publisher_keeps_its_publisher() {
    let theme = |id: &str| json!({"format": "look/2", "theme": id, "overrides": {}});
    let core = plain();
    assert_eq!(preview(&core, theme("@acme/theme-neon"), None)["theme"], "@acme/theme-neon");
    // a short name, and another publisher's id, are not taken for a theme they only share a name with
    for id in ["neon", "@nuah/theme-neon", "@other/theme-terminal"] {
        let out = preview(&core, theme(id), None);
        assert_eq!((out.get("theme"), &out["left_out"]), (None, &out_of(&[("theme", "no_such_theme")])), "{id}");
    }
}

#[test]
fn the_look_madar_copied_before_is_still_read() {
    let core = plain();
    let out = preview(&core, json!({"theme": "ventablack", "scheme": "dark", "overrides": {"r": 12, "light:accent": "#AABBCC"}}), None);
    assert_eq!(out, json!({"theme": "ventablack", "scheme": "dark", "settings": {}, "left_out": [],
        "overrides": {"light:accent": "#aabbcc", "r": 12},
        "changes": [{"key": "light:accent", "from": null, "to": "#aabbcc"}, {"key": "r", "from": null, "to": 12}]}));
    let out = preview(&core, json!({"format": "look/2", "theme": "@nuah/theme-terminal", "overrides": {}}), None);
    assert_eq!(out, json!({"theme": "terminal", "settings": {}, "left_out": [], "overrides": {}, "changes": []}));
}

#[test]
fn each_reason_is_given() {
    let core = start(None, &["depth"]);
    let out = preview(&core, json!({"theme": "neon", "scheme": "purple", "overrides": {"nope": 1, "dark:r": 3, "hw": 700, "depth": 50, "bw": 9, "texture": "media", "r": 12}}), Some("desk"));
    assert_eq!(out["left_out"], out_of(&[("bw", "bad_value"), ("dark:r", "unknown"), ("depth", "locked"), ("hw", "not_used"), ("nope", "unknown"), ("scheme", "bad_value"), ("texture", "picture"), ("theme", "no_such_theme")]));
    assert_eq!(out["overrides"], json!({"r": 12}));
    assert!(out.get("theme").is_none() && out.get("scheme").is_none(), "{out}");
    let core = start(None, &["theme"]);
    let out = preview(&core, json!({"theme": "terminal", "overrides": {}}), None);
    assert_eq!(out["left_out"], out_of(&[("theme", "locked")]));
    assert!(out.get("theme").is_none(), "{out}");
}

#[test]
fn an_object_as_a_value_is_left_out() {
    let out = preview(&plain(), json!({"theme": {"a": 1}, "overrides": {"r": {"a": 1}, "material": ["glass"]}, "settings": {"shop.tilt": {}}}), None);
    assert_eq!(out["left_out"], out_of(&[("material", "bad_value"), ("r", "bad_value"), ("shop.tilt", "bad_value"), ("theme", "bad_value")]));
    assert_eq!((&out["overrides"], &out["settings"]), (&json!({}), &json!({})));
}

#[test]
fn what_the_look_lacks_goes_back_to_the_theme_where_the_face_may_change_it() {
    let core = plain();
    call(&core, "appearance.save", json!({"overrides": {"r": 12, "hw": 700, "light:accent": "#111111"}}));
    let out = preview(&core, json!({"overrides": {"r": 12.0, "texture": "aurora", "bw": null}}), Some("pocket"));
    assert_eq!(out["changes"], json!([{"key": "texture", "from": null, "to": "aurora"}]), "an equal value is no change");
    assert_eq!(out["overrides"], json!({"r": 12, "hw": 700, "light:accent": "#111111", "texture": "aurora"}));
    let out = preview(&core, json!({"overrides": {"r": 5}}), None);
    assert_eq!(out["changes"], json!([{"key": "hw", "from": 700, "to": null}, {"key": "light:accent", "from": "#111111", "to": null}, {"key": "r", "from": 12, "to": 5}]));
    assert_eq!(out["overrides"], json!({"r": 5}));
    // a value that is left out does not send the present one back to the theme
    let out = preview(&core, json!({"overrides": {"r": 99, "hw": 700, "light:accent": "#111111"}}), None);
    assert_eq!((&out["changes"], &out["overrides"]["r"]), (&json!([]), &json!(12)));
}

#[test]
fn a_locked_value_is_neither_a_change_nor_in_the_draft() {
    let dir = std::env::temp_dir().join(format!("appearance-look-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("data.db");
    let _ = std::fs::remove_file(&db);
    call(&start(Some(&db), &[]), "appearance.save", json!({"overrides": {"r": 12, "hw": 700}}));
    let out = preview(&start(Some(&db), &["shape"]), json!({"overrides": {}}), None);
    assert_eq!(out["changes"], json!([{"key": "hw", "from": 700, "to": null}]));
    assert_eq!(out["overrides"], json!({}));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_picture_never_travels() {
    let core = plain();
    call(&core, "appearance.save", json!({"overrides": {"texture": "aurora", "backdrop_media": "mine"}}));
    let present = json!({"texture": "aurora", "backdrop_media": "mine"});
    for face in [None, Some("desk")] {
        let out = preview(&core, json!({"overrides": {"texture": "media", "backdrop_media": "theirs"}}), face);
        assert_eq!(out["left_out"], out_of(&[("backdrop_media", "picture"), ("texture", "picture")]), "{face:?}");
        assert_eq!((&out["overrides"], &out["changes"]), (&present, &json!([])), "{face:?}");
        let out = preview(&core, json!({"overrides": {}}), face);
        assert_eq!(out["changes"], json!([{"key": "texture", "from": "aurora", "to": null}]), "{face:?}");
        assert_eq!(out["overrides"], json!({"backdrop_media": "mine"}), "{face:?}");
    }
}

#[test]
fn declared_looks_travel_and_behaviour_does_not() {
    let core = plain();
    let settings = json!({"shop.tilt": true, "shop.tint": "red", "shop.motto": "", "shop.corners": "b", "shop.quiet": true, "shop.nope": 1});
    let out = preview(&core, json!({"format": "look/2", "overrides": {}, "settings": settings}), Some("pocket"));
    assert_eq!(out["settings"], json!({"shop.tilt": true}));
    assert_eq!(out["left_out"], out_of(&[("shop.corners", "not_used"), ("shop.motto", "bad_value"), ("shop.nope", "unknown"), ("shop.quiet", "unknown"), ("shop.tint", "bad_value")]));
    let out = preview(&core, json!({"overrides": {}, "settings": {"shop.corners": "b", "shop.tint": "", "shop.motto": "hi"}}), None);
    assert_eq!(out["settings"], json!({"shop.corners": "b", "shop.tint": "", "shop.motto": "hi"}));
    call(&core, "prefs.set", out["settings"].clone());
}

fn refusal(core: &Core, look: &str) -> (Category, Option<String>) {
    let e = core.call_as(&Identity::new("ann", "Ann", &[]), "appearance.preview", input(look, None), None).expect_err(look);
    (e.category, e.reason)
}

#[test]
fn text_that_is_no_look_is_refused() {
    let core = plain();
    for bad in ["", "[]", "null", "{}", "a look", r#"{"overrides": []}"#, r#"{"format": "look/9", "overrides": {}}"#, r#"{"format": null, "overrides": {}}"#, r#"{"overrides": {}, "settings": []}"#] {
        assert_eq!(refusal(&core, bad), (Category::Invalid, Some("appearance.not_a_look".into())), "{bad}");
    }
}

#[test]
fn a_too_large_text_is_refused() {
    let core = plain();
    let text = |filler: String| format!(r#"{{"overrides": {{}}, "note": "{filler}"}}"#);
    let room = 65536 - text(String::new()).len();
    call(&core, "appearance.preview", input(&text("a".repeat(room)), None));
    assert_eq!(refusal(&core, &text("a".repeat(room + 1))).0, Category::Invalid);
    // fewer characters than the limit, more bytes
    assert_eq!(refusal(&core, &text("é".repeat(room / 2 + 1))).0, Category::Invalid);
}

#[test]
fn preview_changes_nothing() {
    let core = plain();
    call(&core, "appearance.save", json!({"overrides": {"r": 12}}));
    let before = (call(&core, "appearance.get", json!({})), call(&core, "prefs.get", json!({})));
    let look = json!({"theme": "ventablack", "scheme": "dark", "overrides": {"r": 5, "bw": 2}, "settings": {"shop.tilt": true}});
    call(&core, "appearance.preview", input(&look.to_string(), None));
    assert_eq!((call(&core, "appearance.get", json!({})), call(&core, "prefs.get", json!({}))), before);
}

#[test]
fn a_choice_the_face_does_not_draw_is_left_out() {
    let core = plain();
    call(&core, "appearance.save", json!({"overrides": {"texture": "aurora"}}));
    let out = preview(&core, json!({"overrides": {"texture": "grid"}, "settings": {"shop.corners": "b"}}), Some("slim"));
    assert_eq!(out["left_out"], out_of(&[("shop.corners", "not_used"), ("texture", "not_used")]));
    assert_eq!((&out["overrides"], &out["changes"], &out["settings"]), (&json!({"texture": "aurora"}), &json!([]), &json!({})));
    let out = preview(&core, json!({"overrides": {"texture": "none"}, "settings": {"shop.corners": "a", "shop.motto": "hi"}}), Some("slim"));
    assert_eq!((&out["left_out"], &out["overrides"], &out["settings"]), (&json!([]), &json!({"texture": "none"}), &json!({"shop.corners": "a", "shop.motto": "hi"})));
    // a value that is no choice at all is still a bad value, and saving stays as lenient as it was
    let out = preview(&core, json!({"overrides": {"texture": "lava"}}), Some("slim"));
    assert_eq!(out["left_out"], out_of(&[("texture", "bad_value")]));
    assert_eq!(call(&core, "appearance.save", json!({"face": "slim", "overrides": {"texture": "grid"}}))["overrides"], json!({"texture": "grid"}));
}

#[test]
fn each_key_is_left_out_once() {
    let look = json!({"theme": "neon", "scheme": "purple", "overrides": {"theme": "x", "scheme": "y", "shop.tilt": true}, "settings": {"theme": 1, "shop.tilt": 1}});
    let out = preview(&plain(), look, None);
    assert_eq!(out["left_out"], out_of(&[("scheme", "bad_value"), ("shop.tilt", "bad_value"), ("theme", "no_such_theme")]));
}
