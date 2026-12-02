// SPDX-License-Identifier: Apache-2.0
//! The customizer: what a person may change about how a product looks, and where that choice is kept.
//! A theme preset (a data plugin, `presets.json`) is a full token set; a person's overrides are sparse.
//! The Core only validates and stores them; the Face derives every shade and shadow (ADR 0028).

use nuah_kernel::*;
use serde_json::{json, Map, Value};

fn manifest(v: Value) -> Manifest {
    serde_json::from_value(v).expect("a valid manifest")
}

fn lbl(en: &str, ar: &str) -> Value {
    json!({"en": en, "ar": ar})
}

fn choices(list: &[(&str, &str, &str)]) -> Value {
    Value::Array(list.iter().map(|(v, en, ar)| json!({"value": v, "label": lbl(en, ar)})).collect())
}

pub const OVERRIDES: &str = "appearance.overrides";

enum Kind {
    Num(f64, f64),
    NumAuto(f64, f64),
    Choice(&'static [&'static str]),
    Color,
    Bool,
}

struct Tok {
    key: String,
    group: &'static str,
    kind: Kind,
    per_scheme: bool,
    basic: bool,
    /// A preset may leave it out (it then gets the first choice); the look options added with Ventablack are such tokens.
    optional: bool,
    en: String,
    ar: String,
}

const MATERIALS: &[&str] = &["flat", "hairline", "clay", "glass", "elite", "brutal", "terminal"];
const FONTS: &[&str] = &["ui", "system", "dm", "manrope", "grotesk", "plex", "mono", "serif", "round"];
const TEXTURES: &[&str] = &["none", "grain", "dots", "grid", "orbit", "voxels", "dust", "aurora"];
/// The five bright colours of a look (ADR 0201), drawn deeper in the light scheme.
const BRIGHTS: &[&str] = &["arcade", "aurora", "ember", "lime"];
const GLASSES: &[&str] = &["quiet", "frosted", "liquid"];
const MOTIONS: &[&str] = &["off", "calm", "lively"];
const RIMS: &[&str] = &["off", "slow", "lively"];
const ICON_SETS: &[&str] = &["line", "pixel"];
const HEADFACES: &[&str] = &["clean", "pixel"];
const CASES: &[&str] = &["none", "uppercase"];
/// How the product's regions sit: `panels` are separate floating panels; `workspace` is one raised surface over a recessed plane that the
/// sidebar and header belong to (no floating cards); `flush` regions touch each other and the window edges, divided by hairlines (shadcn's own sidebar).
const LAYOUTS: &[&str] = &["panels", "workspace", "flush"];

pub const COLOUR_KEYS: [&str; 11] = ["bg", "side", "surface", "sunk", "text", "muted", "line", "primary", "accent", "warn", "ok"];
pub const SIG_KEYS: [&str; 18] = [
    "orbit", "glyph", "ids", "crop", "ruler", "keys", "prompt", "r_tier", "r_rail", "r_due", "r_mono", "r_hier", "r_harmony", "r_fill", "r_hover", "r_tint", "r_icons", "r_tabs",
];

fn tok(key: &str, group: &'static str, kind: Kind, en: &str, ar: &str) -> Tok {
    Tok { key: key.into(), group, kind, per_scheme: false, basic: false, optional: false, en: en.into(), ar: ar.into() }
}

