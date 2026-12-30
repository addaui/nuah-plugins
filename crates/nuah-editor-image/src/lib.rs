// SPDX-License-Identifier: Apache-2.0
//! `@nuah/editor-image` ([ADR 0094]): pictures as an element plugin like any other: a file of the product with a description,
//! a caption and a width. No server code: its kind is data (`browser/kinds.json`) and its Browser module is embedded.
//!
//! [ADR 0094]: https://docs.addaui.com/nuah/adr/0094-the-editor-is-a-host-that-knows-no-feature-plugins-bring-elements-with-their-own-data-views-options-and-capabilities-an-element-names-its-plugin-and-keeps-a-fallback-another-plugin-may-open-it/

use nuah_kernel::*;
use serde_json::{json, Value};

const MODULE: &[u8] = include_bytes!("../browser/index.js");
const KINDS: &str = include_str!("../browser/kinds.json");

pub struct EditorImage;
impl Plugin for EditorImage {
    fn manifest(&self) -> Manifest {
        let kinds: Value = serde_json::from_str(KINDS).expect("kinds.json is JSON");
        serde_json::from_value(json!({
            "id": "@nuah/editor-image", "version": "0.1.0", "name": "Pictures", "namespaces": ["editorimage"], "runtime": "data",
            "description": "Pictures with a description, a caption and a width",
            "requires": {"extension_points": ["editor.element@^1"]},
            "provides": [{"extension_point": "editor.element", "data": kinds}],
            "browser": {"editor.element": "index.js"}
        }))
        .expect("the picture plugin's manifest")
    }
    fn browser_files(&self) -> &'static [(&'static str, &'static [u8])] {
        &[("index.js", MODULE)]
    }
}
