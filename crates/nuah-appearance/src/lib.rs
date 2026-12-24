// SPDX-License-Identifier: Apache-2.0
//! The customizer: what a person may change about how a product looks, and where that choice is kept.
//! A theme preset (a data plugin, `presets.json`) is a full token set; a person's overrides are sparse.
//! The Core only validates and stores them; the Face derives every shade and shadow (ADR 0028).

use nuah_kernel::*;
use serde_json::{json, Map, Value};

mod look;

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

/// The light or dark choice: value, English, Arabic.
const SCHEMES: [(&str, &str, &str); 3] = [("auto", "Follow the device", "حسب الجهاز"), ("light", "Light", "فاتح"), ("dark", "Dark", "داكن")];

/// The groups of the Appearance page.
const GROUPS: [(&str, &str, &str); 7] = [
    ("colour", "Colour", "الألوان"), ("shape", "Material and shape", "الخامة والشكل"), ("depth", "Depth", "العمق"), ("space", "Space", "المساحات"),
    ("type", "Type", "الخطوط"), ("texture", "Texture", "الملمس"), ("look", "Design options", "خيارات التصميم"),
];
/// What people need to read by: never locked, whatever group it is listed in and whoever offers it.
const FREE: [&str; 4] = ["fs", "motion", "contrast", "scheme"];

