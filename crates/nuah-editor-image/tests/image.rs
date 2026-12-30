// SPDX-License-Identifier: Apache-2.0
use nuah_adapters::*;
use nuah_editor::Editor;
use nuah_editor_image::EditorImage;
use nuah_kernel::*;
use serde_json::json;
use std::sync::Arc;

#[test]
fn the_module_is_embedded_and_its_kinds_match() {
    let m = EditorImage.manifest();
    assert_eq!(m.runtime, Runtime::Data);
    assert_eq!(m.class().class, PluginClass::Feature, "{:?}", m.class().reasons);
    let list: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyRoles), Arc::new(StdClock), Arc::new(StdIds), Arc::new(Editor), Arc::new(EditorImage)];
    let enabled = ["@nuah/db-memory", "@nuah/auth-local", "@nuah/policy-roles", "@nuah/clock-system", "@nuah/ids-random", "@nuah/editor", "@nuah/editor-image"].map(String::from).to_vec();
    let core = Core::start(&Distribution { name: "t".into(), catalog: Catalog(list), profile: Profile { name: "t".into(), enabled, ..Default::default() } }).unwrap_or_else(|p| panic!("{p:#?}"));
    let out = core.call_as(&Identity::new("p", "p", &["member"]), "editor.elements", json!({}), None).unwrap().output;
    assert_eq!(out["kinds"][0]["kind"], "@nuah/editor-image/image");
    assert!(core.browser_file("@nuah/editor-image", "index.js").is_some());
    // a picture that is a program is not taken
    assert!(!out["kinds"][0]["accepts"].to_string().contains("svg"));
}
