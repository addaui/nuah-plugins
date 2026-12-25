// SPDX-License-Identifier: Apache-2.0
//! Making pictures, in three plugins that work without each other's insides:
//! `@nuah/pictures` asks whichever maker is there, `@nuah/pictures-vendor` is one maker (a service in the common format), and
//! `@nuah/picture-studio` keeps a person's pictures as projects and versions.

#![recursion_limit = "256"]

mod pictures;
mod studio;
mod vendor;

pub use pictures::{Pictures, MAX_PICTURE, MAX_TOTAL};
pub use studio::PictureStudio;
pub use vendor::PicturesVendor;

use base64::{
    alphabet,
    engine::{general_purpose::STANDARD, DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig},
    Engine,
};
use nuah_kernel::*;
use serde_json::{json, Value};

pub(crate) fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

pub(crate) fn encode(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

/// Some services leave the padding off.
pub(crate) fn decode(data: &str) -> Option<Vec<u8>> {
    const LOOSE: GeneralPurpose = GeneralPurpose::new(&alphabet::STANDARD, GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent));
    LOOSE.decode(data.trim()).ok()
}

/// What a picture is, from its first bytes. One that can carry script (SVG) is not taken.
pub(crate) fn picture_type(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("image/png")
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// Say on an error whether the work was paid for: `false`, `true` or `"unknown"`. Whoever asked decides by it whether to ask again.
pub(crate) fn charged(mut e: Error, was: Value) -> Error {
    let mut p = e.params.as_object().cloned().unwrap_or_default();
    p.insert("charged".into(), was);
    e.params = Value::Object(p);
    e
}

/// Refused before anything was spent.
pub(crate) fn free(reason: &str, message: &str) -> Error {
    charged(Error::reason(Category::Invalid, reason, message), json!(false))
}

/// What can be chosen beside the size: a name, and a word or a whole number.
pub(crate) fn options() -> Value {
    json!({"type": "object", "maxProperties": 20, "additionalProperties": {"type": ["string", "integer"], "maxLength": 100}, "description": "What the model offers under `options`, by name"})
}
