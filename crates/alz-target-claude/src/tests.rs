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

// ---- shell commands on Windows (spec §7.6 "Shell-command rules." and §8.1, decision-50) ----

fn text_of(value: &alz_adapter::JsonValue) -> Option<String> {
    if let alz_adapter::JsonValue::Text(text) = value {
        Some(text.clone())
    } else {
        None
    }
}

fn texts_of(value: Option<&alz_adapter::JsonValue>) -> Vec<String> {
    if let Some(alz_adapter::JsonValue::Array(items)) = value {
        items.iter().filter_map(text_of).collect()
    } else {
        Vec::new()
    }
}

fn permission_list(model: &Model, list: &str) -> Vec<String> {
    let output = ClaudeAdapter::new().render(model, &Context::default());
    let Some(alz_adapter::JsonValue::Object(settings)) = settings_of(&output) else {
        return Vec::new();
    };
    if let Some(alz_adapter::JsonValue::Object(permissions)) = settings.get("permissions") {
        texts_of(permissions.get(list))
    } else {
        Vec::new()
    }
}

fn with_rules(allow: &[&str], ask: &[&str], deny: &[&str]) -> Model {
    let own = |list: &[&str]| list.iter().map(|rule| (*rule).to_owned()).collect();
    let mut model = Model::new(claude());
    model.permissions.allow = own(allow);
    model.permissions.ask = own(ask);
    model.permissions.deny = own(deny);
    model
}

#[test]
fn a_bash_deny_rule_adds_one_bare_powershell_deny_after_the_rules() {
    let model = with_rules(
        &[],
        &[],
        &["bash:git push*", "read:.env*", "bash:cargo publish*"],
    );
    assert_eq!(
        permission_list(&model, "deny"),
        [
            "Bash(git push*)",
            "Read(.env*)",
            "Bash(cargo publish*)",
            "PowerShell"
        ]
    );
}

#[test]
fn a_bare_bash_deny_also_adds_the_powershell_deny() {
    let model = with_rules(&[], &[], &["bash"]);
    assert_eq!(permission_list(&model, "deny"), ["Bash", "PowerShell"]);
}

#[test]
fn bash_allow_and_ask_rules_are_never_written_for_powershell() {
    let model = with_rules(
        &["bash:mise run *", "bash"],
        &["bash:git commit*"],
        &["bash:git push*"],
    );
    assert_eq!(
        permission_list(&model, "allow"),
        ["Bash(mise run *)", "Bash"]
    );
    assert_eq!(permission_list(&model, "ask"), ["Bash(git commit*)"]);
    assert_eq!(
        permission_list(&model, "deny"),
        ["Bash(git push*)", "PowerShell"]
    );
}

#[test]
fn without_a_bash_deny_there_is_no_powershell_entry() {
    let model = with_rules(&["bash:mise run *"], &["bash:git push*"], &["read:.env*"]);
    assert_eq!(permission_list(&model, "allow"), ["Bash(mise run *)"]);
    assert_eq!(permission_list(&model, "ask"), ["Bash(git push*)"]);
    assert_eq!(permission_list(&model, "deny"), ["Read(.env*)"]);
    assert_eq!(
        permission_list(&with_rules(&[], &[], &[]), "deny"),
        Vec::<String>::new()
    );
}

#[test]
fn a_rule_of_another_tool_is_written_once() {
    let model = with_rules(&[], &[], &["read:.env*", "mcp__x", "web_fetch"]);
    assert_eq!(
        permission_list(&model, "deny"),
        ["Read(.env*)", "mcp__x", "WebFetch"]
    );
}

fn hook_on(tools: &[&str], paths: &[&str]) -> Model {
    let mut hook = alz_adapter::Hook::new(
        "guard",
        alz_adapter::HookEvent::Neutral(alz_adapter::NeutralEvent::PreTool),
        alz_adapter::HookRun::Command("guard".to_owned()),
        layer("acme"),
    );
    hook.matcher = alz_adapter::HookMatch::Neutral {
        tools: tools.iter().map(|tool| (*tool).to_owned()).collect(),
        paths: paths.iter().map(|path| (*path).to_owned()).collect(),
    };
    hook_model(hook)
}

fn hook_model(hook: alz_adapter::Hook) -> Model {
    let mut model = Model::new(claude());
    model.hooks = vec![hook];
    model
}