enum Kind {
    Num(f64, f64),
    NumAuto(f64, f64),
    Choice(&'static [&'static str]),
    Color,
    Bool,
    /// An identifier: letters, digits, `-` and `_`, at most this long (the id of a file a person uploaded).
    Id(usize),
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
/// The backdrops of a look. `voxels`, `dust` and `aurora` are drawn on a canvas in pixels (ADR 0201); `mesh` (soft clouds of the look's colours),
/// `waves`, `stars`, `rain` and `bubbles` are drawn on the same canvas; `media` is a picture, a GIF or a video the person uploaded.
const TEXTURES: &[&str] = &["none", "grain", "dots", "grid", "orbit", "voxels", "dust", "aurora", "mesh", "waves", "stars", "rain", "bubbles", "stripes", "crosshatch", "media"];
/// The five bright colours of a look (ADR 0201), drawn deeper in the light scheme.
const BRIGHTS: &[&str] = &["arcade", "aurora", "ember", "lime"];
/// `levels` is frosted glass in four heights (Nuah Harness ADR 0210): the theme's blur and opacity set the second level, the rest follow from them.
const GLASSES: &[&str] = &["quiet", "frosted", "liquid", "levels"];
const MOTIONS: &[&str] = &["off", "calm", "lively"];
const CONTRASTS: &[&str] = &["normal", "strong"];
/// `lit` is the border light drawn still, without the sweep.
const RIMS: &[&str] = &["off", "slow", "lively", "lit"];
/// How the person's own messages look: quiet (plain: how they always looked, so it is the first and what a theme that names none has), glass (frosted,
/// a level up), solid (the accent) or edge (no bubble, a line on the side).
const BUBBLES: &[&str] = &["quiet", "glass", "solid", "edge"];
const ICON_SETS: &[&str] = &["line", "pixel"];
const HEADFACES: &[&str] = &["clean", "pixel"];
const CASES: &[&str] = &["none", "uppercase"];
/// How the product's regions sit: `panels` are separate floating panels; `workspace` is one raised surface over a recessed plane that the
/// sidebar and header belong to (no floating cards); `flush` regions touch each other and the window edges, divided by hairlines (shadcn's own sidebar).
/// `minimal` keeps product navigation available on demand. Each product draws its own navigation.
const LAYOUTS: &[&str] = &["panels", "workspace", "flush", "minimal"];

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
    v.push(tok("layout", "shape", Kind::Choice(LAYOUTS), "Navigation layout", "تخطيط التنقل"));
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
    v.push(tok("fs", "space", Kind::Num(12.0, 20.0), "Text size", "حجم النص"));
    v.push(tok("font", "type", Kind::Choice(FONTS), "Body font", "خط النص"));
    v.push(tok("head", "type", Kind::Choice(FONTS), "Heading font", "خط العناوين"));
    v.push(tok("hw", "type", Kind::Num(400.0, 800.0), "Heading weight", "وزن العناوين"));
    v.push(tok("tt", "type", Kind::Choice(CASES), "Label case", "حالة التسميات"));
    v.push(tok("texture", "texture", Kind::Choice(TEXTURES), "Backdrop", "الخلفية الزخرفية"));
    // how strong a backdrop is, and the picture of the `media` backdrop: a preset may leave both out
    let mut strength = tok("backdrop_strength", "texture", Kind::Num(10.0, 100.0), "Backdrop strength", "قوة الخلفية");
    strength.optional = true;
    strength.basic = true;
    v.push(strength);
    let mut media = tok("backdrop_media", "texture", Kind::Id(64), "Own backdrop (an uploaded picture, GIF or video)", "خلفية خاصة (صورة أو GIF أو فيديو مرفوع)");
    media.optional = true;
    v.push(media);
    for (k, en, ar, list) in [
        ("bright", "Bright colours", "الألوان الزاهية", BRIGHTS), ("glass", "Glass", "الزجاج", GLASSES), ("motion", "Movement", "الحركة", MOTIONS),
        ("rim", "Light sweeping round glass borders", "ضوء يدور حول حواف الزجاج", RIMS), ("icons", "Icons", "الأيقونات", ICON_SETS), ("headface", "Headings", "العناوين", HEADFACES),
        ("contrast", "Contrast", "التباين", CONTRASTS),
    ] {
        let mut t = tok(k, "look", Kind::Choice(list), en, ar);
        t.optional = true;
        t.basic = true;
        v.push(t);
    }
    // the dark panel behind the workspace and the look of the person's messages (ADR 0210): a theme may leave all three out, and a product that has no use for one ignores it
    for (k, en, ar) in [("panel", "Dark panel behind the workspace (0 = off)", "لوحة داكنة خلف مساحة العمل (٠ = بلا)"), ("panel_dots", "Dots on the dark panel", "نقاط على اللوحة الداكنة")] {
        let mut t = tok(k, "look", Kind::Num(0.0, 100.0), en, ar);
        t.optional = true;
        t.basic = true;
        v.push(t);
    }
    let mut bubble = tok("bubble", "look", Kind::Choice(BUBBLES), "Your messages", "رسائلك");
    bubble.optional = true;
    bubble.basic = true;
    v.push(bubble);
    // glass has a fine grain by default; a person may switch it off (ADR 0211)
    let mut grain = tok("grain", "look", Kind::Bool, "Grain on glass", "حبيبات على الزجاج");
    grain.optional = true;
    grain.basic = true;
    v.push(grain);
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
        Kind::Id(max) => match v.as_str() {
            Some(s) if !s.is_empty() && s.len() <= *max && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') => Ok(v.clone()),
            _ => bad(&format!("must be an id of letters, digits, - and _, at most {max} long")),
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

/// One value checked against an option a product supplied through the point `appearance.items` (its declaration is the same shape the list has).
fn check_item(it: &Value, key: &str, v: &Value) -> Result<Value> {
    let bad = |why: &str| Err(Error::invalid(key, why));
    match it["type"].as_str() {
        Some("color") => match v.as_str() {
            Some(s) if is_hex(s) => Ok(json!(s.to_ascii_lowercase())),
            _ => bad("must be a colour like #1a2b3c"),
        },
        Some("number") => {
            let (lo, hi) = (it["min"].as_f64().unwrap_or(f64::MIN), it["max"].as_f64().unwrap_or(f64::MAX));
            match v.as_f64() {
                Some(n) if n >= lo && n <= hi => Ok(v.clone()),
                _ => bad(&format!("must be a number from {lo} to {hi}")),
            }
        }
        Some("choice") => match (v.as_str(), it["choices"].as_array()) {
            (Some(s), Some(list)) if list.iter().any(|c| c == s) => Ok(v.clone()),
            _ => bad("is not one of the choices"),
        },
        Some("bool") => match v {
            Value::Bool(_) => Ok(v.clone()),
            _ => bad("must be true or false"),
        },
        _ => bad("is not a theme token"),
    }
}

/// The options products supplied that this plugin can check: a plain key, a known type, no name of its own already taken.
/// The signature elements are checked here (a theme may name them) and listed only by the product that draws them.
fn usable(item: &Value) -> bool {
    let key = item["key"].as_str().unwrap_or("");
    !key.is_empty() && key.len() <= 40 && key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'.') && !tokens().iter().any(|t| t.key == key && t.group != "signature")
        && matches!(item["type"].as_str(), Some("color" | "number" | "choice" | "bool")) && item["per_scheme"] != true
}