/// Every token a person may override, in the order the settings panel shows them.
fn tokens() -> Vec<Tok> {
    let mut v = vec![];
    for (k, en, ar, basic) in [
        ("primary", "Primary", "الأساسي", true), ("accent", "Accent", "التمييز", true), ("bg", "Background", "الخلفية", true), ("text", "Ink", "الحبر", true),
        ("side", "Sidebar", "الشريط الجانبي", false), ("surface", "Surface", "السطح", false), ("sunk", "Sunken", "الغائر", false), ("muted", "Muted text", "نص خافت", false),
        ("line", "Lines", "الخطوط", false), ("warn", "Warning", "تحذير", false), ("ok", "Success", "نجاح", false),
    ] {
        let mut t = tok(k, "colour", Kind::Color, en, ar);
        t.per_scheme = true;
        t.basic = basic;
        v.push(t);
    }
    v.push(tok("material", "shape", Kind::Choice(MATERIALS), "Material", "الخامة"));
    v.push(tok("layout", "shape", Kind::Choice(LAYOUTS), "Layout (separate panels, one raised workspace, or flush regions with hairlines)", "التخطيط (لوحات منفصلة أو مساحة عمل مرتفعة أو مناطق متلاصقة بخطوط رفيعة)"));
    v.push(tok("r", "shape", Kind::Num(0.0, 40.0), "Surface radius", "تدوير الأسطح"));
    v.push(tok("rcard", "shape", Kind::NumAuto(0.0, 40.0), "Card radius", "تدوير البطاقات"));
    v.push(tok("rbtn", "shape", Kind::Num(0.0, 40.0), "Control radius (40 = pill)", "تدوير الأزرار (40 = حبة)"));
    v.push(tok("rchip", "shape", Kind::NumAuto(0.0, 40.0), "Chip radius", "تدوير الشارات"));
    v.push(tok("bw", "shape", Kind::Num(0.0, 4.0), "Border width", "سماكة الإطار"));
    v.push(tok("depth", "depth", Kind::Num(0.0, 100.0), "Shadow depth", "عمق الظل"));
    v.push(tok("blur", "depth", Kind::Num(0.0, 30.0), "Glass blur", "ضبابية الزجاج"));
    v.push(tok("alpha", "depth", Kind::Num(30.0, 100.0), "Glass opacity", "شفافية الزجاج"));
    v.push(tok("dpct", "space", Kind::Num(70.0, 130.0), "Density (%)", "الكثافة (٪)"));
    v.push(tok("gap", "space", Kind::Num(0.0, 28.0), "Section gap", "المسافة بين الأقسام"));
    v.push(tok("frame", "space", Kind::Num(0.0, 32.0), "Frame", "الهامش الخارجي"));
    v.push(tok("fs", "space", Kind::Num(12.0, 17.0), "Text size", "حجم النص"));
    v.push(tok("font", "type", Kind::Choice(FONTS), "Body font", "خط النص"));
    v.push(tok("head", "type", Kind::Choice(FONTS), "Heading font", "خط العناوين"));
    v.push(tok("hw", "type", Kind::Num(400.0, 800.0), "Heading weight", "وزن العناوين"));
    v.push(tok("tt", "type", Kind::Choice(CASES), "Label case", "حالة التسميات"));
    v.push(tok("texture", "texture", Kind::Choice(TEXTURES), "Backdrop", "الخلفية الزخرفية"));
    for (k, en, ar, list) in [
        ("bright", "Bright colours", "الألوان الزاهية", BRIGHTS), ("glass", "Glass", "الزجاج", GLASSES), ("motion", "Movement", "الحركة", MOTIONS),
        ("rim", "Light sweeping round glass borders", "ضوء يدور حول حواف الزجاج", RIMS), ("icons", "Icons", "الأيقونات", ICON_SETS), ("headface", "Headings", "العناوين", HEADFACES),
    ] {
        let mut t = tok(k, "look", Kind::Choice(list), en, ar);
        t.optional = true;
        t.basic = true;
        v.push(t);
    }
    for (k, en, ar) in [
        ("orbit", "Orbit ring: subtask progress on avatars", "حلقة المدار: تقدم المهام الفرعية"), ("glyph", "Shape glyphs for status and priority", "رموز الحالة والأولوية"),
        ("ids", "Mono IDs like MDR-012", "معرّفات أحادية المسافة"), ("crop", "Crop marks on the selected card", "علامات القص على البطاقة المحددة"),
        ("ruler", "Ruler ticks on column heads", "علامات المسطرة"), ("keys", "Key caps for shortcuts", "أزرار الاختصارات"), ("prompt", "Prompt mark before titles", "علامة الأمر قبل العناوين"),
        ("r_tier", "Three glass tiers", "ثلاث طبقات زجاجية"), ("r_rail", "Accent rail on the selected card", "شريط التمييز على البطاقة المحددة"),
        ("r_due", "Relative due dates", "مواعيد نسبية"), ("r_mono", "Mono numerals", "أرقام أحادية المسافة"), ("r_hier", "Stronger type hierarchy", "تسلسل خطوط أقوى"),
        ("r_harmony", "Status colours matched to the accent", "ألوان الحالة متناسقة مع التمييز"), ("r_fill", "Full-height columns and add slot", "أعمدة كاملة الارتفاع"),
        ("r_hover", "Quick actions on hover", "إجراءات سريعة عند التمرير"), ("r_tint", "Neutrals tinted toward the accent", "محايدات بصبغة التمييز"),
        ("r_icons", "Icon-rail sidebar", "شريط جانبي بالأيقونات"), ("r_tabs", "Tabbed task pane", "لوحة مهمة بتبويبات"),
    ] {
        v.push(tok(&format!("sig.{k}"), "signature", Kind::Bool, en, ar));
    }
    v
}

