// SPDX-License-Identifier: Apache-2.0
//! Small robots in 42 by 42 pixels, a new one for every seed (Numas ADR 0162): a generator that is only a Browser module.
use nuah_kernel::*;
use serde_json::json;

pub struct AvatarPixelbot;

impl Plugin for AvatarPixelbot {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({
            "id": "@nuah/avatar-pixelbot", "version": "0.1.0", "name": "Avatar generator: pixel bots", "namespaces": ["avatarpixelbot"], "runtime": "data",
            "description": "Small robots in 42 by 42 pixels, a new one for every seed",
            "requires": {"extension_points": ["avatars.generator@^1"]},
            "provides": [{"extension_point": "avatars.generator", "data": {}}],
            "browser": {"avatars.generator": "index.js"}
        }))
        .expect("the manifest of an avatar generator")
    }
    fn browser_files(&self) -> &'static [(&'static str, &'static [u8])] {
        &[("index.js", include_bytes!("../browser/index.js"))]
    }
}