/// Validate a person's overrides. Unknown keys are refused; a `null` value is not stored (it clears).
pub fn validate_overrides(input: &Value) -> Result<Map<String, Value>> {
    validate_overrides_with(input, &[])
}

/// As `validate_overrides`, with the options products supplied through the point `appearance.items`.
pub fn validate_overrides_with(input: &Value, supplied: &[Value]) -> Result<Map<String, Value>> {
    let all = tokens();
    let obj = input.as_object().ok_or_else(|| Error::invalid("overrides", "must be an object"))?;
    let mut out = Map::new();
    for (k, v) in obj {
        if v.is_null() {
            continue;
        }
        if let Some(t) = find(&all, k) {
            out.insert(k.clone(), check(t, k, v)?);
        } else if let Some(it) = supplied.iter().filter(|i| usable(i)).find(|i| i["key"] == k.as_str()) {
            out.insert(k.clone(), check_item(it, k, v)?);
        } else {
            return Err(Error::invalid(k, "is not a theme token"));
        }
    }
    Ok(out)
}

/// The stored overrides that still pass; one that no longer does (the schema changed) is dropped, the rest stay.
pub fn keep_valid(stored: &Value) -> Map<String, Value> {
    keep_valid_with(stored, &[])
}

/// As `keep_valid`, with the options products supplied.
pub fn keep_valid_with(stored: &Value, supplied: &[Value]) -> Map<String, Value> {
    stored.as_object().map(|o| o.iter().filter_map(|(k, v)| validate_overrides_with(&json!({ k: v }), supplied).ok()).flatten().collect()).unwrap_or_default()
}

/// Is this a token or an option a product supplied, so a key this plugin may replace?
fn declared(all: &[Tok], supplied: &[Value], key: &str) -> bool {
    find(all, key).is_some() || supplied.iter().any(|it| it["key"] == key)
}

/// Is this a token or a supplied option with a list of choices?
fn is_choice(all: &[Tok], supplied: &[Value], key: &str) -> bool {
    matches!(find(all, key).map(|t| &t.kind), Some(Kind::Choice(_))) || supplied.iter().any(|it| it["key"] == key && it["type"] == "choice")
}

/// What the providers of the point answered: every option they declare, and every group.
fn supplied(answers: &Value) -> (Vec<Value>, Vec<Value>) {
    let (mut items, mut groups) = (vec![], vec![]);
    for a in answers.as_array().into_iter().flatten().filter(|a| a["ok"] == true) {
        items.extend(a["output"]["items"].as_array().cloned().unwrap_or_default().into_iter().filter(usable));
        groups.extend(a["output"]["groups"].as_array().cloned().unwrap_or_default());
    }
    (items, groups)
}

/// The owner's setting `locked`: the parts of the look a person may not change. A change acts after a restart: the Core takes the settings in at start.
struct Lock(Value);

impl Lock {
    fn read(tx: &Tx) -> Self {
        Lock(tx.settings()["locked"].clone())
    }

    fn names(&self, part: &str) -> bool {
        self.0.as_array().is_some_and(|l| l.iter().any(|x| x == part))
    }

