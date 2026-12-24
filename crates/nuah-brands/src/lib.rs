// SPDX-License-Identifier: Apache-2.0
//! Brand icons (Numas ADR 0180): a service's logo, fetched once through the `net` Port from a pinned release of glincker/thesvg,
//! kept by the instance and given to a Face as a picture (`data:image/svg+xml;base64,...`). A browser never contacts the icon
//! host, and an icon we do not hold or may not serve is a letter drawn by the Face, never an error the person sees.
//!
//! The catalogue is data (`catalogue.json`, made by `tools/brands/generate.py`): a short list of services a person may
//! connect, each with the licence the release states for its icon. Only icons whose own licence allows an unmodified copy to be
//! kept and served are in it; the rest stay out, so the face shows a letter. The source is pinned to a release and its commit,
//! never its main branch: a new icon is a deliberate change, not something the next request brings in.

use base64::{engine::general_purpose::STANDARD, Engine};
use nuah_kernel::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::OnceLock;

/// The stored icon files, by the key of their address.
pub const ICONS: &str = "brands.icons";
/// The largest icon file the store keeps.
pub const MAX_ICON: usize = 256 * 1024;
/// How many icon files the store keeps at most.
pub const MAX_STORED: u64 = 2000;
/// The variants a Face may ask for; an icon that lacks the one asked for falls back to `default`.
pub const VARIANTS: [&str; 4] = ["default", "mono", "light", "dark"];

fn manifest(v: Value) -> Manifest {
    serde_json::from_value(v).expect("a valid manifest")
}

/// The shipped catalogue: services, each with its licence and the variants the release has for it.
pub fn catalogue() -> &'static Value {
    static ALL: OnceLock<Value> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_str(include_str!("../catalogue.json")).expect("catalogue.json is valid"))
}

/// The address an icon is fetched from: the pinned commit of thesvg on GitHub, so the file never changes under a key. jsDelivr
/// refuses this repository's files (403, checked 2026-11-28), and the project's own address follows its main branch, not a release.
pub fn address_of(slug: &str, variant: &str) -> String {
    let commit = catalogue()["source"]["commit"].as_str().unwrap_or("");
    format!("https://raw.githubusercontent.com/glincker/thesvg/{commit}/public/icons/{slug}/{variant}.svg")
}

/// The key of an icon file: the first 32 hex digits of the SHA-256 of its address.
pub fn key_of(url: &str) -> String {
    Sha256::digest(url.as_bytes()).iter().take(16).map(|b| format!("{b:02x}")).collect()
}

/// The catalogue's entry for a slug, if it lists one.
pub fn icon_of(slug: &str) -> Option<&'static Value> {
    catalogue()["icons"].as_array()?.iter().find(|i| i["slug"] == slug)
}

/// The variant to serve: the one asked for when the icon has it, else the resting one.
pub fn variant_of(icon: &Value, asked: &str) -> String {
    let has = |v: &str| icon["variants"].as_array().is_some_and(|a| a.iter().any(|x| x == v));
    if !asked.is_empty() && has(asked) {
        return asked.to_string();
    }
    if has("default") {
        return "default".into();
    }
    icon["variants"].as_array().and_then(|a| a.first()).and_then(|v| v.as_str()).unwrap_or("default").to_string()
}

/// Is a fetched body an SVG picture, and not a page or a script that came instead? An icon is only ever shown as an image, and
/// one that carries script is refused rather than cleaned: the licence does not let us change the file.
pub fn usable_svg(body: &[u8]) -> bool {
    if body.len() > MAX_ICON || body.is_empty() {
        return false;
    }
    let head = String::from_utf8_lossy(&body[..body.len().min(2048)]);
    let head = head.trim_start_matches('\u{feff}').trim_start();
    let looks_like_svg = head.starts_with("<svg") || (head.starts_with("<?xml") && String::from_utf8_lossy(body).contains("<svg"));
    let text = String::from_utf8_lossy(body).to_ascii_lowercase();
    looks_like_svg && !text.contains("<script") && !text.contains("javascript:")
}

/// One icon as a Face reads it: its title, its licence, and the picture itself as a data address.
fn picture(icon: &Value, variant: &str, data: &str, cached: bool) -> Value {
    json!({
        "slug": icon["slug"], "variant": variant, "title": icon["title"], "licence": icon["licence"], "hex": icon["hex"],
        "source": icon["url"], "data": data, "cached": cached
    })
}

/// The brand icons of the services a person may connect.
pub struct Brands;

