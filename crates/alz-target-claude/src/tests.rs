//! The Claude adapter on a model built by hand (spec §8.0, §8.1): what needs no merge. The adapter
//! on whole stacks, with the golden files of the fixtures, is tested in `alz-core`, which owns the
//! merge that makes a model from layers.

use alz_adapter::{Adapter, Content, Context, Mode, Model, TargetId};
use proptest::prelude::{prop_assert_eq, proptest};

use super::{ClaudeAdapter, is_model_value, neutral_permission_mode, neutral_tool};

fn claude() -> TargetId {
    TargetId::try_from("claude").expect("a target id")
}

#[test]
fn the_descriptor_names_the_claude_target_and_the_files_it_owns() {
    let adapter = ClaudeAdapter::new();
    let descriptor = adapter.descriptor();
    assert_eq!(descriptor.target, claude());
    assert_eq!(
        descriptor.adopted_files,
        [".claude/settings.json", ".mcp.json"]
    );
    assert!(
        descriptor
            .managed_folders
            .contains(&".claude/agents".to_owned())
    );
}

#[test]
fn an_empty_model_still_writes_claude_md_with_the_import_of_agents_md() {
    let output = ClaudeAdapter::new().render(&Model::new(claude()), &Context::default());
    let file = output
        .files
        .iter()
        .find(|file| file.path == "CLAUDE.md")
        .expect("CLAUDE.md is always written");
    let Content::Markdown(markdown) = &file.content else {
        panic!("CLAUDE.md is Markdown");
    };
    assert_eq!(markdown.body, "@AGENTS.md");
}

#[test]
fn a_neutral_tool_has_one_native_name_and_the_reverse_finds_it() {
    assert_eq!(neutral_tool("WebFetch"), Some("web_fetch"));
    assert_eq!(neutral_tool("mcp__server__tool"), None);
    assert_eq!(neutral_tool("read"), None);
}

#[test]
fn a_native_permission_mode_is_the_neutral_one_and_manual_is_default() {
    assert_eq!(
        neutral_permission_mode("acceptEdits"),
        Some(Mode::AcceptEdits)
    );
    assert_eq!(neutral_permission_mode("manual"), Some(Mode::Default));
    assert_eq!(neutral_permission_mode("yolo"), None);
}

#[test]
fn a_model_value_is_a_name_or_a_claude_id() {
    assert!(is_model_value("opus") && is_model_value("claude-opus-4.1"));
    assert!(!is_model_value("claude-") && !is_model_value("gpt-5") && !is_model_value("Claude-x"));
}

// ---- the project memory store (spec §7.14 "Wiring each target") ----

const STORE: &str = "~/.local/share/agent-layerz/memory/acme/billing-api/";

fn settings_of(output: &alz_adapter::Output) -> Option<&alz_adapter::JsonValue> {
    output
        .files
        .iter()
        .find(|file| file.path == ".claude/settings.json")
        .and_then(|file| match &file.content {
            Content::Json(value) => Some(value),
            Content::Markdown(_) | Content::Toml(_) | Content::Bytes(_) => None,
        })
}

fn layer(name: &str) -> alz_adapter::LayerName {
    alz_adapter::LayerName::try_from(name).expect("a layer name")
}

fn reading_outside(layers: &[&str]) -> Model {
    let [first, rest @ ..] = layers else {
        panic!("a layer sets the floor field");
    };
    let set_by = rest.iter().fold(
        alz_adapter::SettingLayers::new(layer(first)),
        |set_by, name| set_by.and(layer(name)),
    );
    let mut model = Model::new(claude());
    model.permissions.floor_fields = vec![alz_adapter::FloorField::BlockReadsOutside];
    model.security.floor_fields = vec![alz_adapter::FloorFieldItem::new(
        alz_adapter::FloorField::BlockReadsOutside,
        set_by,
    )];
    model
}

#[test]
fn with_a_memory_directory_settings_json_names_it_as_auto_memory_directory() {
    let context = Context::default().with_memory_directory(STORE);
    let output = ClaudeAdapter::new().render(&Model::new(claude()), &context);
    let Some(alz_adapter::JsonValue::Object(settings)) = settings_of(&output) else {
        panic!("settings.json is written when a store is named");
    };
    assert_eq!(
        settings.entries().collect::<Vec<_>>(),
        [(
            "autoMemoryDirectory",
            &alz_adapter::JsonValue::Text(STORE.to_owned())
        )]
    );
    assert_eq!(output.diagnostics, Vec::new());
}

#[test]
fn without_a_memory_directory_an_empty_model_writes_no_settings_json() {
    let output = ClaudeAdapter::new().render(&Model::new(claude()), &Context::default());
    assert!(settings_of(&output).is_none());
}

#[test]
fn a_layer_that_sets_the_block_reads_floor_with_memory_gets_one_warning_naming_it() {
    let context = Context::default().with_memory_directory(STORE);
    let output = ClaudeAdapter::new().render(&reading_outside(&["personal", "acme"]), &context);
    let warnings: Vec<_> = output
        .diagnostics
        .iter()
        .map(|found| {
            (
                found.level,
                found.code.as_str(),
                found
                    .file
                    .as_ref()
                    .map(|source| format!("{}:{}", source.layer.as_str(), source.path)),
            )
        })
        .collect();
    assert_eq!(
        warnings,
        [
            (
                alz_adapter::Level::Warning,
                "claude-memory",
                Some("personal:permissions.yaml".to_owned())
            ),
            (
                alz_adapter::Level::Warning,
                "claude-memory",
                Some("acme:permissions.yaml".to_owned())
            ),
        ]
    );
    // The key is still written: only the person's own settings can choose a folder in that case.
    let settings = settings_of(&output).expect("settings.json");
    assert!(matches!(settings, alz_adapter::JsonValue::Object(entries)
            if entries.get("autoMemoryDirectory").is_some()));
}

#[test]
fn the_block_reads_floor_without_memory_gets_no_warning() {
    let output = ClaudeAdapter::new().render(&reading_outside(&["personal"]), &Context::default());
    assert_eq!(output.diagnostics, Vec::new());
}

#[test]
fn memory_with_the_other_floor_fields_gets_no_warning() {
    let mut model = reading_outside(&["personal"]);
    model.security.floor_fields = vec![alz_adapter::FloorFieldItem::new(
        alz_adapter::FloorField::BlockWritesOutside,
        alz_adapter::SettingLayers::new(layer("personal")),
    )];
    let context = Context::default().with_memory_directory(STORE);
    let output = ClaudeAdapter::new().render(&model, &context);
    assert_eq!(output.diagnostics, Vec::new());
}

proptest! {
    #[test]
    fn rendering_is_deterministic(name in "[a-z]{1,8}") {
        let target = TargetId::try_from(name.as_str()).expect("a target id");
        let model = Model::new(target);
        let adapter = ClaudeAdapter::new();
        let first = adapter.render(&model, &Context::default());
        let second = adapter.render(&model, &Context::default());
        prop_assert_eq!(first, second);
    }
}
