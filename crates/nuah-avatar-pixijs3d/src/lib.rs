// SPDX-License-Identifier: Apache-2.0
//! 3D characters on PixiJS 3D (Numas ADR 0163): a generator that is only a Browser module. Its sources are in `web/`; the built
//! files in `browser/` carry PixiJS and PixiJS 3D (MIT, see `browser/LICENSES.txt`) and are loaded only when one is shown.
use nuah_kernel::*;
use serde_json::json;

pub struct AvatarPixijs3d;

impl Plugin for AvatarPixijs3d {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({
            "id": "@nuah/avatar-pixijs3d", "version": "0.1.0", "name": "Avatar generator: 3D characters", "namespaces": ["avatarpixi3d"], "runtime": "data",
            "description": "Little characters drawn live in 3D with PixiJS 3D",
            "requires": {"extension_points": ["avatars.generator@^1"]},
            "provides": [{"extension_point": "avatars.generator", "data": {}}],
            "browser": {"avatars.generator": "index.js"}
        }))
        .expect("the manifest of an avatar generator")
    }
    fn browser_files(&self) -> &'static [(&'static str, &'static [u8])] {
        include!("../browser/files.rs")
    }
}
