// SPDX-License-Identifier: Apache-2.0
//! Avatars in a Core of their own, with no product around them: each person's own, copied and removed; scene packs a person adds
//! are theirs, beside the presets everyone has; the generators' modules are listed for the Face.
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::Arc;

fn core() -> Core {
    let list: Vec<Arc<dyn Plugin>> = vec![
        Arc::new(nuah_adapters::AdapterMemory), Arc::new(nuah_adapters::AuthLocal), Arc::new(nuah_adapters::PolicyRoles), Arc::new(nuah_adapters::StdClock), Arc::new(nuah_adapters::StdIds),
        Arc::new(nuah_avatars::Avatars), Arc::new(nuah_avatar_pixelbot::AvatarPixelbot), Arc::new(nuah_avatar_upload::AvatarUpload), Arc::new(nuah_avatar_orb::AvatarOrb),
        Arc::new(nuah_avatar_scene::AvatarScene), Arc::new(nuah_avatar_pixijs3d::AvatarPixijs3d),
    ];
    let profile = Profile { name: "test".into(), enabled: list.iter().map(|p| p.manifest().id).collect(), ..Default::default() };
    Core::start(&Distribution { name: "test".into(), catalog: Catalog(list), profile }).unwrap_or_else(|p| panic!("start failed: {p:#?}"))
}
fn who(n: &str) -> Identity {
    Identity::new(n, n, &["member"])
}
fn ok(c: &Core, w: &Identity, op: &str, input: Value) -> Value {
    c.call_as(w, op, input, None).unwrap_or_else(|e| panic!("{op}: {e:?}")).output
}
fn reason(c: &Core, w: &Identity, op: &str, input: Value) -> String {
    c.call_as(w, op, input, None).unwrap_err().reason.unwrap_or_default()
}
const STILL: &str = "data:image/webp;base64,UklGRg==";

#[test]
fn an_avatar_is_the_persons_own_and_can_be_copied_and_removed() {
    let c = core();
    let (sara, omar) = (who("sara"), who("omar"));
    ok(&c, &sara, "avatars.save", json!({"for": "agent:1", "generator": "orb", "settings": {"hue": 10}, "stills": {"idle": STILL, "thinking": STILL}}));
    let shown = ok(&c, &sara, "avatars.many", json!({"for": ["agent:1"]}))["avatars"]["agent:1"].clone();
    assert_eq!((shown["settings"]["hue"].as_i64(), shown["stills"].as_object().unwrap().len()), (Some(10), 1), "only the resting still unless all are asked for");
    assert_eq!(ok(&c, &sara, "avatars.many", json!({"for": ["agent:1"], "stills": true}))["avatars"]["agent:1"]["stills"].as_object().unwrap().len(), 2);
    assert_eq!(ok(&c, &omar, "avatars.many", json!({"for": ["agent:1"]}))["avatars"], json!({}), "nobody else sees it");
    assert_eq!(ok(&c, &sara, "avatars.copy", json!({"from": "agent:1", "to": "agent:2"}))["copied"], true);
    assert_eq!(ok(&c, &sara, "avatars.copy", json!({"from": "agent:9", "to": "agent:3"}))["copied"], false);
    ok(&c, &sara, "avatars.remove", json!({"for": "agent:1"}));
    let left = ok(&c, &sara, "avatars.many", json!({"for": ["agent:1", "agent:2", "agent:3"]}))["avatars"].clone();
    assert_eq!(left.as_object().unwrap().keys().collect::<Vec<_>>(), ["agent:2"]);
}

#[test]
fn what_does_not_fit_is_refused_with_its_reason() {
    let (c, sara) = (core(), who("sara"));
    let save = |v: Value| reason(&c, &sara, "avatars.save", v);
    assert_eq!(save(json!({"for": "elsewhere", "generator": "orb", "settings": {}})), "avatars.bad_ref");
    assert_eq!(save(json!({"for": "agent:1", "generator": "orb", "settings": {}, "stills": {"idle": "https://example.com/x.png"}})), "avatars.bad_still");
    assert_eq!(save(json!({"for": "agent:1", "generator": "upload", "settings": {"image": "x".repeat(250_000)}})), "avatars.too_big");
}

fn pack(id: &str, name: &str) -> Value {
    json!({"pack": {"format": 1, "id": id, "name": name, "layers": [{"shape": "circle", "x": 50, "y": 50, "r": 20, "fill": "#ffffff"}]}})
}
fn ids(list: &Value) -> Vec<&str> {
    list.as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap()).collect()
}

#[test]
fn a_scene_pack_a_person_adds_is_theirs_alone() {
    let c = core();
    let (sara, omar) = (who("sara"), who("omar"));
    assert_eq!(ids(&ok(&c, &omar, "avatarscene.list", json!({}))["presets"]), ["nova-bot", "pip-the-pocket-plotter", "lumen-moon-fox"], "everyone has the presets");
    ok(&c, &sara, "avatarscene.install", pack("dot", "Dot"));
    assert_eq!(ok(&c, &omar, "avatarscene.list", json!({}))["packs"], json!([]), "nobody else sees it");
    // the same id is another person's own, and neither touches the other's
    ok(&c, &omar, "avatarscene.install", pack("dot", "Omar's dot"));
    ok(&c, &omar, "avatarscene.remove", json!({"id": "dot"}));
    let mine = ok(&c, &sara, "avatarscene.list", json!({}));
    assert_eq!(mine["packs"][0]["name"], "Dot");
    ok(&c, &sara, "avatarscene.install", pack("dot", "Dot again"));
    let again = ok(&c, &sara, "avatarscene.list", json!({}));
    assert_eq!((&again["packs"][0]["name"], &again["added"]["dot"]), (&json!("Dot again"), &mine["added"]["dot"]), "replacing keeps the first date");
    assert_eq!(reason(&c, &sara, "avatarscene.install", json!({"pack": {"format": 1, "id": "bad", "name": "Bad", "layers": [{"shape": "script"}]}})), "avatarscene.bad_pack");
}

#[test]
fn a_person_keeps_ten_packs_at_most_and_no_preset_is_taken_over() {
    let (c, sara) = (core(), who("sara"));
    assert_eq!(ok(&c, &sara, "avatarscene.install", pack("nova-bot", "Mine"))["id"], "nova-bot-2");
    assert_eq!(ok(&c, &sara, "avatarscene.remove", json!({"id": "nova-bot"}))["removed"], false, "a preset stays");
    for n in 0..9 {
        ok(&c, &sara, "avatarscene.install", pack(&format!("p{n}"), "P"));
    }
    assert_eq!(reason(&c, &sara, "avatarscene.install", pack("eleventh", "E")), "avatarscene.too_many");
    ok(&c, &sara, "avatarscene.install", pack("p0", "Changed"));
    ok(&c, &sara, "avatarscene.remove", json!({"id": "p1"}));
    ok(&c, &sara, "avatarscene.install", pack("eleventh", "E"));
}

#[test]
fn the_face_is_told_of_every_generator_module() {
    let modules = core().browser_modules();
    let mut from: Vec<&str> = modules.iter().filter(|m| m["point"] == "avatars.generator").map(|m| m["plugin"].as_str().unwrap()).collect();
    from.sort();
    assert_eq!(from, ["@nuah/avatar-orb", "@nuah/avatar-pixelbot", "@nuah/avatar-pixijs3d", "@nuah/avatar-scene", "@nuah/avatar-upload"]);
}
