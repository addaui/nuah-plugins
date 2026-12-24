// SPDX-License-Identifier: Apache-2.0
//! Scene packs (Numas ADRs 0162 and 0166): avatar generators written as data, which a person can ask any agent to write. Presets
//! ship with this plugin and everyone has them; a pack a person adds is theirs alone. The server checks a pack's shape and
//! limits before keeping it; the Browser module draws it. A pack holds no code, no link and no picture.
use nuah_kernel::*;
use serde_json::{json, Map, Value};

pub struct AvatarScene;

const OWN: &str = "avatarscene.own";
/// How many packs of their own a person keeps.
const MAX_OWN: usize = 10;
/// The packs everyone has, in the order they are shown.
const PRESETS: [&str; 3] = [include_str!("../presets/nova-bot.json"), include_str!("../presets/pip-the-pocket-plotter.json"), include_str!("../presets/lumen-moon-fox.json")];

fn presets() -> Vec<Value> {
    PRESETS.iter().map(|p| serde_json::from_str(p).expect("a preset is JSON")).collect()
}

/// A person's packs as they are kept.
fn own(tx: &mut Tx) -> Result<Vec<Doc>> {
    Ok(tx.query(OWN, &Query::new().limit(MAX_OWN * 2))?.items)
}

/// An id like `id` that neither a preset nor one of these has.
fn free_id(id: &str, taken: &[String]) -> String {
    let stem: String = id.chars().take(36).collect();
    (2..).map(|n| format!("{stem}-{n}")).find(|c| !taken.contains(c)).expect("some number is free")
}
const MAX_BYTES: usize = 48_000;
const SHAPES: [&str; 5] = ["circle", "ellipse", "rect", "path", "text"];
const PROPS: [&str; 7] = ["x", "y", "rotate", "scale", "scaleY", "opacity", "orbit"];
const WAVES: [&str; 4] = ["sine", "loop", "step", "blink"];
const NUMBERS: [&str; 14] = ["x", "y", "r", "rx", "ry", "w", "h", "radius", "width", "opacity", "glow", "rotate", "scale", "follow"];

fn colour(v: &str) -> bool {
    v.strip_prefix('#').is_some_and(|h| [3, 4, 6, 8].contains(&h.len()) && h.chars().all(|c| c.is_ascii_hexdigit()))
}
fn paint(v: &Value, keys: &[String]) -> bool {
    let one = |v: &Value| v.as_str().is_some_and(|s| colour(s) || s.strip_prefix('$').is_some_and(|k| keys.iter().any(|x| x == k)));
    one(v) || v.as_object().is_some_and(|o| o.len() == 1 && ["radial", "linear"].iter().any(|k| o.get(*k).and_then(|s| s.as_array()).is_some_and(|s| (2..=6).contains(&s.len()) && s.iter().all(one))))
}
fn number(v: &Value) -> bool {
    v.as_f64().is_some_and(|n| n.is_finite() && n.abs() <= 1000.0)
}

