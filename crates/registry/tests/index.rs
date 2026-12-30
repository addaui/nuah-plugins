// SPDX-License-Identifier: Apache-2.0
//! `registry.json` is what `registry::index()` says, and every plugin in it passes the checks a plugin must.

use nuah_kernel::setup::settings_annotation_problems;

#[test]
fn the_checked_in_index_is_current() {
    let have: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../registry.json")).expect("registry.json exists")).expect("it is JSON");
    assert_eq!(have, registry::index(), "run `cargo run -p registry > registry.json`");
}

#[test]
fn ids_are_unique_and_settings_are_annotated() {
    let all = registry::plugins();
    let mut ids: Vec<String> = all.iter().map(|(_, p)| p.manifest().id).collect();
    ids.sort();
    let n = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), n, "a plugin id appears twice");
    for (_, p) in &all {
        let m = p.manifest();
        let problems = settings_annotation_problems(&m.settings_schema);
        assert!(problems.is_empty(), "{}: {problems:?}", m.id);
    }
}

/// A plugin that only fills a point names the point at a version, never the plugin that defines it (Nuah ADR 0095, BIND-02): whoever
/// offers that point will do. One that also calls the other plugin by name, hears its events or reads its data needs that very plugin.
#[test]
fn a_plugin_that_only_fills_a_point_does_not_name_who_defines_it() {
    let all: Vec<_> = registry::plugins().into_iter().map(|(_, p)| p.manifest()).collect();
    let mut wrong = vec![];
    for m in &all {
        for dep in m.requires.plugins.iter().filter_map(|d| all.iter().find(|o| &o.id == d)) {
            let fills = m.provides.iter().any(|p| dep.defines.extension_points.contains_key(&p.extension_point));
            let by_name = m.requires.capabilities.iter().any(|c| c.starts_with(&format!("call:{}:", dep.id)))
                || m.data.reads.keys().any(|c| dep.data.collections.contains(c))
                || m.listeners.iter().any(|l| l.on.iter().any(|e| dep.events.contains_key(e)));
            if fills && !by_name {
                wrong.push(format!("{} names {}", m.id, dep.id));
            }
        }
        for p in m.provides.iter().filter(|p| !p.optional && !m.defines.extension_points.contains_key(&p.extension_point)) {
            if !m.requires.extension_points.iter().any(|r| r.starts_with(&format!("{}@", p.extension_point))) {
                wrong.push(format!("{} does not say which version of {} it fills", m.id, p.extension_point));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The index says it holds every plugin of this repository, so a crate with a plugin that is not in it is an omission.
#[test]
fn every_crate_with_a_plugin_is_in_the_index() {
    let there: std::collections::BTreeSet<&str> = registry::plugins().iter().map(|(krate, _)| *krate).collect();
    let mut missing = vec![];
    for dir in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/..")).unwrap().flatten() {
        let name = dir.file_name().to_string_lossy().to_string();
        let src = dir.path().join("src");
        let has = std::fs::read_dir(&src).into_iter().flatten().flatten().any(|f| std::fs::read_to_string(f.path()).is_ok_and(|s| s.contains("impl Plugin for")));
        if has && !there.contains(name.as_str()) {
            missing.push(name);
        }
    }
    missing.sort();
    assert!(missing.is_empty(), "{missing:?}");
}

/// The class of every plugin here (ADR 0080), written down. The Core works it out from the Manifest; this table fails when a change
/// to a plugin (a new capability, a Port, a setting for the operator) moves it to the other side without anyone meaning it.
#[test]
fn the_class_of_every_plugin_is_the_one_written_down() {
    use nuah_kernel::PluginClass::{Feature, Platform};
    let expected = [
        ("@nuah/prefs", Feature),
        ("@nuah/runs", Platform),
        ("@nuah/entities", Feature),
        ("@nuah/appearance", Feature),
        ("@nuah/emoji", Feature),
        ("@nuah/fonts", Platform),
        ("@nuah/gifs", Feature),
        ("@nuah/gifs-giphy", Feature),
        ("@nuah/link-analyzer", Platform),
        ("@nuah/metric-prometheus", Platform),
        ("@nuah/files", Platform),
        ("@nuah/files-db", Feature),
        ("@nuah/tasks", Feature),
        ("@nuah/templates", Feature),
        ("@nuah/templates-html", Feature),
        ("@nuah/templates-json-render", Feature),
        ("@nuah/channels", Feature),
        ("@nuah/channel-inbox", Feature),
        ("@nuah/channel-telegram", Platform),
        ("@nuah/channel-whatsapp", Platform),
        ("@nuah/channel-slack", Platform),
        ("@nuah/channel-discord", Platform),
        ("@nuah/channel-sms", Platform),
        ("@nuah/channel-webhook", Platform),
        ("@nuah/avatars", Feature),
        ("@nuah/avatar-pixelbot", Feature),
        ("@nuah/avatar-upload", Feature),
        ("@nuah/avatar-orb", Feature),
        ("@nuah/avatar-scene", Feature),
        ("@nuah/avatar-pixijs3d", Feature),
        ("@nuah/brands", Platform),
        ("@nuah/actions", Feature),
        ("@nuah/access", Feature),
        ("@nuah/comments", Feature),
        ("@nuah/history", Feature),
        ("@nuah/docs", Feature),
        ("@nuah/proposals", Feature),
        ("@nuah/activity", Feature),
        ("@nuah/sharing", Feature),
        ("@nuah/export", Feature),
        ("@nuah/github", Platform),
        ("@nuah/github-app", Platform),
        ("@nuah/connections", Feature),
        ("@nuah/connection-web-address", Platform),
        ("@nuah/usage", Feature),
        ("@nuah/budgets", Platform),
        ("@nuah/ai-accounts", Platform),
        ("@nuah/ai-vendor-anthropic-compatible", Feature),
        ("@nuah/ai-vendor-gemini", Feature),
        ("@nuah/ai-vendor-openrouter", Feature),
        ("@nuah/ai-vendor-opencode-go", Feature),
        ("@nuah/ai-vendor-anthropic", Feature),
        ("@nuah/pictures", Feature),
        ("@nuah/pictures-vendor", Platform),
        ("@nuah/picture-studio", Feature),
        ("@nuah/speak", Feature),
        ("@nuah/transcribe", Feature),
        ("@nuah/speak-compat", Platform),
        ("@nuah/transcribe-compat", Platform),
        ("@nuah/schedule", Platform),
        ("@nuah/triggers", Platform),
        ("@nuah/websearch", Feature),
        ("@nuah/websearch-tavily", Platform),
        ("@nuah/websearch-brave", Platform),
        ("@nuah/websearch-exa", Platform),
        ("@nuah/websearch-parallel", Platform),
        ("@nuah/features", Platform),
        ("@nuah/mcp", Feature),
        ("@nuah/previews", Platform),
        ("@nuah/editor", Feature),
        ("@nuah/editor-basic", Feature),
        ("@nuah/editor-image", Feature),
        ("@nuah/editor-table", Feature),
        ("@nuah/mermaid", Feature),
        ("@nuah/code-editor", Feature),
        ("@nuah/monaco", Feature),
        ("@nuah/excalidraw", Feature),
        ("@nuah/notebook", Feature),
        ("@nuah/python", Feature),
        ("@nuah/egress", Platform),
        ("@nuah/walls", Feature),
        ("@nuah/wall-light", Platform),
        ("@nuah/runtimes", Feature),
        ("@nuah/runtime-python", Feature),
        ("@nuah/runtime-node", Feature),
        ("@nuah/package-store", Platform),
        ("@nuah/run-limits", Feature),
        ("@nuah/code-runs", Platform),
        ("@nuah/service-secrets", Platform),
        ("@nuah/lambdas", Platform),
        ("@nuah/remote-code", Platform),
        ("@nuah/remote-lambdas", Platform),
    ];
    let mut seen = vec![];
    for (_, p) in registry::plugins() {
        let m = p.manifest();
        let c = m.class();
        // every theme and every font set is data: a feature, so they are not listed one by one
        let want = if m.id.starts_with("@nuah/theme-") || m.id.starts_with("@nuah/fonts-") { Feature } else { expected.iter().find(|(id, _)| *id == m.id).unwrap_or_else(|| panic!("{} has no entry in the class table", m.id)).1 };
        assert_eq!(c.class, want, "{}: {:?}", m.id, c.reasons);
        seen.push(m.id);
    }
    for (id, _) in expected {
        assert!(seen.iter().any(|s| s == id), "{id} is in the class table but not in the registry");
    }
}
