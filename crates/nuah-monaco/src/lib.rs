// SPDX-License-Identifier: Apache-2.0
//! `@nuah/monaco`: Monaco, the editor of VS Code, for the point `code_editor.editor`. Client only: its Browser module, with the worker that
//! compares two texts and the languages it loads when they are needed, is embedded (`browser/files.rs`, written by `packages/monaco`). It
//! asks no other site for anything.
use nuah_kernel::*;
use serde_json::json;

const FILES: &[(&str, &[u8])] = include!("../browser/files.rs");

pub struct Monaco;
impl Plugin for Monaco {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({
            "manifest": 2, "id": "@nuah/monaco", "publisher": "nuah", "version": "0.1.0", "name": "Monaco", "namespaces": ["monaco"], "runtime": "data",
            "description": "Monaco, the editor of VS Code: write code, and compare two texts",
            "requires": {"extension_points": ["code_editor.editor@^1"]},
            "provides": [{"extension_point": "code_editor.editor", "data": {"languages": ["python", "typescript", "javascript"]}}],
            "browser": {"code_editor.editor": "index.js"}
        }))
        .expect("a valid manifest")
    }
    fn browser_files(&self) -> &'static [(&'static str, &'static [u8])] {
        FILES
    }
}