/// What is wrong with the fields a layer (or a state's change to it) names, if anything.
fn layer_problem(l: &Map<String, Value>, keys: &[String]) -> Option<String> {
    for (k, v) in l {
        let ok = match k.as_str() {
            "shape" => v.as_str().is_some_and(|s| SHAPES.contains(&s)),
            k if NUMBERS.contains(&k) => number(v),
            "size" => number(v),
            "fill" | "stroke" => paint(v, keys),
            "d" => v.as_str().is_some_and(|d| d.len() <= 2000 && d.chars().all(|c| "MmLlHhVvCcSsQqTtAaZz0123456789 ,.-+eE".contains(c))),
            "text" => v.as_str().is_some_and(|t| t.chars().count() <= 8),
            "only" | "except" => v.as_array().is_some_and(|a| a.len() <= 10 && a.iter().all(|s| s.as_str().is_some_and(|s| STATES.contains(&s)))),
            "motion" => v.as_array().is_some_and(|a| a.len() <= 6 && a.iter().all(|m| m.as_object().is_some_and(|m| {
                m.get("prop").and_then(|p| p.as_str()).is_some_and(|p| PROPS.contains(&p))
                    && m.iter().all(|(k, v)| match k.as_str() { "prop" => true, "wave" => v.as_str().is_some_and(|w| WAVES.contains(&w)), "by" | "period" | "phase" => number(v), _ => false })
            }))),
            "repeat" => v.as_object().is_some_and(|r| {
                r.get("count").and_then(|c| c.as_u64()).is_some_and(|c| (1..=60).contains(&c))
                    && r.iter().all(|(k, v)| match k.as_str() { "count" => true, "orbit" | "step" => v.as_object().is_some_and(|o| o.iter().all(|(k, v)| ["x", "y", "r", "ry"].contains(&k.as_str()) && number(v))), _ => false })
            }),
            "when" => false,
            _ => false,
        };
        if !ok {
            return Some(format!("\"{k}\" is not allowed or not in the right form"));
        }
    }
    None
}

const STATES: [&str; 10] = ["idle", "listening", "thinking", "working", "writing", "speaking", "waiting", "success", "failed", "asleep"];

/// Check a pack; answers it as it may be kept, or what is wrong with it.
pub fn check(pack: &Value) -> std::result::Result<Value, String> {
    let Some(p) = pack.as_object() else { return Err("a pack is one JSON object".into()) };
    if pack.to_string().len() > MAX_BYTES {
        return Err("a pack is at most 48 KB".into());
    }
    if let Some(k) = p.keys().find(|k| !["format", "id", "name", "options", "background", "layers"].contains(&k.as_str())) {
        return Err(format!("\"{k}\" is not part of a pack"));
    }
    if pack["format"] != 1 {
        return Err("\"format\" must be 1".into());
    }
    let id = pack["id"].as_str().unwrap_or("");
    if !(2..=40).contains(&id.len()) || !id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
        return Err("\"id\" is 2 to 40 lower case letters, digits or hyphens".into());
    }
    if !pack["name"].as_str().is_some_and(|n| !n.trim().is_empty() && n.chars().count() <= 60) {
        return Err("\"name\" is 1 to 60 characters".into());
    }
    let mut keys = vec![];
    if let Some(options) = p.get("options") {
        let Some(list) = options.as_array().filter(|l| l.len() <= 6) else { return Err("\"options\" is a list of at most 6".into()) };
        for o in list {
            let key = o["key"].as_str().unwrap_or("");
            let choices = o["choices"].as_array();
            let fine = (1..=20).contains(&key.len()) && key.chars().all(|c| c.is_ascii_alphanumeric())
                && o["label"].as_str().is_none_or(|l| l.chars().count() <= 40)
                && choices.is_some_and(|c| (1..=12).contains(&c.len()) && c.iter().all(|v| v.as_str().is_some_and(colour)))
                && o.as_object().is_some_and(|o| o.keys().all(|k| ["key", "label", "choices"].contains(&k.as_str())));
            if !fine {
                return Err("an option is {key, label, choices: [colours]}".into());
            }
            keys.push(key.to_string());
        }
    }
    if p.get("background").is_some_and(|b| !paint(b, &keys)) {
        return Err("\"background\" is a colour, \"$option\" or a gradient".into());
    }
    let Some(layers) = pack["layers"].as_array().filter(|l| (1..=120).contains(&l.len())) else { return Err("\"layers\" is a list of 1 to 120".into()) };
    let mut drawn = 0;
    for (n, l) in layers.iter().enumerate() {
        let Some(mut layer) = l.as_object().cloned() else { return Err(format!("layer {n} is not an object")) };
        let when = layer.remove("when");
        if !layer.contains_key("shape") {
            return Err(format!("layer {n} needs a \"shape\""));
        }
        if let Some(problem) = layer_problem(&layer, &keys) {
            return Err(format!("layer {n}: {problem}"));
        }
        if let Some(when) = when {
            let Some(w) = when.as_object() else { return Err(format!("layer {n}: \"when\" maps a state to changed fields")) };
            for (state, change) in w {
                let Some(change) = change.as_object().filter(|_| STATES.contains(&state.as_str())) else { return Err(format!("layer {n}: \"when\" maps a state to changed fields")) };
                if let Some(problem) = layer_problem(change, &keys) {
                    return Err(format!("layer {n}, when {state}: {problem}"));
                }
            }
        }
        // the most copies any state of the layer draws
        let copies = std::iter::once(l).chain(l["when"].as_object().into_iter().flat_map(|w| w.values())).filter_map(|v| v["repeat"]["count"].as_u64()).max().unwrap_or(1);
        drawn += copies;
    }
    if drawn > 400 {
        return Err("a pack draws at most 400 shapes".into());
    }
    Ok(pack.clone())
}