    /// Is this stored or sent key locked? An option a product supplied goes with the group it is listed in, and with the design
    /// options when that group has no tick box.
    fn holds(&self, key: &str, supplied: &[Value]) -> bool {
        let key = plain(key);
        if FREE.contains(&key) {
            return false;
        }
        match supplied.iter().find(|i| i["key"] == key) {
            Some(it) => self.names(it["group"].as_str().filter(|g| GROUPS.iter().any(|part| part.0 == *g)).unwrap_or("look")),
            // a signature flag no plugin lists has no group of the page: it is one of the design options
            None => tokens().iter().any(|t| t.key == key && self.names(if t.group == "signature" { "look" } else { t.group })),
        }
    }

    /// The stored values a person gets: those that still pass and are not locked.
    fn shown(&self, stored: &Value, supplied: &[Value]) -> Map<String, Value> {
        let mut kept = keep_valid_with(stored, supplied);
        kept.retain(|k, _| !self.holds(k, supplied));
        kept
    }

    /// Says on each item of the list that it is locked, or that no lock holds it.
    fn mark(&self, list: &mut Value, supplied: &[Value]) {
        for it in list["items"].as_array_mut().into_iter().flatten() {
            let Some(key) = it["key"].as_str().map(str::to_string) else { continue };
            if FREE.contains(&key.as_str()) {
                it["lockable"] = false.into();
            } else if self.holds(&key, supplied) {
                it["locked"] = true.into();
            }
        }
    }
}

/// Is `sent` the same choice as `stored`, however each is written?
fn same(sent: &Value, key: &str, stored: Option<&Value>, supplied: &[Value]) -> bool {
    let read = |v: &Value| validate_overrides_with(&json!({ key: v }), supplied).ok()?.remove(key);
    match (read(sent), stored.and_then(read)) {
        (Some(a), Some(b)) => a == b || a.as_f64().is_some_and(|a| b.as_f64() == Some(a)),
        _ => false,
    }
}

/// The key a Face offers an option by: one for a colour in both schemes.
fn plain(key: &str) -> &str {
    key.strip_prefix("light:").or_else(|| key.strip_prefix("dark:")).unwrap_or(key)
}

/// What the Face named in the input draws; nothing when none is named, it is unknown or it did not say.
fn said(tx: &mut Tx, i: &Value) -> Option<FaceOffers> {
    i["face"].as_str().and_then(|face| tx.face_offers(face)).filter(|o| o.settings.is_some())
}

/// Look options are drawn by the product.
fn uses(offers: &FaceOffers, key: &str) -> bool {
    offers.uses(plain(key), &DrawnBy::Product) == Some(true)
}

/// Says on each item of the list whether the Face uses it, and keeps only the choices the Face draws.
fn mark_used(list: &mut Value, offers: &FaceOffers) {
    for it in list["items"].as_array_mut().into_iter().flatten() {
        let key = it["key"].as_str().unwrap_or("").to_string();
        it["used"] = uses(offers, &key).into();
        let drawn = offers.settings.as_ref().and_then(|s| s.get(&key));
        if let (Some(Draws::Choices(drawn)), Some(choices)) = (drawn, it.get_mut("choices").and_then(Value::as_array_mut)) {
            choices.retain(|c| drawn.iter().any(|d| c == d.as_str()));
        }
    }
}

