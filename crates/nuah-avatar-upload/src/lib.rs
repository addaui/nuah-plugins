// SPDX-License-Identifier: Apache-2.0
//! A picture you upload, with a ring that shows what is happening (Numas ADR 0162): a generator that is only a Browser module.
use nuah_kernel::*;
use serde_json::json;

pub struct AvatarUpload;

impl Plugin for AvatarUpload {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({
            "id": "@nuah/avatar-upload", "version": "0.1.0", "name": "Avatar generator: your picture", "namespaces": ["avatarupload"], "runtime": "data",
            "description": "A picture you upload, with a ring that shows what is happening",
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
