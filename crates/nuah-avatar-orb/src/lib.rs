// SPDX-License-Identifier: Apache-2.0
//! Glowing orbs with eyes, drawn live by a shader (Numas ADR 0162): a generator that is only a Browser module.
use nuah_kernel::*;
use serde_json::json;

pub struct AvatarOrb;

impl Plugin for AvatarOrb {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({
            "id": "@nuah/avatar-orb", "version": "0.1.0", "name": "Avatar generator: spirit orbs", "namespaces": ["avatarorb"], "runtime": "data",
            "description": "Glowing orbs with eyes, drawn live by a shader",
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
