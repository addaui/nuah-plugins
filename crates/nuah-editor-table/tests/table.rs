// SPDX-License-Identifier: Apache-2.0
use nuah_adapters::*;
use nuah_editor::Editor;
use nuah_editor_table::EditorTable;
use nuah_kernel::*;
use serde_json::json;
use std::sync::Arc;

#[test]
fn the_module_is_embedded_and_its_kinds_match() {
    let m = EditorTable.manifest();
    assert_eq!(m.runtime, Runtime::Data);
    assert_eq!(m.class().class, PluginClass::Feature, "{:?}", m.class().reasons);
    let list: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyRoles), Arc::new(StdClock), Arc::new(StdIds), Arc::new(Editor), Arc::new(EditorTable)];
    let enabled = ["@nuah/db-memory", "@nuah/auth-local", "@nuah/policy-roles", "@nuah/clock-system", "@nuah/ids-random", "@nuah/editor", "@nuah/editor-table"].map(String::from).to_vec();
    let core = Core::start(&Distribution { name: "t".into(), catalog: Catalog(list), profile: Profile { name: "t".into(), enabled, ..Default::default() } }).unwrap_or_else(|p| panic!("{p:#?}"));
    let out = core.call_as(&Identity::new("p", "p", &["member"]), "editor.elements", json!({}), None).unwrap().output;
    assert_eq!(out["kinds"][0]["kind"], "@nuah/editor-table/table");
    assert_eq!(out["kinds"][0]["nodes"], json!(["table", "tableRow", "tableHeader", "tableCell"]));
    let (bytes, _) = core.browser_file("@nuah/editor-table", "index.js").unwrap();
    let text = String::from_utf8_lossy(bytes);
    // the engine is the editor's: the module carries no copy of its own
    assert!(text.contains("__nuahShared") && text.len() < 100_000, "{}", text.len());
}