/// The matcher and the `if` of each handler of the one `PreToolUse` group.
fn pre_tool_group(model: &Model) -> (Option<String>, Vec<Option<String>>) {
    let output = ClaudeAdapter::new().render(model, &Context::default());
    let Some(alz_adapter::JsonValue::Object(settings)) = settings_of(&output) else {
        panic!("settings.json is written for a hook");
    };
    let Some(alz_adapter::JsonValue::Object(hooks)) = settings.get("hooks") else {
        panic!("hooks");
    };
    let Some(alz_adapter::JsonValue::Array(groups)) = hooks.get("PreToolUse") else {
        panic!("PreToolUse");
    };
    let [alz_adapter::JsonValue::Object(group)] = groups.as_slice() else {
        panic!("one group");
    };
    let matcher = group.get("matcher").and_then(text_of);
    let Some(alz_adapter::JsonValue::Array(handlers)) = group.get("hooks") else {
        panic!("handlers");
    };
    let conditions = handlers
        .iter()
        .map(|handler| {
            if let alz_adapter::JsonValue::Object(handler) = handler {
                handler.get("if").and_then(text_of)
            } else {
                None
            }
        })
        .collect();
    (matcher, conditions)
}

#[test]
fn a_hook_on_bash_keeps_the_bash_matcher() {
    let (matcher, conditions) = pre_tool_group(&hook_on(&["bash"], &[]));
    assert_eq!(matcher.as_deref(), Some("Bash"));
    assert_eq!(conditions, [None]);
}

#[test]
fn a_hook_on_read_and_bash_with_paths_has_a_handler_per_tool_and_path() {
    let (matcher, conditions) = pre_tool_group(&hook_on(&["read", "bash"], &["a/*", "b/*"]));
    assert_eq!(matcher.as_deref(), Some("Read|Bash"));
    assert_eq!(
        conditions,
        ["Read(a/*)", "Read(b/*)", "Bash(a/*)", "Bash(b/*)"].map(|rule| Some(rule.to_owned()))
    );
}

#[test]
fn a_hook_on_another_tool_keeps_its_matcher() {
    let (matcher, _) = pre_tool_group(&hook_on(&["read", "mcp__x"], &[]));
    assert_eq!(matcher.as_deref(), Some("Read|mcp__x"));
}

#[test]
fn a_native_matcher_is_written_as_the_layer_wrote_it() {
    let mut hook = alz_adapter::Hook::new(
        "guard",
        alz_adapter::HookEvent::Native {
            target: claude(),
            event: "PreToolUse".to_owned(),
        },
        alz_adapter::HookRun::Command("guard".to_owned()),
        layer("acme"),
    );
    hook.matcher = alz_adapter::HookMatch::Native("Bash".to_owned());
    let (matcher, conditions) = pre_tool_group(&hook_model(hook));
    assert_eq!(matcher.as_deref(), Some("Bash"));
    assert_eq!(conditions, [None]);
}

#[test]
fn an_agent_with_bash_keeps_bash_alone() {
    assert_eq!(super::tools::tool("bash"), "Bash");
}

fn borrowed(list: &[String]) -> Vec<&str> {
    list.iter().map(String::as_str).collect()
}

proptest! {
    /// Spec §8.1 **Shell commands on Windows.**: the deny list is the rules written one for one,
    /// followed by exactly one bare `PowerShell` when some rule is a `bash` rule, and nothing else
    /// is written for `PowerShell`, in any list.
    #[test]
    fn the_powershell_deny_is_there_exactly_when_a_bash_deny_is(
        deny in proptest::collection::vec("(bash|read|mcp__x|bash:[a-z* ]{1,8}|read:[a-z.*]{1,6})", 0..8),
        allow in proptest::collection::vec("(bash|bash:[a-z* ]{1,8}|read)", 0..4),
    ) {
        let model = with_rules(&borrowed(&allow), &borrowed(&allow), &borrowed(&deny));
        let written = permission_list(&model, "deny");
        let has_bash = deny.iter().any(|rule| rule == "bash" || rule.starts_with("bash:"));
        let powershell = written.iter().filter(|rule| rule.starts_with("PowerShell")).count();
        prop_assert_eq!(powershell, usize::from(has_bash));
        prop_assert_eq!(written.len(), deny.len() + usize::from(has_bash));
        prop_assert_eq!(written.last().is_some_and(|rule| rule == "PowerShell"), has_bash);
        for list in ["allow", "ask"] {
            prop_assert_eq!(
                permission_list(&model, list).iter().filter(|rule| rule.starts_with("PowerShell")).count(),
                0
            );
        }
    }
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