impl Plugin for Brands {
    fn manifest(&self) -> Manifest {
        manifest(json!({
            "id": "@nuah/brands", "version": "0.2.0", "name": "Brand icons", "namespaces": ["brands"],
            "description": "A service's logo, fetched once from a pinned thesvg release through the public-address guard, kept and given to the Face as a picture. A browser never contacts the icon host.",
            "requires": {"capabilities": ["net", "call:@nuah/brands:brands.held", "call:@nuah/brands:brands.store"]},
            "data": {"schema": {"version": 1, "collections": {"brands.icons": {"type": "object", "required": ["url", "slug", "variant", "data"], "properties": {
                "url": {"type": "string", "index": true}, "slug": {"type": "string", "index": true}, "variant": {"type": "string"},
                "title": {"type": "string"}, "licence": {"type": "string"}, "hex": {"type": "string"}, "size": {"type": "integer"}, "data": {"type": "string"}, "at": {"type": "integer"}}}}}},
            "permissions": {
                "brands.use": {"description": "Show the brand icons of services", "default": ["admin", "member"]},
                "brands.store": {"description": "Keep an icon file (only the store itself, after it has fetched and checked it)", "default": ["plugin:@nuah/brands"]}
            },
            "operations": {
                "brands.catalogue": {"kind": "query", "permission": "brands.use", "description": "The services whose icons are available, each with its title, licence and variants",
                    "input": {"type": "object", "properties": {}, "additionalProperties": false},
                    "output": {"type": "object", "required": ["icons"], "properties": {"icons": {"type": "array", "items": {"type": "object"}}}}},
                "brands.held": {"kind": "query", "permission": "brands.use", "description": "The icon the store holds for an address, if it holds one",
                    "input": {"type": "object", "required": ["key"], "properties": {"key": {"type": "string", "maxLength": 64}}, "additionalProperties": false},
                    "output": {"type": "object", "required": ["found"], "properties": {"found": {"type": "boolean"}}}},
                "brands.icon": {"kind": "outbound", "permission": "brands.use", "description": "A service's icon as a picture; fetched once from the pinned release and kept. A service the catalogue does not list answers missing, so the Face draws a letter",
                    "input": {"type": "object", "required": ["slug"], "properties": {"slug": {"type": "string", "minLength": 1, "maxLength": 100}, "variant": {"type": "string", "maxLength": 20}}, "additionalProperties": false},
                    "reasons": {"brands.unavailable": "That icon could not be fetched", "brands.not_an_icon": "What came back is not an SVG picture"},
                    "output": {"type": "object", "required": ["slug"], "properties": {"slug": {"type": "string"}, "variant": {"type": "string"}, "title": {"type": "string"}, "licence": {"type": "string"}, "hex": {"type": "string"}, "data": {"type": "string"}, "cached": {"type": "boolean"}, "missing": {"type": "boolean"}}}},
                "brands.store": {"kind": "command", "permission": "brands.store", "description": "Keep a checked icon file under the key of its address",
                    "input": {"type": "object", "required": ["url", "data"], "properties": {"url": {"type": "string", "maxLength": 1000}, "data": {"type": "string"}}, "additionalProperties": false},
                    "output": {"type": "object", "required": ["key"], "properties": {"key": {"type": "string"}}}}
            }
        }))
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("brands.catalogue", |_tx, _i| Ok(json!({"icons": catalogue()["icons"], "source": catalogue()["source"]})));
        b.op("brands.held", |tx, i| {
            let key = i["key"].as_str().unwrap_or("");
            match tx.get(ICONS, key)? {
                Some(doc) => Ok(json!({"found": true, "icon": picture(&json!({"slug": doc.body["slug"], "title": doc.body["title"], "licence": doc.body["licence"], "hex": doc.body["hex"], "url": doc.body["url"]}), doc.body["variant"].as_str().unwrap_or("default"), &format!("data:image/svg+xml;base64,{}", doc.body["data"].as_str().unwrap_or("")), true)})),
                None => Ok(json!({"found": false})),
            }
        });
        b.op("brands.store", |tx, i| {
            let url = i["url"].as_str().unwrap_or("");
            let bytes = STANDARD.decode(i["data"].as_str().unwrap_or("")).map_err(|_| Error::invalid("data", "is not base64"))?;
            if !usable_svg(&bytes) {
                return Err(Error::reason(Category::Invalid, "brands.not_an_icon", "What came back is not an SVG picture"));
            }
            let key = key_of(url);
            if tx.get(ICONS, &key)?.is_none() && tx.count(ICONS, &[])? >= MAX_STORED {
                return Err(Error::invalid("url", "the store is full"));
            }
            let (slug, variant) = split_address(url);
            let icon = icon_of(&slug).cloned().unwrap_or_else(|| json!({"slug": slug, "title": slug}));
            tx.put(ICONS, &key, json!({"url": url, "slug": icon["slug"], "variant": variant, "title": icon["title"], "licence": icon["licence"], "hex": icon["hex"], "size": bytes.len(), "data": STANDARD.encode(&bytes), "at": tx.now()}), Expect::Any)?;
            Ok(json!({"key": key}))
        });
        b.outbound("brands.icon", |cx, i| {
            let slug = i["slug"].as_str().unwrap_or("");
            let Some(icon) = icon_of(slug) else {
                // nothing to fetch and nothing to fail: the Face draws a letter
                return Ok(json!({"slug": slug, "missing": true}));
            };
            let variant = variant_of(icon, i["variant"].as_str().unwrap_or(""));
            let url = address_of(slug, &variant);
            let key = key_of(&url);
            if let Ok(held) = cx.call("brands.held", json!({"key": key})) {
                if held["found"] == true {
                    return Ok(held["icon"].clone());
                }
            }
            let req = NetRequest { max_bytes: MAX_ICON + 1, timeout_ms: 20_000, ..NetRequest::get(&url) }.header("Accept", "image/svg+xml,*/*;q=0.5");
            let resp = cx.net()?.fetch(&req).map_err(|_| Error::reason(Category::NotFound, "brands.unavailable", "That icon could not be fetched"))?;
            if !(200..300).contains(&resp.status) || resp.truncated || !usable_svg(&resp.body) {
                return Err(Error::reason(Category::Invalid, "brands.not_an_icon", "What came back is not an SVG picture"));
            }
            cx.call_as_self("brands.store", json!({"url": url, "data": STANDARD.encode(&resp.body)}))?;
            let data = format!("data:image/svg+xml;base64,{}", STANDARD.encode(&resp.body));
            Ok(picture(icon, &variant, &data, false))
        });
    }
}

