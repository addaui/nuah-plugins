// SPDX-License-Identifier: Apache-2.0
//! `@nuah/editor-table` ([ADR 0094]): tables as an element plugin like any other: rows, columns, a header row and one alignment a column,
//! which is what Markdown can say. No server code: its kind is data (`browser/kinds.json`) and its Browser module is embedded.
//!
//! [ADR 0094]: https://docs.addaui.com/nuah/adr/0094-the-editor-is-a-host-that-knows-no-feature-plugins-bring-elements-with-their-own-data-views-options-and-capabilities-an-element-names-its-plugin-and-keeps-a-fallback-another-plugin-may-open-it/

use nuah_kernel::*;
use serde_json::{json, Value};

const MODULE: &[u8] = include_bytes!("../browser/index.js");
const KINDS: &str = include_str!("../browser/kinds.json");

pub struct EditorTable;
impl Plugin for EditorTable {
    fn manifest(&self) -> Manifest {
        let kinds: Value = serde_json::from_str(KINDS).expect("kinds.json is JSON");
        serde_json::from_value(json!({
            "id": "@nuah/editor-table", "version": "0.1.0", "name": "Tables", "namespaces": ["editortable"], "runtime": "data",
            "description": "Tables with a header row and aligned columns",
            "requires": {"extension_points": ["editor.element@^1"]},
            "provides": [{"extension_point": "editor.element", "data": kinds}],
            "browser": {"editor.element": "index.js"}
        }))
        .expect("the table plugin's manifest")
    }
    fn browser_files(&self) -> &'static [(&'static str, &'static [u8])] {
        &[("index.js", MODULE)]
    }
}
