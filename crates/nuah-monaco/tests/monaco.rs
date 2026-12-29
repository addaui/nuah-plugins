// SPDX-License-Identifier: Apache-2.0
use nuah_adapters::*;
use nuah_code_editor::CodeEditor;
use nuah_kernel::*;
use nuah_monaco::Monaco;
use std::sync::Arc;

#[test]
fn a_page_finds_the_editor_and_all_it_loads() {
    let list: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyRoles), Arc::new(StdClock), Arc::new(StdIds), Arc::new(CodeEditor), Arc::new(Monaco)];
    let enabled = list.iter().map(|p| p.manifest().id).collect();
    let core = Core::start(&Distribution { name: "t".into(), catalog: Catalog(list), profile: Profile { name: "t".into(), enabled, ..Default::default() } }).unwrap_or_else(|p| panic!("{p:#?}"));
    let found = core.browser_modules();
    assert_eq!((&found[0]["point"], &found[0]["data"]["languages"][0]), (&"code_editor.editor".into(), &"python".into()), "{found:?}");
    for f in ["index.js", "index.css", "editor.worker.js", "codicon.ttf"] {
        assert!(core.browser_file("@nuah/monaco", f).is_some(), "{f}");
    }
    assert!(Monaco.browser_files().iter().any(|(p, _)| p.starts_with("chunks/python-")));
}

/// The server forbids inline styles. The build changes the places where Monaco writes them, and stops when it does not know one.
#[test]
fn nothing_in_it_writes_an_inline_style() {
    for (name, bytes) in Monaco.browser_files().iter().filter(|(p, _)| p.ends_with(".js")) {
        let text = String::from_utf8_lossy(bytes);
        assert!(!text.contains("createElement(\"style\")") && !text.contains("setAttribute(\"style\""), "{name}");
    }
}