/// The slug and variant of an icon address: `.../public/icons/<slug>/<variant>.svg`.
fn split_address(url: &str) -> (String, String) {
    let mut parts = url.rsplit('/');
    let file = parts.next().unwrap_or("").trim_end_matches(".svg").to_string();
    let slug = parts.next().unwrap_or("").to_string();
    (slug, if file.is_empty() { "default".into() } else { file })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalogue_is_pinned_and_holds_only_icons_we_may_serve() {
        let c = catalogue();
        assert_eq!(c["schema"], "brands/1");
        let commit = c["source"]["commit"].as_str().unwrap();
        assert_eq!(commit.len(), 40, "a commit, not a branch");
        assert!(commit.chars().all(|x| x.is_ascii_hexdigit()));
        let icons = c["icons"].as_array().unwrap();
        assert!(icons.len() >= 80, "a useful list, not a stub: {}", icons.len());
        let mut seen = std::collections::BTreeSet::new();
        for i in icons {
            let slug = i["slug"].as_str().unwrap();
            assert!(seen.insert(slug), "{slug} is listed twice");
            assert!(slug.chars().all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || x == '-' || x == '.'), "{slug}");
            assert!(!i["title"].as_str().unwrap_or("").is_empty(), "{slug} has no title");
            assert!(["CC0-1.0", "MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "Unlicense", "PD"].contains(&i["licence"].as_str().unwrap_or("")), "{slug}: {}", i["licence"]);
            let variants = i["variants"].as_array().unwrap();
            assert!(!variants.is_empty(), "{slug} has no variant");
            assert!(variants.iter().all(|v| VARIANTS.contains(&v.as_str().unwrap_or(""))), "{slug}");
        }
        assert!(seen.contains("github") && seen.contains("telegram"), "the first integrations have icons");
    }

    #[test]
    fn a_variant_falls_back_to_the_resting_one() {
        let icon = icon_of("github").unwrap();
        assert_eq!(variant_of(icon, "mono"), "mono");
        assert_eq!(variant_of(icon, "huge"), "default");
        let plain = json!({"variants": ["default"]});
        assert_eq!(variant_of(&plain, "dark"), "default");
        let only = json!({"variants": ["mono"]});
        assert_eq!(variant_of(&only, "dark"), "mono");
    }

    #[test]
    fn only_a_picture_is_kept() {
        assert!(usable_svg(b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>"));
        assert!(usable_svg(b"<?xml version=\"1.0\"?><svg></svg>"));
        assert!(!usable_svg(b"<html>nope</html>"));
        assert!(!usable_svg(b"<svg onload=\"alert(1)\"></svg><script>x</script>"));
        assert!(!usable_svg(b""));
        assert!(!usable_svg(&vec![b'a'; MAX_ICON + 1]));
    }

    #[test]
    fn a_key_is_stable_and_safe_in_a_path() {
        let k = key_of("https://cdn.example.com/a.svg");
        assert_eq!(k, key_of("https://cdn.example.com/a.svg"));
        assert_eq!(k.len(), 32);
        assert!(k.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(k, key_of("https://cdn.example.com/b.svg"));
    }

    #[test]
    fn an_address_says_its_slug_and_variant() {
        let u = address_of("github", "mono");
        assert!(u.starts_with("https://raw.githubusercontent.com/glincker/thesvg/"));
        assert!(u.ends_with("/public/icons/github/mono.svg"));
        assert_eq!(split_address(&u), ("github".into(), "mono".into()));
    }
}
