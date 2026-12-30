// SPDX-License-Identifier: Apache-2.0
//! The index of first-party plugins: what each one is, fills, defines, needs and how it is configured.
//! The setup wizard and the console read it to show what could be added; `registry.json` at the root of
//! the repository is this function's output (a test keeps them equal).

use nuah_kernel::Plugin;
use serde_json::{json, Value};
use std::sync::Arc;

/// Every plugin in this repository, with the crate that provides it.
pub fn plugins() -> Vec<(&'static str, Arc<dyn Plugin>)> {
    let mut v: Vec<(&'static str, Arc<dyn Plugin>)> = vec![
        ("nuah-prefs", Arc::new(nuah_prefs::Prefs)),
        ("nuah-proposals", Arc::new(nuah_proposals::Proposals)),
        ("nuah-runs", Arc::new(nuah_runs::Runs::default())),
        ("nuah-channels", Arc::new(nuah_channels::Channels)),
        ("nuah-entities", Arc::new(nuah_entities::Entities)),
        ("nuah-appearance", Arc::new(nuah_appearance::Appearance)),
        ("nuah-emoji", Arc::new(nuah_emoji::Emoji)),
        ("nuah-fonts", Arc::new(nuah_fonts::FontStore)),
        ("nuah-gifs", Arc::new(nuah_gifs::Gifs)),
        ("nuah-gifs-giphy", Arc::new(nuah_gifs_giphy::GifsGiphy)),
        ("nuah-link-analyzer", Arc::new(nuah_link_analyzer::LinkAnalyzer::default())),
        ("nuah-metric-prometheus", Arc::new(nuah_metric_prometheus::MetricPrometheus)),
        ("nuah-files", Arc::new(nuah_files::Files)),
        ("nuah-files", Arc::new(nuah_files::FilesDb)),
        ("nuah-docs", Arc::new(nuah_docs::Docs)),
        ("nuah-tasks", Arc::new(nuah_tasks::Tasks)),
        ("nuah-templates", Arc::new(nuah_templates::Templates)),
        ("nuah-templates-html", Arc::new(nuah_templates_html::TemplatesHtml)),
        ("nuah-templates-json-render", Arc::new(nuah_templates_json_render::TemplatesJsonRender)),
        ("nuah-avatars", Arc::new(nuah_avatars::Avatars)),
        ("nuah-avatar-pixelbot", Arc::new(nuah_avatar_pixelbot::AvatarPixelbot)),
        ("nuah-avatar-upload", Arc::new(nuah_avatar_upload::AvatarUpload)),
        ("nuah-avatar-orb", Arc::new(nuah_avatar_orb::AvatarOrb)),
        ("nuah-avatar-scene", Arc::new(nuah_avatar_scene::AvatarScene)),
        ("nuah-avatar-pixijs3d", Arc::new(nuah_avatar_pixijs3d::AvatarPixijs3d)),
        ("nuah-brands", Arc::new(nuah_brands::Brands)),
        ("nuah-actions", Arc::new(nuah_actions::Actions)),
        ("nuah-schedule", Arc::new(nuah_schedule::Schedule)),
        ("nuah-triggers", Arc::new(nuah_triggers::Triggers)),
        ("nuah-access", Arc::new(nuah_access::Access)),
        ("nuah-comments", Arc::new(nuah_comments::Comments)),
        ("nuah-history", Arc::new(nuah_history::History)),
        ("nuah-activity", Arc::new(nuah_activity::Activity)),
        ("nuah-sharing", Arc::new(nuah_sharing::Sharing::default())),
        ("nuah-export", Arc::new(nuah_export::Export)),
        ("nuah-github", Arc::new(nuah_github::Github)),
        ("nuah-github-app", Arc::new(nuah_github_app::GithubApp)),
        ("nuah-connections", Arc::new(nuah_connections::Connections)),
        ("nuah-connection-web-address", Arc::new(nuah_connection_web_address::WebAddress)),
        ("nuah-telegram", Arc::new(nuah_telegram::Telegram)),
        ("nuah-usage", Arc::new(nuah_usage::Usage)),
        ("nuah-usage", Arc::new(nuah_usage::Budgets)),
        ("nuah-ai-accounts", Arc::new(nuah_ai_accounts::AiAccounts)),
        ("nuah-ai-accounts", Arc::new(nuah_ai_accounts::VendorAnthropic)),
        ("nuah-ai-accounts", Arc::new(nuah_ai_accounts::VendorAnthropicCompatible)),
        ("nuah-ai-accounts", Arc::new(nuah_ai_accounts::VendorGemini)),
        ("nuah-ai-accounts", Arc::new(nuah_ai_accounts::VendorOpenRouter)),
        ("nuah-ai-accounts", Arc::new(nuah_ai_accounts::VendorOpenCodeGo)),
        ("nuah-pictures", Arc::new(nuah_pictures::Pictures)),
        ("nuah-pictures", Arc::new(nuah_pictures::PicturesVendor::default())),
        ("nuah-pictures", Arc::new(nuah_pictures::PictureStudio)),
        ("nuah-speech", Arc::new(nuah_speech::Speak)),
        ("nuah-speech", Arc::new(nuah_speech::Transcribe)),
        ("nuah-speech", Arc::new(nuah_speech::SpeakCompat)),
        ("nuah-speech", Arc::new(nuah_speech::TranscribeCompat)),
        ("nuah-websearch", Arc::new(nuah_websearch::WebSearch)),
        ("nuah-features", Arc::new(nuah_features::Features)),
        ("nuah-mcp", Arc::new(nuah_mcp::Mcp)),
        ("nuah-previews", Arc::new(nuah_previews::Previews::default())),
        ("nuah-editor", Arc::new(nuah_editor::Editor)),
        ("nuah-editor-basic", Arc::new(nuah_editor_basic::EditorBasic)),
        ("nuah-editor-image", Arc::new(nuah_editor_image::EditorImage)),
        ("nuah-editor-table", Arc::new(nuah_editor_table::EditorTable)),
        ("nuah-mermaid", Arc::new(nuah_mermaid::Mermaid)),
        ("nuah-code-editor", Arc::new(nuah_code_editor::CodeEditor)),
        ("nuah-monaco", Arc::new(nuah_monaco::Monaco)),
        ("nuah-excalidraw", Arc::new(nuah_excalidraw::Excalidraw)),
        ("nuah-notebook", Arc::new(nuah_notebook::Notebook)),
        ("nuah-python", Arc::new(nuah_python::Python)),
        ("nuah-egress", Arc::new(nuah_egress::Egress)),
        ("nuah-walls", Arc::new(nuah_walls::Walls)),
        ("nuah-wall-light", Arc::new(nuah_wall_light::WallLight)),
        ("nuah-runtimes", Arc::new(nuah_runtimes::Runtimes)),
        ("nuah-runtime-python", Arc::new(nuah_runtime_python::RuntimePython)),
        ("nuah-runtime-node", Arc::new(nuah_runtime_node::RuntimeNode)),
        ("nuah-package-store", Arc::new(nuah_package_store::PackageStore::default())),
        ("nuah-run-limits", Arc::new(nuah_run_limits::RunLimits::default())),
        ("nuah-code-runs", Arc::new(nuah_code_runs::CodeRuns::default())),
        ("nuah-service-secrets", Arc::new(nuah_service_secrets::ServiceSecrets)),
        ("nuah-lambdas", Arc::new(nuah_lambdas::Lambdas)),
        ("nuah-remote-code", Arc::new(nuah_remote_code::RemoteCode)),
        ("nuah-remote-lambdas", Arc::new(nuah_remote_lambdas::RemoteLambdas)),
    ];
    for k in nuah_channels::kind_plugins() {
        v.push(("nuah-channels", k));
    }
    for p in nuah_websearch::provider_plugins() {
        v.push(("nuah-websearch", p));
    }
    for t in nuah_appearance::themes() {
        v.push(("nuah-appearance", Arc::new(t)));
    }
    for f in nuah_fonts::font_sets() {
        v.push(("nuah-fonts", Arc::new(f)));
    }
    v
}

fn pick(m: &Value, key: &str) -> Value {
    m.get(key).cloned().unwrap_or(Value::Null)
}

pub fn index() -> Value {
    let mut entries: Vec<Value> = plugins()
        .into_iter()
        .map(|(krate, p)| {
            let m = serde_json::to_value(p.manifest()).expect("a manifest serializes");
            let kind = if m["fills"].is_string() {
                "adapter"
            } else if m["theme"].is_object() {
                "theme"
            } else if m["fonts"].is_object() {
                "font"
            } else {
                "plugin"
            };
            let ops: Vec<String> = m["operations"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
            json!({
                "id": m["id"], "version": m["version"], "name": pick(&m, "name"), "description": pick(&m, "description"),
                "crate": krate, "kind": kind, "fills": pick(&m, "fills"),
                "requires": pick(&m, "requires"), "provides": pick(&m, "provides"),
                "defines": m["defines"]["extension_points"].as_object().map(|o| o.keys().cloned().collect::<Vec<_>>()).unwrap_or_default(),
                "operations": ops, "settings_schema": pick(&m, "settings_schema"),
            })
        })
        .collect();
    entries.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    json!({"nuah": "0.5", "plugins": entries})
}
