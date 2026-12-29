// SPDX-License-Identifier: Apache-2.0
//! `@nuah/code-editor`: the place for an editor for code in a page. It only keeps the point `code_editor.editor`; an editor is a plugin of its
//! own, so another can take its place. What the page and the editor agree on is in `packages/code-editor`.
use nuah_kernel::*;
use serde_json::json;

pub struct CodeEditor;
impl Plugin for CodeEditor {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({
            "manifest": 2, "id": "@nuah/code-editor", "publisher": "nuah", "version": "0.1.0", "name": "Code editor", "namespaces": ["code_editor"], "runtime": "data",
            "description": "The place for an editor for code in a page; each editor is a plugin of its own",
            "defines": {"extension_points": {"code_editor.editor": {"policy": "many", "browser": true, "version": "1.0.0", "input": {"type": "object"},
                "description": "An editor for code: the languages it knows, and a Browser module whose default export has `edit` and `compare`, as `packages/code-editor` describes them. A page takes the first that knows the language, and shows a plain field when there is none",
                "data": {"type": "object", "additionalProperties": false, "required": ["languages"], "properties": {"languages": {"type": "array", "maxItems": 200, "items": {"type": "string", "minLength": 1, "maxLength": 40}}}}}}}
        }))
        .expect("a valid manifest")
    }
}