fn is_hex(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// One value, checked against its token and made canonical.
fn check(t: &Tok, key: &str, v: &Value) -> Result<Value> {
    let bad = |why: &str| Err(Error::invalid(key, why));
    match &t.kind {
        Kind::Color => match v.as_str() {
            Some(s) if is_hex(s) => Ok(json!(s.to_ascii_lowercase())),
            _ => bad("must be a colour like #1a2b3c"),
        },
        Kind::Num(lo, hi) => match v.as_f64() {
            Some(n) if n >= *lo && n <= *hi => Ok(v.clone()),
            _ => bad(&format!("must be a number from {lo} to {hi}")),
        },
        Kind::NumAuto(lo, hi) => match v {
            Value::String(s) if s == "auto" => Ok(v.clone()),
            _ => match v.as_f64() {
                Some(n) if n >= *lo && n <= *hi => Ok(v.clone()),
                _ => bad(&format!("must be \"auto\" or a number from {lo} to {hi}")),
            },
        },
        Kind::Choice(list) => match v.as_str() {
            Some(s) if list.contains(&s) => Ok(v.clone()),
            _ => bad(&format!("must be one of: {}", list.join(", "))),
        },
        Kind::Bool => match v {
            Value::Bool(_) => Ok(v.clone()),
            Value::Number(n) if n.as_i64() == Some(0) || n.as_i64() == Some(1) => Ok(json!(n.as_i64() == Some(1))),
            _ => bad("must be true or false"),
        },
    }
}

/// Resolve `dark:accent` to the token `accent` (colours only) or a plain key to its token.
fn find<'a>(all: &'a [Tok], key: &str) -> Option<&'a Tok> {
    let (scheme, base) = match key.split_once(':') {
        Some((s @ ("light" | "dark"), b)) => (Some(s), b),
        _ => (None, key),
    };
    let t = all.iter().find(|t| t.key == base)?;
    if scheme.is_some() != t.per_scheme {
        return None;
    }
    Some(t)
}

/// Validate a person's overrides. Unknown keys are refused; a `null` value is not stored (it clears).
pub fn validate_overrides(input: &Value) -> Result<Map<String, Value>> {
    let all = tokens();
    let obj = input.as_object().ok_or_else(|| Error::invalid("overrides", "must be an object"))?;
    let mut out = Map::new();
    for (k, v) in obj {
        if v.is_null() {
            continue;
        }
        let Some(t) = find(&all, k) else { return Err(Error::invalid(k, "is not a theme token")) };
        out.insert(k.clone(), check(t, k, v)?);
    }
    Ok(out)
}

/// The stored overrides that still pass; one that no longer does (the schema changed) is dropped, the rest stay.
pub fn keep_valid(stored: &Value) -> Map<String, Value> {
    stored.as_object().map(|o| o.iter().filter_map(|(k, v)| validate_overrides(&json!({ k: v })).ok()).flatten().collect()).unwrap_or_default()
}

fn em(s: &str) -> bool {
    s == "0" || s.strip_suffix("em").is_some_and(|n| n.parse::<f64>().is_ok_and(f64::is_finite))
}