/// Saves `input` over the person's stored overrides. It replaces the declared ones, and with a Face that said what it draws only those it uses;
/// every other stored value stays, so nothing is lost when a plugin is off or another product saves. A locked value is never replaced:
/// the input may leave it out or send it as stored, anything else refuses the whole save.
fn replace(tx: &mut Tx, i: &Value, input: Value) -> Result<Value> {
    let (items, _) = supplied(&tx.extension_call("appearance.items", json!({})).unwrap_or(Value::Null));
    let offers = said(tx, i);
    let me = tx.who().subject.clone();
    let cur = tx.get(OVERRIDES, &me)?;
    let mut stored = cur.as_ref().and_then(|d| d.body["overrides"].as_object().cloned()).unwrap_or_default();

    let all = tokens();
    let replaced = |key: &str| declared(&all, &items, key) && offers.as_ref().is_none_or(|o| uses(o, key));
    let lock = Lock::read(tx);
    let mut input = input;
    if let Some(input) = input.as_object_mut() {
        if offers.is_some() {
            // what this Face does not use is not its to change; a key nobody knows is still refused
            input.retain(|k, _| replaced(k) || !(declared(&all, &items, k) || stored.contains_key(k)));
        }
        if let Some((k, _)) = input.iter().find(|(k, v)| !v.is_null() && lock.holds(k, &items) && !same(v, k, stored.get(*k), &items)) {
            return Err(Error::reason(Category::Denied, "appearance.locked", &format!("{k} is locked")));
        }
        input.retain(|k, _| !lock.holds(k, &items));
    }
    let new = validate_overrides_with(&input, &items)?;
    stored.retain(|k, _| !replaced(k) || lock.holds(k, &items));
    stored.extend(new);

    let stored = Value::Object(stored);
    tx.put(OVERRIDES, &me, json!({"overrides": stored}), cur.map(|d| Expect::Rev(d.rev)).unwrap_or(Expect::Absent))?;
    let out = json!({"overrides": lock.shown(&stored, &items)});
    tx.emit("appearance.changed", Audience::subject(&me), out.clone())?;
    Ok(out)
}

fn em(s: &str) -> bool {
    s == "0" || s.strip_suffix("em").is_some_and(|n| n.parse::<f64>().is_ok_and(f64::is_finite))
}

/// A theme preset must be complete: every colour and every token. A signature flag it leaves out is off.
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
        if theme["sig"].get(k).is_some_and(|v| !v.is_boolean()) {
            return bad(&format!("sig.{k}"), "must be true or false");
        }
    }
    Ok(())
}

#[cfg(test)]
fn schema_items() -> Value {
    schema_with(&[], &[])
}

/// The list a page is drawn from: this plugin's own options, but not the signature elements (they are a product's, they come through the point), and the options
/// and groups products supplied.
fn schema_with(extra_items: &[Value], extra_groups: &[Value]) -> Value {
    let items: Vec<Value> = tokens()
        .iter()
        .filter(|t| t.group != "signature")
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
                Kind::Id(max) => {
                    it["type"] = json!("id");
                    it["max_length"] = json!(max);
                }
            }
            it
        })
        .collect();
    let mut groups: Vec<Value> = GROUPS.iter().map(|(id, en, ar)| json!({"id": id, "label": lbl(en, ar)})).collect();
    for g in extra_groups {
        if g["id"].as_str().is_some_and(|id| !id.is_empty()) && !groups.iter().any(|x| x["id"] == g["id"]) {
            groups.push(g.clone());
        }
    }
    let mut items = items;
    items.extend(extra_items.iter().cloned());
    json!({"version": "theme/1", "groups": groups, "items": items})
}

/// The look as a Browser module, for a Face that asks for it (`packages/appearance`, written by its build).
const FILES: &[(&str, &[u8])] = include!("../browser/files.rs");