impl Plugin for AvatarScene {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({
            "id": "@nuah/avatar-scene", "version": "0.2.0", "name": "Avatar generator: scene packs", "namespaces": ["avatarscene"],
            "description": "Avatar generators written as data, which a person can ask any agent to write; some come with it, and each person adds their own",
            "requires": {"extension_points": ["avatars.generator@^1"]},
            "provides": [{"extension_point": "avatars.generator", "data": {}}],
            "browser": {"avatars.generator": "index.js"},
            "data": {"schema": {"version": 2, "collections": {"avatarscene.own": {"type": "object", "per_subject": true, "renamed_from": ["avatarscene.packs"], "required": ["pack"],
                "properties": {"pack": {"type": "object"}, "at": {"type": "integer"}, "by": {"removed": true}}}}}},
            "permissions": {
                "avatarscene.use": {"description": "Use scene packs", "default": ["admin", "member"]},
                "avatarscene.keep": {"description": "Add scene packs of your own", "default": ["admin", "member"]}},
            "operations": {
                "avatarscene.list": {"kind": "query", "permission": "avatarscene.use", "description": "The packs everyone has, your own, and when you added each of yours"},
                "avatarscene.check": {"kind": "query", "permission": "avatarscene.use", "description": "Say whether a scene pack could be kept, and what is wrong with it if not",
                    "input": {"type": "object", "required": ["pack"], "properties": {"pack": {"type": "object"}}, "additionalProperties": false}},
                "avatarscene.install": {"kind": "command", "permission": "avatarscene.keep", "description": "Add a scene pack of your own, or replace yours with its id",
                    "input": {"type": "object", "required": ["pack"], "properties": {"pack": {"type": "object"}}, "additionalProperties": false},
                    "reasons": {"avatarscene.bad_pack": "The pack is not in the right form", "avatarscene.too_many": "At most 10 packs of your own"}},
                "avatarscene.remove": {"kind": "command", "permission": "avatarscene.keep", "description": "Delete one of your own packs", "input": {"type": "object", "required": ["id"], "properties": {"id": {"type": "string", "maxLength": 40}}, "additionalProperties": false}}
            }
        }))
        .expect("the scene pack manifest")
    }
    fn browser_files(&self) -> &'static [(&'static str, &'static [u8])] {
        &[("index.js", include_bytes!("../browser/index.js")), ("example.json", include_bytes!("../browser/example.json"))]
    }
    fn bind(&self, b: &mut Bindings) {
        b.op("avatarscene.list", |tx, _| {
            let kept = own(tx)?;
            // when each of a person's own was first added, by its id; the packs themselves stay as they were written
            let added: Map<String, Value> = kept.iter().filter_map(|d| Some((d.body["pack"]["id"].as_str()?.to_string(), d.body["at"].clone()))).collect();
            let mut packs: Vec<Value> = kept.iter().map(|d| d.body["pack"].clone()).collect();
            packs.sort_by_key(|p| p["name"].as_str().unwrap_or("").to_string());
            Ok(json!({"presets": presets(), "packs": packs, "added": added, "limit": MAX_OWN}))
        });
        b.op("avatarscene.check", |_tx, i| Ok(match check(&i["pack"]) {
            Ok(_) => json!({"ok": true}),
            Err(problem) => json!({"ok": false, "problem": problem}),
        }));
        b.op("avatarscene.install", |tx, i| {
            let mut pack = check(&i["pack"]).map_err(|problem| Error::invalid("pack", &problem).with_reason("avatarscene.bad_pack"))?;
            let mut id = pack["id"].as_str().unwrap_or("").to_string();
            let kept = own(tx)?;
            let preset: Vec<String> = presets().iter().filter_map(|p| p["id"].as_str().map(String::from)).collect();
            // a preset's id stays the preset's: a person's pack gets one of its own
            if preset.contains(&id) {
                let taken: Vec<String> = kept.iter().filter_map(|d| d.body["pack"]["id"].as_str().map(String::from)).chain(preset).collect();
                id = free_id(&id, &taken);
                pack["id"] = json!(id);
            }
            let old = kept.iter().find(|d| d.body["pack"]["id"] == id.as_str());
            if old.is_none() && kept.len() >= MAX_OWN {
                return Err(Error::invalid("pack", "you have 10 packs of your own already").with_reason("avatarscene.too_many"));
            }
            let key = old.map_or_else(|| tx.new_id(), |d| d.id.clone());
            let at = old.and_then(|d| d.body["at"].as_i64()).unwrap_or_else(|| tx.now() as i64);
            tx.put(OWN, &key, json!({"pack": pack, "at": at}), Expect::Any)?;
            Ok(json!({"id": id}))
        });
        b.op("avatarscene.remove", |tx, i| {
            let found = own(tx)?.into_iter().find(|d| d.body["pack"]["id"] == i["id"]);
            Ok(json!({"removed": match found { Some(d) => tx.delete(OWN, &d.id)?, None => false }}))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn example() -> Value {
        serde_json::from_str(include_str!("../browser/example.json")).expect("the example is JSON")
    }
    #[test]
    fn the_example_pack_is_accepted() {
        check(&example()).unwrap();
    }
    #[test]
    fn every_preset_is_a_pack_that_would_be_accepted_with_an_id_of_its_own() {
        let mut ids: Vec<String> = presets().iter().map(|p| { check(p).unwrap_or_else(|e| panic!("{}: {e}", p["id"])); p["id"].as_str().unwrap().to_string() }).collect();
        let all = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), all);
    }
    #[test]
    fn what_a_pack_may_not_hold_is_refused_with_the_reason() {
        let bad = |change: &dyn Fn(&mut Value)| {
            let mut p = example();
            change(&mut p);
            check(&p).unwrap_err()
        };
        assert!(bad(&|p| p["script"] = json!("alert(1)")).contains("script"));
        assert!(bad(&|p| p["layers"][0]["onclick"] = json!("x")).contains("onclick"));
        assert!(bad(&|p| p["layers"][0]["fill"] = json!("url(https://example.com/x.png)")).contains("fill"));
        assert!(bad(&|p| p["layers"][0]["fill"] = json!("$missing")).contains("fill"));
        assert!(bad(&|p| p["layers"][1]["when"]["thinking"]["href"] = json!("x")).contains("href"));
        assert!(bad(&|p| p["layers"][1]["repeat"]["count"] = json!(61)).contains("repeat"));
        assert!(bad(&|p| p["layers"][0]["x"] = json!(1e9)).contains("x"));
        assert!(bad(&|p| p["id"] = json!("../x")).contains("id"));
        assert!(bad(&|p| p["layers"] = json!(vec![json!({"shape": "circle", "repeat": {"count": 60}}); 8])).contains("400"));
    }
}