/// A theme preset must be complete: every colour, every token, every signature flag.
pub fn validate_preset(theme: &Value) -> Result<()> {
    let bad = |f: &str, why: &str| Err(Error::invalid(f, why));
    if theme["schema"] != "theme/1" {
        return bad("schema", "must be theme/1");
    }
    if !matches!(theme["scheme"].as_str(), Some("auto" | "light" | "dark")) {
        return bad("scheme", "must be auto, light or dark");
    }
    for scheme in ["light", "dark"] {
        for k in COLOUR_KEYS {
            if !theme[scheme][k].as_str().is_some_and(is_hex) {
                return bad(&format!("{scheme}.{k}"), "must be a colour like #1a2b3c");
            }
        }
        let sh = theme[scheme]["sh"].as_str().unwrap_or("");
        if sh.split(',').count() != 3 || !sh.split(',').all(|n| n.parse::<u8>().is_ok()) {
            return bad(&format!("{scheme}.sh"), "must be r,g,b");
        }
    }
    let all = tokens();
    for t in all.iter().filter(|t| !t.per_scheme && t.key != "dpct" && !t.key.starts_with("sig.")) {
        let v = &theme["tokens"][&t.key];
        if v.is_null() && t.optional {
            continue;
        }
        if v.is_null() {
            return bad(&format!("tokens.{}", t.key), "is missing");
        }
        check(t, &format!("tokens.{}", t.key), v)?;
    }
    if !theme["tokens"]["d"].as_f64().is_some_and(|d| (0.6..=1.4).contains(&d)) {
        return bad("tokens.d", "must be a number from 0.6 to 1.4");
    }
    if !matches!(theme["tokens"]["bcol"].as_str(), Some("line" | "text" | "soft")) {
        return bad("tokens.bcol", "must be line, text or soft");
    }
    for k in ["hls", "ls"] {
        if !theme["tokens"][k].as_str().is_some_and(em) {
            return bad(&format!("tokens.{k}"), "must be 0 or a length in em, like .06em");
        }
    }
    for k in SIG_KEYS {
        if !theme["sig"][k].is_boolean() {
            return bad(&format!("sig.{k}"), "must be true or false");
        }
    }
    Ok(())
}

fn schema_items() -> Value {
    let items: Vec<Value> = tokens()
        .iter()
        .map(|t| {
            let mut it = json!({"key": t.key, "group": t.group, "per_scheme": t.per_scheme, "basic": t.basic, "label": {"en": t.en, "ar": t.ar}});
            match &t.kind {
                Kind::Color => it["type"] = json!("color"),
                Kind::Num(lo, hi) => {
                    it["type"] = json!("number");
                    it["min"] = json!(lo);
                    it["max"] = json!(hi);
                }
                Kind::NumAuto(lo, hi) => {
                    it["type"] = json!("number_or_auto");
                    it["min"] = json!(lo);
                    it["max"] = json!(hi);
                }
                Kind::Choice(c) => {
                    it["type"] = json!("choice");
                    it["choices"] = json!(c);
                }
                Kind::Bool => it["type"] = json!("bool"),
            }
            it
        })
        .collect();
    json!({
        "version": "theme/1",
        "groups": [
            {"id": "colour", "label": {"en": "Colour", "ar": "الألوان"}}, {"id": "shape", "label": {"en": "Material and shape", "ar": "الخامة والشكل"}},
            {"id": "depth", "label": {"en": "Depth", "ar": "العمق"}}, {"id": "space", "label": {"en": "Space", "ar": "المساحات"}},
            {"id": "type", "label": {"en": "Type", "ar": "الخطوط"}}, {"id": "texture", "label": {"en": "Texture", "ar": "الملمس"}},
            {"id": "look", "label": {"en": "Design options", "ar": "خيارات التصميم"}},
            {"id": "signature", "label": {"en": "Signature elements and ideas", "ar": "العناصر المميزة"}}
        ],
        "items": items
    })
}