pub struct Appearance;
impl Plugin for Appearance {
    fn browser_files(&self) -> &'static [(&'static str, &'static [u8])] {
        FILES
    }
    fn manifest(&self) -> Manifest {
        // the parts an owner may lock: the theme and the groups of the page
        let parts: Vec<_> = std::iter::once(("theme", "Theme", "السمة")).chain(GROUPS).collect();
        let part_ids: Vec<&str> = parts.iter().map(|p| p.0).collect();
        let part_names: Map<String, Value> = parts.iter().map(|(id, en, ar)| (id.to_string(), lbl(en, ar))).collect();
        manifest(json!({
            "id": "@nuah/appearance", "version": "0.4.0", "name": "Appearance", "namespaces": ["appearance"],
            "description": "The customizer: a person's own changes to a theme preset, checked against the token schema (ADR 0028)",
            "requires": {"capabilities": ["emit"], "extension_points": ["appearance.items@^1"]},
            "settings_schema": {"type": "object", "additionalProperties": false, "properties": {"default_theme": {"type": "string", "title": "Theme for a new person", "x-tier": "owner", "x-apply": "live", "description": "The theme preset a person has until they choose one (its id without @nuah/theme-)"},
                "locked": {"type": "array", "items": {"type": "string", "enum": part_ids, "x-choices": part_names}, "title": "Parts of the look only you choose", "x-tier": "owner", "x-apply": "restart",
                    "description": "Everyone gets the theme's values there; with theme, everyone gets the theme for a new person. Text size, movement, contrast and light or dark always stay a person's own"}}},
            "provides": [{"extension_point": "prefs.item", "optional": true}, {"extension_point": "console.look", "optional": true}],
            "browser": {"console.look": "look.js"},
            "defines": {"extension_points": {"appearance.items": {"policy": "many", "version": "1.0.0", "input": {"type": "object"},
                "description": "Options a product has of its own (Madar's task board, say). Input {}; each provider answers {groups: [{id, label}], items: [{key, group, type: color|number|choice|bool, min, max, choices, basic, label: {en, ar}}]}. They are listed on the Appearance page, checked when saved, and a person's saved values drop out when the provider is gone"}}},
            "data": {"schema": serde_json::from_str::<Value>(include_str!("../schema/appearance.json")).expect("the schema file is JSON")},
            "events": {"appearance.changed": {}},
            "operations": {
                "appearance.schema": {"kind": "query", "description": "Every token a person may change, with its range or choices; with a Face name, each says whether that Face uses it", "input": {"type":"object","properties":{"face":{"type":"string"}}}, "output": {"type":"object","required":["items"]}},
                "appearance.get": {"kind": "query", "description": "Your overrides of the theme preset (not those of locked parts)", "output": {"type":"object","required":["overrides"]}},
                "appearance.preview": {"kind": "query", "description": "What a look copied from another product would change here and what is left out; nothing is changed. With a Face name, only what that Face uses is taken",
                    "input": {"type":"object","required":["look"],"properties":{"look":{"type":"string","maxLength":look::MAX_BYTES},"face":{"type":"string"}},"additionalProperties":false},
                    "output": {"type":"object","required":["overrides","settings","changes","left_out"]},
                    "reasons": {"appearance.not_a_look": "The text is not a look"}},
                "appearance.save": {"kind": "command", "description": "Replace your overrides (with a Face name, only those that Face uses); every value is checked, nothing unknown is taken",
                    "input": {"type":"object","required":["overrides"],"properties":{"overrides":{"type":"object","maxProperties":120},"face":{"type":"string"}},"additionalProperties":false},
                    "output": {"type":"object","required":["overrides"]},
                    "reasons": {"appearance.locked": "The owner locked this part of the look"}},
                "appearance.reset": {"kind": "command", "description": "Drop your overrides (with a Face name, only those that Face uses) and return to the preset", "input": {"type":"object","properties":{"face":{"type":"string"}}}, "output": {"type":"object","required":["overrides"]}}
            }
        }))
    }
    fn bind(&self, b: &mut Bindings) {
        // The choices a person makes in the preferences window (when `prefs` is on): which preset, light or dark, how dense.
        b.provide("prefs.item", |tx, _i| {
            let start = tx.settings()["default_theme"].as_str().filter(|t| !t.is_empty()).unwrap_or("shadcn").to_string();
            let mut theme = json!({"key": "theme", "group": "appearance", "type": "string", "default": start, "label": lbl("Theme", "السمة")});
            if Lock::read(tx).names("theme") {
                theme["locked"] = true.into();
            }
            Ok(json!({"items": [
                theme,
                json!({"key": "scheme", "group": "appearance", "type": "choice", "default": "auto", "label": lbl("Mode", "الوضع"), "choices": choices(&SCHEMES)}),
                json!({"key": "density", "group": "appearance", "type": "choice", "default": "comfortable", "label": lbl("Density", "الكثافة"), "choices": choices(&[("comfortable", "Comfortable", "مريح"), ("compact", "Compact", "مضغوط")])}),
            ]}))
        });
        b.op("appearance.schema", |tx, i| {
            let (items, groups) = supplied(&tx.extension_call("appearance.items", json!({})).unwrap_or(Value::Null));
            let mut list = schema_with(&items, &groups);
            if let Some(offers) = said(tx, &i) {
                mark_used(&mut list, &offers);
            }
            Lock::read(tx).mark(&mut list, &items);
            Ok(list)
        });
        b.op("appearance.get", |tx, _| {
            let me = tx.who().subject.clone();
            let body = tx.get(OVERRIDES, &me)?.map(|d| d.body).unwrap_or(json!({}));
            // a stored token that no longer validates (the schema changed) is dropped on read
            let (items, _) = supplied(&tx.extension_call("appearance.items", json!({})).unwrap_or(Value::Null));
            let kept = Lock::read(tx).shown(&body["overrides"], &items);
            Ok(json!({"overrides": kept}))
        });
        b.op("appearance.preview", |tx, i| look::preview(tx, &i));
        b.op("appearance.save", |tx, i| replace(tx, &i, i["overrides"].clone()));
        b.op("appearance.reset", |tx, i| replace(tx, &i, json!({})));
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
    fn navigation_type_and_background_are_sparse_choices() {
        for texture in ["stripes", "crosshatch"] {
            let choices = json!({"texture": texture, "layout": "minimal", "fs": 20, "font": "system"});
            assert_eq!(Value::Object(validate_overrides(&choices).unwrap()), choices);
        }
        assert!(validate_overrides(&json!({"fs": 21})).is_err());
        assert!(validate_overrides(&json!({"layout": "unknown"})).is_err());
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
    fn the_new_backdrops_and_the_own_picture_are_checked() {
        for t in ["mesh", "waves", "stars", "rain", "bubbles", "stripes", "crosshatch", "media"] {
            assert!(validate_overrides(&json!({"texture": t})).is_ok(), "{t}");
        }
        assert!(validate_overrides(&json!({"texture": "lava"})).is_err());
        let ok = validate_overrides(&json!({"texture": "media", "backdrop_media": "f_0123-ab", "backdrop_strength": 80})).unwrap();
        assert_eq!(ok.len(), 3);
        for bad in [json!({"backdrop_media": ""}), json!({"backdrop_media": "../etc/passwd"}), json!({"backdrop_media": "a b"}), json!({"backdrop_media": "x".repeat(65)}), json!({"backdrop_media": 5}),
            json!({"backdrop_strength": 9}), json!({"backdrop_strength": 101}), json!({"backdrop_strength": "high"}), json!({"dark:backdrop_media": "abc"})] {
            assert!(validate_overrides(&bad).is_err(), "{bad}");
        }
        // an older preset says nothing of them and is still whole
        let all: Vec<Value> = serde_json::from_str(include_str!("../presets.json")).unwrap();
        validate_preset(&all[0]["theme"]).unwrap();
        let items = schema_items();
        let it = |k: &str| items["items"].as_array().unwrap().iter().find(|i| i["key"] == k).unwrap().clone();
        assert_eq!(it("backdrop_media")["type"], "id");
        assert_eq!(it("backdrop_strength")["type"], "number");
        assert!(it("texture")["choices"].as_array().unwrap().iter().any(|c| c == "media"));
    }

    #[test]
    fn glass_in_levels_a_dark_panel_and_the_bubble_are_checked_and_optional() {
        // the new choices and tokens (Nuah Harness ADR 0210)
        let ok = validate_overrides(&json!({"glass": "levels", "rim": "lit", "panel": 70, "panel_dots": 8, "bubble": "solid"})).unwrap();
        assert_eq!(ok.len(), 5);
        for b in ["glass", "quiet", "solid", "edge"] {
            assert!(validate_overrides(&json!({"bubble": b})).is_ok(), "{b}");
        }
        for bad in [json!({"glass": "levelled"}), json!({"rim": "still"}), json!({"panel": -1}), json!({"panel": 101}), json!({"panel": "dark"}), json!({"panel_dots": 101}), json!({"panel_dots": -5}),
            json!({"bubble": "round"}), json!({"dark:panel": 50})] {
            assert!(validate_overrides(&bad).is_err(), "{bad}");
        }
        // 0 is allowed: it is how a person turns the panel off
        assert!(validate_overrides(&json!({"panel": 0, "panel_dots": 0})).is_ok());
        // every older preset says nothing of them and is still whole; the old choices stay
        let all: Vec<Value> = serde_json::from_str(include_str!("../presets.json")).unwrap();
        for p in &all {
            validate_preset(&p["theme"]).unwrap();
        }
        for g in ["quiet", "frosted", "liquid"] {
            assert!(validate_overrides(&json!({"glass": g})).is_ok(), "{g} stays");
        }
        for r in ["off", "slow", "lively"] {
            assert!(validate_overrides(&json!({"rim": r})).is_ok(), "{r} stays");
        }
        // the options page is drawn from the schema: the new options are in it, in the look group, with their ranges
        let items = schema_items();
        let it = |k: &str| items["items"].as_array().unwrap().iter().find(|i| i["key"] == k).unwrap_or_else(|| panic!("{k} is in the schema")).clone();
        assert!(it("glass")["choices"].as_array().unwrap().iter().any(|c| c == "levels"));
        assert!(it("rim")["choices"].as_array().unwrap().iter().any(|c| c == "lit"));
        assert_eq!(it("panel")["type"], "number");
        assert_eq!(it("panel")["min"].as_f64(), Some(0.0));
        assert_eq!(it("panel")["max"].as_f64(), Some(100.0));
        assert_eq!(it("panel_dots")["type"], "number");
        assert_eq!(it("bubble")["type"], "choice");
        assert_eq!(it("bubble")["choices"], json!(["quiet", "glass", "solid", "edge"]), "plain is first: it is what a theme that names none has");
    }

    #[test]
    fn the_glass_preset_is_a_mainstream_glass_look_and_ventablack_is_unchanged() {
        let all: Vec<Value> = serde_json::from_str(include_str!("../presets.json")).unwrap();
        let g = all.iter().find(|p| p["id"] == "glass").expect("the Glass preset ships");
        let t = &g["theme"];
        validate_preset(t).unwrap();
        assert_eq!(t["scheme"], "auto", "follows the device, with a light twin");
        for (k, want) in [("material", json!("glass")), ("layout", json!("flush")), ("glass", json!("levels")), ("texture", json!("mesh")), ("icons", json!("line")), ("headface", json!("clean")),
            ("rim", json!("lit")), ("bubble", json!("glass")), ("panel", json!(100)), ("panel_dots", json!(8)), ("motion", json!("calm"))] {
            assert_eq!(t["tokens"][k], want, "{k}");
        }
        // small corners, an everyday font
        assert!(t["tokens"]["rbtn"].as_f64().unwrap() <= 10.0);
        assert!(t["tokens"]["r"].as_f64().unwrap() <= 12.0);
        assert_eq!(t["tokens"]["font"], "ui");
        // it is one more preset: the first (the default) and Ventablack are as they were
        assert_eq!(all[0]["id"], "shadcn");
        let v = all.iter().find(|p| p["id"] == "ventablack").unwrap();
        for (k, want) in [("glass", "frosted"), ("rim", "slow"), ("icons", "pixel"), ("texture", "aurora"), ("layout", "workspace")] {
            assert_eq!(v["theme"]["tokens"][k], want, "{k}");
        }
        for k in ["panel", "panel_dots", "bubble"] {
            assert!(v["theme"]["tokens"].get(k).is_none(), "Ventablack does not set {k}");
        }
        assert!(themes().iter().any(|t| t.0 == "@nuah/theme-glass"));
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