pub struct Appearance;
impl Plugin for Appearance {
    fn manifest(&self) -> Manifest {
        manifest(json!({
            "id": "@nuah/appearance", "version": "0.1.0", "name": "Appearance", "namespaces": ["appearance"],
            "description": "The customizer: a person's own changes to a theme preset, checked against the token schema (ADR 0028)",
            "requires": {"capabilities": ["emit"]},
            "settings_schema": {"type": "object", "additionalProperties": false, "properties": {"default_theme": {"type": "string", "description": "The theme preset a person has until they choose one (its id without @nuah/theme-)"}}},
            "provides": [{"extension_point": "prefs.item", "optional": true}],
            "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/appearance.json")).expect("the schema file is JSON")},
            "events": {"appearance.changed": {}},
            "operations": {
                "appearance.schema": {"kind": "query", "description": "Every token a person may change, with its range or choices", "output": {"type":"object","required":["items"]}},
                "appearance.get": {"kind": "query", "description": "Your overrides of the theme preset", "output": {"type":"object","required":["overrides"]}},
                "appearance.save": {"kind": "command", "description": "Replace your overrides; every value is checked, nothing unknown is kept",
                    "input": {"type":"object","required":["overrides"],"properties":{"overrides":{"type":"object","maxProperties":120}},"additionalProperties":false},
                    "output": {"type":"object","required":["overrides"]}},
                "appearance.reset": {"kind": "command", "description": "Drop all your overrides and return to the preset", "output": {"type":"object","required":["overrides"]}}
            }
        }))
    }
    fn bind(&self, b: &mut Bindings) {
        // The choices a person makes in the preferences window (when `prefs` is on): which preset, light or dark, how dense.
        b.provide("prefs.item", |tx, _i| {
            let start = tx.settings()["default_theme"].as_str().filter(|t| !t.is_empty()).unwrap_or("shadcn").to_string();
            Ok(json!({"items": [
                json!({"key": "theme", "group": "appearance", "type": "string", "default": start, "label": lbl("Theme", "السمة")}),
                json!({"key": "scheme", "group": "appearance", "type": "choice", "default": "auto", "label": lbl("Mode", "الوضع"), "choices": choices(&[("auto", "Follow the device", "حسب الجهاز"), ("light", "Light", "فاتح"), ("dark", "Dark", "داكن")])}),
                json!({"key": "density", "group": "appearance", "type": "choice", "default": "comfortable", "label": lbl("Density", "الكثافة"), "choices": choices(&[("comfortable", "Comfortable", "مريح"), ("compact", "Compact", "مضغوط")])}),
            ]}))
        });
        b.op("appearance.schema", |_tx, _| Ok(schema_items()));
        b.op("appearance.get", |tx, _| {
            let me = tx.who().subject.clone();
            let body = tx.get(OVERRIDES, &me)?.map(|d| d.body).unwrap_or(json!({}));
            // a stored token that no longer validates (the schema changed) is dropped on read
            let kept = keep_valid(&body["overrides"]);
            Ok(json!({"overrides": kept}))
        });
        b.op("appearance.save", |tx, i| {
            let me = tx.who().subject.clone();
            let kept = validate_overrides(&i["overrides"])?;
            let cur = tx.get(OVERRIDES, &me)?;
            tx.put(OVERRIDES, &me, json!({"overrides": kept}), cur.map(|d| Expect::Rev(d.rev)).unwrap_or(Expect::Absent))?;
            let out = json!({"overrides": kept});
            tx.emit("appearance.changed", Audience::subject(&me), out.clone())?;
            Ok(out)
        });
        b.op("appearance.reset", |tx, _| {
            let me = tx.who().subject.clone();
            let cur = tx.get(OVERRIDES, &me)?;
            tx.put(OVERRIDES, &me, json!({"overrides": {}}), cur.map(|d| Expect::Rev(d.rev)).unwrap_or(Expect::Absent))?;
            let out = json!({"overrides": {}});
            tx.emit("appearance.changed", Audience::subject(&me), out.clone())?;
            Ok(out)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_is_complete_and_valid() {
        let all: Vec<Value> = serde_json::from_str(include_str!("../presets.json")).unwrap();
        assert!(all.len() >= 9);
        assert_eq!(all[0]["id"], "shadcn", "the default preset comes first");
        for p in &all {
            validate_preset(&p["theme"]).unwrap_or_else(|e| panic!("{}: {e:?}", p["id"]));
        }
    }

    #[test]
    fn overrides_are_checked() {
        let ok = validate_overrides(&json!({"r": 5, "rcard": "auto", "dark:accent": "#D9D9D9", "sig.r_rail": 1, "material": "glass", "layout": "flush", "gap": null})).unwrap();
        assert_eq!(ok["dark:accent"], "#d9d9d9");
        assert_eq!(ok["sig.r_rail"], true);
        assert!(!ok.contains_key("gap"), "null clears");
        for bad in [
            json!({"r": 41}), json!({"r": "5"}), json!({"nope": 1}), json!({"accent": "#fff"}), json!({"dark:r": 3}), json!({"dark:accent": "red"}),
            json!({"material": "neon"}), json!({"font": "Comic Sans"}), json!({"sig.orbit": "yes"}), json!({"rcard": "big"}), json!("x"),
        ] {
            assert!(validate_overrides(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn one_stale_token_does_not_take_the_others_with_it() {
        let kept = keep_valid(&json!({"r": 5, "removed_token": 1, "material": "glass", "dark:r": 3}));
        assert_eq!(kept.len(), 2);
        assert!(kept.contains_key("r") && kept.contains_key("material"));
        assert!(!em("infem") && !em("NaNem") && em("0.5em") && em("0"));
    }

    #[test]
    fn ventablack_is_black_by_night_and_marble_white_by_day() {
        let all: Vec<Value> = serde_json::from_str(include_str!("../presets.json")).unwrap();
        let v = all.iter().find(|p| p["id"] == "ventablack").expect("the Ventablack preset ships");
        let t = &v["theme"];
        validate_preset(t).unwrap();
        assert_eq!(t["dark"]["bg"], "#000000", "AMOLED: pure black");
        assert_eq!(t["light"]["bg"], "#ffffff", "Marble white: pure white");
        assert_ne!(t["dark"]["text"], "#ffffff", "no pure white text on black");
        assert_eq!(t["scheme"], "auto", "follows the device");
        for (k, want) in [("texture", "aurora"), ("bright", "aurora"), ("glass", "frosted"), ("motion", "off"), ("rim", "slow"), ("icons", "pixel"), ("headface", "clean")] {
            assert_eq!(t["tokens"][k], want, "{k}");
        }
    }

    #[test]
    fn the_look_options_are_checked_and_old_presets_do_not_need_them() {
        let ok = validate_overrides(&json!({"texture": "voxels", "bright": "ember", "glass": "liquid", "motion": "lively", "rim": "off", "icons": "line", "headface": "pixel"})).unwrap();
        assert_eq!(ok.len(), 7);
        for bad in [json!({"texture": "lava"}), json!({"bright": "pink"}), json!({"glass": "wet"}), json!({"motion": "wild"}), json!({"rim": "fast"}), json!({"icons": "emoji"}), json!({"headface": "comic"}), json!({"dark:motion": "off"})] {
            assert!(validate_overrides(&bad).is_err(), "{bad}");
        }
        let all: Vec<Value> = serde_json::from_str(include_str!("../presets.json")).unwrap();
        let mut old = all[0]["theme"].clone();
        for k in ["bright", "glass", "motion", "rim", "icons", "headface"] {
            assert!(old["tokens"].get(k).is_none() || old["tokens"].as_object_mut().unwrap().remove(k).is_some());
        }
        validate_preset(&old).unwrap();
    }

    #[test]
    fn colours_need_a_scheme_and_other_tokens_must_not_have_one() {
        assert!(validate_overrides(&json!({"accent": "#aabbcc"})).is_err());
        assert!(validate_overrides(&json!({"light:accent": "#aabbcc", "dark:bg": "#000000"})).is_ok());
    }
}

// ---- themes ----------------------------------------------------------------------------------------

/// A theme preset: a data plugin holding a full token set (`theme/1`); it needs the `appearance` plugin, which reads it.
pub struct Theme(pub String, pub String, pub String, pub Value);
impl Plugin for Theme {
    fn manifest(&self) -> Manifest {
        manifest(json!({"id": &self.0, "version": "0.3.0", "name": &self.1, "runtime": "data", "requires": {"plugins": ["@nuah/appearance"]}, "theme": &self.3, "description": &self.2}))
    }
}

/// The presets that ship with the plugin. The first is the default.
pub fn themes() -> Vec<Theme> {
    let all: Vec<Value> = serde_json::from_str(include_str!("../presets.json")).expect("presets.json is valid");
    all.into_iter()
        .map(|p| Theme(format!("@nuah/theme-{}", p["id"].as_str().unwrap_or("")), p["name"].as_str().unwrap_or("").to_string(), p["tagline"].as_str().unwrap_or("").to_string(), p["theme"].clone()))
        .collect()
}

/// Plugin ids of the presets, for profiles.
pub fn theme_ids() -> Vec<String> {
    themes().into_iter().map(|t| t.0).collect()
}

