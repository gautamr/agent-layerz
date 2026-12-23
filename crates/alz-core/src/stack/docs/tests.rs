//! Tests of the `docs` section of the stack manifest (spec §5.2 "The docs section"): the defaults,
//! each rule of the field list refused with its key path and never the value, and the guarantee
//! that only the repository's own manifest sets it.

use crate::layer::LayerMeta;
use crate::schema::SchemaErrors;
use crate::stack::Manifest;
use crate::stack::docs::{
    AllowEntry, DocsPath, DocsRole, DocsSection, FrontMatterKey, HistoryTemplate, RuleId,
};
use crate::yaml::{Node, YamlText, parse};

const STACK: &str = "stack:\n  - source: path:./.layer\n";

fn tree(document: &str) -> Node {
    let text = YamlText::from_bytes(document.as_bytes()).expect("the test document is text");
    parse(&text).expect("the test document is YAML")
}

fn read(docs: &str) -> Result<Manifest, SchemaErrors> {
    Manifest::from_yaml(&tree(&format!("{STACK}docs:\n{docs}")))
}

fn section(docs: &str) -> DocsSection {
    read(docs)
        .expect("a valid manifest")
        .docs()
        .cloned()
        .expect("a docs section")
}

fn messages(docs: &str) -> Vec<String> {
    read(docs)
        .expect_err("the docs section breaks the spec")
        .iter()
        .map(|error| error.message().to_string())
        .collect()
}

fn printed(docs: &str) -> String {
    read(docs)
        .expect_err("the docs section breaks the spec")
        .manifest_diagnostics()
        .to_string()
}

fn folders(section: &DocsSection) -> Vec<&str> {
    section.folders().iter().map(DocsPath::as_str).collect()
}

fn scalar(code_point: u32) -> char {
    char::from_u32(code_point).expect("a Unicode scalar value")
}

// ---- defaults ----

#[test]
fn a_docs_section_with_only_a_role_has_the_defaults_of_the_spec() {
    let docs = section("  role: repo\n");
    assert_eq!(docs.role(), DocsRole::Repo);
    assert_eq!(folders(&docs), ["docs"]);
    assert_eq!(
        docs.front_matter_keys()
            .iter()
            .map(FrontMatterKey::as_str)
            .collect::<Vec<_>>(),
        ["created", "last-reviewed", "owner"]
    );
    assert_eq!(
        docs.history_ids()
            .iter()
            .map(HistoryTemplate::text)
            .collect::<Vec<_>>(),
        ["task-<n>"]
    );
    assert_eq!(docs.ignore(), []);
    assert_eq!(docs.sources().folder().as_str(), "sources");
    assert_eq!(docs.sources().manifest().as_str(), "MANIFEST.md");
    assert_eq!(docs.sources().checksums().as_str(), "SHA256SUMS");
    assert_eq!(docs.allow(), []);
}

#[test]
fn the_example_of_the_spec_with_every_field_is_accepted() {
    let docs = section(
        "  role: repo
  folders: [docs]
  front_matter: [status]
  history_ids: [\"T-<n>\"]
  ignore: [\"docs/api/generated/**\"]
  sources:
    folder: sources
    manifest: MANIFEST.md
    checksums: SHA256SUMS
  allow:
    - path: docs/domain/order-history.md
      rules: [DOC104]
      reason: the domain has an order history; the heading names it, not the doc's past
",
    );
    assert_eq!(docs.allow().len(), 1);
    assert_eq!(
        docs.allow().first().map(AllowEntry::rules),
        Some(&[RuleId::HistoryHeading][..])
    );
    assert_eq!(
        docs.history_ids()
            .iter()
            .map(HistoryTemplate::text)
            .collect::<Vec<_>>(),
        ["task-<n>", "T-<n>"]
    );
    assert_eq!(docs.front_matter_keys().len(), 4);
}

#[test]
fn a_hub_role_is_read() {
    assert_eq!(section("  role: hub\n").role(), DocsRole::Hub);
}

#[test]
fn a_null_docs_counts_as_absent_and_an_explicitly_empty_folder_list_stays_empty() {
    let manifest = Manifest::from_yaml(&tree(&format!("{STACK}docs:\n"))).expect("null docs");
    assert_eq!(manifest.docs(), None);
    assert_eq!(
        folders(&section("  role: repo\n  folders: []\n")),
        Vec::<&str>::new()
    );
    assert_eq!(folders(&section("  role: repo\n  folders: ~\n")), ["docs"]);
}

// ---- AC 1: each rule refused with the spec's error ----

#[test]
fn an_unknown_key_in_docs_sources_or_an_allow_entry_is_refused_as_an_unknown_field() {
    assert_eq!(
        messages("  role: repo\n  colour: red\n"),
        ["unknown field 'colour' in docs"]
    );
    assert_eq!(
        messages("  role: repo\n  sources:\n    path: x\n"),
        ["unknown field 'path' in docs.sources"]
    );
    assert_eq!(
        messages(
            "  role: repo\n  allow:\n    - path: a.md\n      rules: [DOC104]\n      reason: r\n      why: x\n"
        ),
        ["unknown field 'why' in docs.allow[0]"]
    );
}

#[test]
fn a_missing_role_and_an_unknown_role_are_refused_naming_docs_role() {
    assert_eq!(messages("  folders: [docs]\n"), ["docs.role is required"]);
    assert_eq!(
        messages("  role: team\n"),
        ["docs.role must be hub or repo"]
    );
    assert_eq!(messages("  role: Hub\n"), ["docs.role must be hub or repo"]);
}

#[test]
fn a_folder_outside_the_repository_is_refused_naming_the_entry_and_not_the_path() {
    let cases = [
        "../elsewhere",
        "docs/../../elsewhere",
        "a/../b",
        "..\\\\elsewhere",
        "/zzabs",
        "~/docs",
        "\\\\\\\\srv\\\\share",
        ".",
        "./",
        "",
        "  ",
    ];
    for path in cases {
        let text = messages(&format!("  role: repo\n  folders: [\"{path}\"]\n"));
        assert_eq!(text.len(), 1, "{path:?}: {text:?}");
        assert!(
            text[0].starts_with("docs.folders[0] must "),
            "{path:?}: {text:?}"
        );
        assert!(
            !text[0].contains("elsewhere") && !text[0].contains("zzabs"),
            "{text:?}"
        );
    }
}

#[test]
fn a_docs_path_is_normalised_like_the_workspace_hub_and_a_path_with_a_control_character_is_refused()
{
    assert_eq!(
        folders(&section(
            "  role: repo\n  folders: [\"docs\\\\api\\\\\", \"./guides//\"]\n"
        )),
        ["docs/api", "guides"]
    );
    assert_eq!(
        messages("  role: repo\n  folders: [\"do\\ncs\"]\n"),
        ["docs.folders[0] must not hold a control or format character"]
    );
    let bidi = format!(
        "  role: repo\n  sources:\n    folder: \"a{}b\"\n",
        scalar(0x202e)
    );
    assert_eq!(
        messages(&bidi),
        ["docs.sources.folder must not hold a control or format character"]
    );
}

#[test]
fn a_windows_drive_a_colon_in_a_segment_and_a_device_path_are_refused_without_printing_the_value() {
    let not_relative = "must be relative to the repository: not absolute and not starting with '~' or a drive letter and ':'";
    let colon = "must not hold a ':' (a stream name, or a drive anywhere but at the start)";
    let cases = [
        ("C:/zzx", not_relative),
        ("C:\\\\zzx", not_relative),
        ("c:zzx", not_relative),
        ("\\\\\\\\?\\\\C:\\\\zzx", not_relative),
        ("docs/zza:b", colon),
        ("docs:zzstream", colon),
        ("a/b:/c", colon),
    ];
    for (path, rule) in cases {
        let text = messages(&format!("  role: repo\n  folders: [\"{path}\"]\n"));
        assert_eq!(text, [format!("docs.folders[0] {rule}")], "{path:?}");
        assert!(!text[0].contains("zz"), "{path:?}: {text:?}");
    }
    for field in [
        "sources:\n    folder",
        "allow:\n    - rules: [DOC104]\n      reason: ok\n      path",
    ] {
        let text = messages(&format!("  role: repo\n  {field}: \"C:/zzx\"\n"));
        assert_eq!(text.len(), 1, "{field:?}: {text:?}");
        assert!(
            text[0].contains("must be relative to the repository"),
            "{text:?}"
        );
        assert!(!text[0].contains("zz"), "{text:?}");
    }
}

#[test]
fn a_duplicate_folder_is_dropped_after_the_case_folding_of_the_spec() {
    assert_eq!(
        folders(&section(
            "  role: repo\n  folders: [docs, Docs, \"docs/\", guides]\n"
        )),
        ["docs", "guides"]
    );
}

fn many(count: usize, item: impl Fn(usize) -> String) -> String {
    (0..count).map(item).collect::<Vec<_>>().join(", ")
}

#[test]
fn a_list_over_its_limit_is_refused_naming_the_list() {
    let docs = |field: &str, count: usize, item: &dyn Fn(usize) -> String| {
        format!("  role: repo\n  {field}: [{}]\n", many(count, item))
    };
    let folder = |n: usize| format!("d{n}");
    assert_eq!(section(&docs("folders", 64, &folder)).folders().len(), 64);
    assert_eq!(
        messages(&docs("folders", 65, &folder)),
        ["docs.folders must hold at most 64 entries"]
    );
    assert_eq!(
        messages(&docs("front_matter", 33, &|n| format!("k{n}"))),
        ["docs.front_matter must hold at most 32 entries"]
    );
    assert_eq!(
        messages(&docs("history_ids", 17, &|n| format!("\"P{n}-<n>\""))),
        ["docs.history_ids must hold at most 16 entries"]
    );
    assert_eq!(
        section(&docs("ignore", 256, &|n| format!("g{n}")))
            .ignore()
            .len(),
        256
    );
    assert_eq!(
        messages(&docs("ignore", 257, &|n| format!("g{n}"))),
        ["docs.ignore must hold at most 256 entries"]
    );
}

#[test]
fn an_invalid_glob_is_refused_naming_the_entry() {
    assert_eq!(
        messages("  role: repo\n  ignore: [\"docs/**\", \"\", \"  \"]\n"),
        [
            "docs.ignore[1] must be a glob of 1 to 512 characters that is not blank, with no control or format character",
            "docs.ignore[2] must be a glob of 1 to 512 characters that is not blank, with no control or format character"
        ]
    );
    assert_eq!(
        messages("  role: repo\n  ignore: [1]\n"),
        ["docs.ignore[0] must be text; put the value in quotes to keep it as text"]
    );
}

#[test]
fn an_invalid_id_pattern_is_refused_naming_the_entry_and_the_listed_task_template_changes_nothing()
{
    for template in [
        "<n>",
        "T-<n>-<n>",
        "T-\\\\d+",
        "T <n>",
        "T-",
        "T-<N>",
        "<n>T-",
        "T-<n> ",
        "T:<n>",
    ] {
        let text = messages(&format!("  role: repo\n  history_ids: [\"{template}\"]\n"));
        assert_eq!(text.len(), 1, "{template:?}: {text:?}");
        assert!(
            text[0].starts_with("docs.history_ids[0] must be a history id template"),
            "{text:?}"
        );
    }
    let too_long = "a".repeat(33);
    assert_eq!(
        messages(&format!(
            "  role: repo\n  history_ids: [\"{too_long}<n>\"]\n"
        ))
        .len(),
        1
    );
    let longest = "a".repeat(32);
    assert_eq!(
        section(&format!(
            "  role: repo\n  history_ids: [\"{longest}<n>\"]\n"
        ))
        .history_ids()
        .len(),
        2
    );
    let again = section(
        "  role: repo\n  history_ids: [\"task-<n>\", \"TASK-<n>\", \"T-<n>\", \"t-<n>\", \"#/._-<n>\"]\n",
    );
    assert_eq!(
        again
            .history_ids()
            .iter()
            .map(HistoryTemplate::text)
            .collect::<Vec<_>>(),
        ["task-<n>", "T-<n>", "#/._-<n>"]
    );
}

#[test]
fn a_front_matter_key_must_be_a_lower_case_name_and_a_required_key_listed_again_changes_nothing() {
    for key in ["Status", "1x", "a b", "", "a.b", "é"] {
        let text = messages(&format!("  role: repo\n  front_matter: [\"{key}\"]\n"));
        assert_eq!(text.len(), 1, "{key:?}");
        assert!(
            text[0].starts_with("docs.front_matter[0] must be a key name"),
            "{text:?}"
        );
    }
    let too_long = format!("a{}", "b".repeat(64));
    assert_eq!(
        messages(&format!("  role: repo\n  front_matter: [{too_long}]\n")).len(),
        1
    );
    let docs = section("  role: repo\n  front_matter: [owner, status, created, status, ref]\n");
    assert_eq!(
        docs.front_matter_keys()
            .iter()
            .map(FrontMatterKey::as_str)
            .collect::<Vec<_>>(),
        ["created", "last-reviewed", "owner", "status", "ref"]
    );
}

#[test]
fn a_sources_file_name_must_be_one_plain_name_that_differs_from_the_other_and_from_gitignore() {
    for name in ["a/b", "a\\\\b", ".", "..", "", "a\\tb"] {
        let text = messages(&format!(
            "  role: repo\n  sources:\n    manifest: \"{name}\"\n"
        ));
        assert_eq!(text.len(), 1, "{name:?}: {text:?}");
        assert!(
            text[0].starts_with("docs.sources.manifest must be one file name"),
            "{text:?}"
        );
    }
    let long = "a".repeat(256);
    assert_eq!(
        messages(&format!(
            "  role: repo\n  sources:\n    checksums: {long}\n"
        ))
        .len(),
        1
    );
    let longest = "a".repeat(255);
    assert_eq!(
        section(&format!(
            "  role: repo\n  sources:\n    checksums: {longest}\n"
        ))
        .sources()
        .checksums()
        .as_str(),
        longest
    );
    let alike = "must be another file than the other sources file name (names are compared ignoring ASCII case)";
    assert_eq!(
        messages("  role: repo\n  sources:\n    manifest: sums\n    checksums: SUMS\n"),
        [format!("docs.sources.checksums {alike}")]
    );
    assert_eq!(
        messages("  role: repo\n  sources:\n    manifest: SHA256SUMS\n"),
        [format!("docs.sources.manifest {alike}")]
    );
    let gitignore = "must not be '.gitignore' (names are compared ignoring ASCII case)";
    assert_eq!(
        messages("  role: repo\n  sources:\n    checksums: .GitIgnore\n"),
        [format!("docs.sources.checksums {gitignore}")]
    );
    assert_eq!(
        messages("  role: repo\n  sources:\n    manifest: .gitignore\n"),
        [format!("docs.sources.manifest {gitignore}")]
    );
}

#[test]
fn an_allow_entry_without_a_reason_is_refused_naming_docs_allow_reason() {
    assert_eq!(
        messages("  role: repo\n  allow:\n    - path: a.md\n      rules: [DOC104]\n"),
        ["docs.allow[0].reason is required"]
    );
    assert_eq!(
        messages(
            "  role: repo\n  allow:\n    - path: a.md\n      rules: [DOC104]\n      reason: ok\n    - path: b.md\n      rules: [DOC104]\n"
        ),
        ["docs.allow[1].reason is required"]
    );
}

#[test]
fn an_allow_reason_that_is_blank_long_or_not_plain_text_is_refused() {
    let entry = |reason: &str| {
        format!(
            "  role: repo\n  allow:\n    - path: a.md\n      rules: [DOC104]\n      reason: {reason}\n"
        )
    };
    let rule = "docs.allow[0].reason must be text of 1 to 500 characters that is not blank, with no control or format character";
    let zero_width = format!("\"a{}b\"", scalar(0x200b));
    let too_long = format!("\"{}\"", "x".repeat(501));
    for reason in [
        "\"\"",
        "\"   \"",
        "\"two\\nlines\"",
        zero_width.as_str(),
        too_long.as_str(),
    ] {
        assert_eq!(messages(&entry(reason)), [rule], "{reason:?}");
    }
    let longest = format!("\"{}\"", "é".repeat(500));
    assert_eq!(section(&entry(&longest)).allow().len(), 1);
}

#[test]
fn allow_rules_must_be_a_non_empty_list_of_catalogue_ids() {
    let entry = |rules: &str| {
        format!(
            "  role: repo\n  allow:\n    - path: a.md\n      rules: {rules}\n      reason: ok\n"
        )
    };
    let unknown = |index: usize| {
        format!(
            "docs.allow[0].rules[{index}] must be a rule id of the catalogue: DOC101 to DOC108, DOC201, DOC202 or DOC901 to DOC904"
        )
    };
    assert_eq!(
        messages(&entry("[DOC104, DOC999, doc104]")),
        [unknown(1), unknown(2)]
    );
    assert_eq!(
        messages(&entry("[]")),
        ["docs.allow[0].rules must list at least one rule id"]
    );
    assert_eq!(
        messages("  role: repo\n  allow:\n    - path: a.md\n      reason: ok\n"),
        ["docs.allow[0].rules is required"]
    );
    assert_eq!(
        messages("  role: repo\n  allow:\n    - rules: [DOC104]\n      reason: ok\n"),
        ["docs.allow[0].path is required"]
    );
    let every = RuleId::ALL.map(RuleId::as_str).join(", ");
    assert_eq!(
        section(&entry(&format!("[{every}, DOC104]")))
            .allow()
            .first()
            .map(|entry| entry.rules().len()),
        Some(14)
    );
}

#[test]
fn the_catalogue_ids_are_the_fourteen_of_the_spec() {
    assert_eq!(
        RuleId::ALL.map(RuleId::as_str),
        [
            "DOC101", "DOC102", "DOC103", "DOC104", "DOC105", "DOC106", "DOC107", "DOC108",
            "DOC201", "DOC202", "DOC901", "DOC902", "DOC903", "DOC904"
        ]
    );
}

#[test]
fn a_docs_path_that_starts_inside_git_is_refused_whatever_its_case() {
    for path in [".git", ".GIT/hooks", ".Git/info", ".git/docs"] {
        assert_eq!(
            messages(&format!("  role: repo\n  folders: [\"{path}\"]\n")),
            ["docs.folders[0] must not start with '.git' (names are compared ignoring case)"],
            "{path}"
        );
    }
    assert_eq!(
        section("  role: repo\n  folders: [docs/.git, .github, git]\n")
            .folders()
            .len(),
        3
    );
}

#[test]
fn an_allow_path_must_be_a_docs_path() {
    assert_eq!(
        messages(
            "  role: repo\n  allow:\n    - path: ../x.md\n      rules: [DOC104]\n      reason: ok\n"
        ),
        ["docs.allow[0].path must stay inside the repository: no '..' segment"]
    );
}

#[test]
fn a_second_allow_entry_that_names_a_rule_for_the_same_path_is_refused_naming_the_second() {
    let docs = "  role: repo
  allow:
    - path: docs/a.md
      rules: [DOC104, DOC102]
      reason: one
    - path: docs/b.md
      rules: [DOC104]
      reason: another path
    - path: Docs/A.md
      rules: [DOC103, DOC102]
      reason: the same path, folded
";
    assert_eq!(
        messages(docs),
        [
            "docs.allow[2] must not allow a rule that an earlier entry already allows for the same path"
        ]
    );
    let other_rules = "  role: repo
  allow:
    - path: docs/a.md
      rules: [DOC104]
      reason: one
    - path: docs/a.md
      rules: [DOC102]
      reason: other rule, same path
";
    assert_eq!(section(other_rules).allow().len(), 2);
}

#[test]
fn an_allow_list_over_256_entries_is_refused() {
    let docs = |count: usize| {
        format!(
            "  role: repo\n  allow:\n{}",
            (0..count)
                .map(|n| format!("    - {{path: f{n}.md, rules: [DOC104], reason: r}}\n"))
                .collect::<Vec<_>>()
                .concat()
        )
    };
    assert_eq!(section(&docs(256)).allow().len(), 256);
    assert_eq!(
        messages(&docs(257)),
        ["docs.allow must hold at most 256 entries"]
    );
}

#[test]
fn every_problem_of_the_section_is_reported_at_once_in_document_order() {
    let text = messages(
        "  role: nobody\n  folders: [\"../x\"]\n  history_ids: [\"<n>\"]\n  ignore: [\"\"]\n",
    );
    assert_eq!(
        text,
        [
            "docs.role must be hub or repo".to_owned(),
            "docs.folders[0] must stay inside the repository: no '..' segment".to_owned(),
            "docs.history_ids[0] must be a history id template: a prefix of 1 to 32 letters, digits or '-', '_', '.', '#', '/', then '<n>' at the end".to_owned(),
            "docs.ignore[0] must be a glob of 1 to 512 characters that is not blank, with no control or format character".to_owned(),
        ]
    );
}

#[test]
fn a_field_of_the_wrong_type_is_refused_naming_the_field() {
    assert_eq!(
        messages("  role: repo\n  folders: docs\n"),
        ["docs.folders must be a list"]
    );
    assert_eq!(
        messages("  role: repo\n  sources: x\n"),
        ["docs.sources must be a mapping"]
    );
    assert_eq!(
        messages("  role: repo\n  allow: x\n"),
        ["docs.allow must be a list"]
    );
    assert_eq!(messages("  role: [repo]\n"), ["docs.role must be text"]);
    let not_a_mapping = Manifest::from_yaml(&tree(&format!("{STACK}docs: repo\n")))
        .expect_err("a docs that is not a mapping");
    assert_eq!(
        not_a_mapping
            .iter()
            .map(|error| error.message().to_string())
            .collect::<Vec<_>>(),
        ["docs must be a mapping"]
    );
}

#[test]
fn an_error_is_a_manifest_error_at_layer_yaml_with_a_position_and_never_prints_the_value() {
    let line = printed("  role: repo\n  folders: [\"../secretplace\"]\n");
    assert_eq!(
        line,
        "error [manifest] layer.yaml:5:13: docs.folders[0] must stay inside the repository: no '..' segment\n"
    );
    for docs in [
        "  role: topsecretrole\n",
        "  role: repo\n  ignore: [\"\"]\n  history_ids: [topsecret]\n  front_matter: [Topsecret]\n",
        "  role: repo\n  sources: {manifest: \"topsecret/x\"}\n  allow: [{path: topsecret/../x, rules: [TOPSECRET], reason: \"\"}]\n",
    ] {
        assert!(!printed(docs).contains("opsecret"), "{}", printed(docs));
    }
}

// ---- AC 2: a manifest without a docs section ----

#[test]
fn a_manifest_without_a_docs_section_has_none_and_reads_as_before() {
    let plain = Manifest::from_yaml(&tree(STACK)).expect("a manifest");
    assert_eq!(plain.docs(), None);
    let null = Manifest::from_yaml(&tree(&format!("{STACK}docs: ~\n"))).expect("a manifest");
    assert_eq!(null, plain);
}

// ---- AC 3: only the repository's own layer.yaml sets docs ----

#[test]
fn docs_in_a_layers_layer_yaml_is_refused_as_an_unknown_field() {
    let errors = LayerMeta::from_yaml(&tree(
        "name: shop\nkind: client\nvisibility: private\ndocs:\n  role: repo\n",
    ))
    .expect_err("a layer cannot set docs");
    assert_eq!(
        errors
            .iter()
            .map(|error| error.message().to_string())
            .collect::<Vec<_>>(),
        ["unknown field 'docs'"]
    );
}

#[test]
fn a_layer_yaml_with_both_stack_and_docs_is_a_stack_manifest_and_not_a_layer() {
    let errors = LayerMeta::from_yaml(&tree(&format!("{STACK}docs:\n  role: repo\n")))
        .expect_err("a stack manifest is no layer");
    assert_eq!(
        errors
            .iter()
            .map(|error| error.message().to_string())
            .collect::<Vec<_>>(),
        ["this file has a 'stack' field, so it is a repository's stack manifest and not a layer"]
    );
}

// ---- plain names on every platform, limits ----

const SEGMENT_RULE: &str = "must not have a segment with leading or trailing white space, ending in '.', or named like a Windows device (CON, PRN, AUX, NUL, COM1 to COM9, LPT1 to LPT9, CONIN$, CONOUT$)";
const FILE_NAME_RULE: &str = "must be one file name of 1 to 255 bytes: no '/', '\\', ':', control or format character, no leading or trailing white space, not ending in '.', and not a Windows device name such as CON or NUL";

#[test]
fn a_docs_path_segment_that_is_not_the_same_on_every_platform_is_refused() {
    let cases = [
        "docs/zz.",
        "zz./docs",
        "docs/zz ",
        " zz/docs",
        "docs/ zz",
        "docs/CON",
        "docs/con.txt",
        "NUL",
        "Aux.md/x",
        "docs/com1",
        "docs/COM9.log",
        "docs/lpt5",
        "docs/LPT9.x.y",
        "docs/CONIN$",
        "docs/conout$.txt",
        "docs/con .txt",
    ];
    for path in cases {
        let text = messages(&format!("  role: repo\n  folders: [\"{path}\"]\n"));
        assert_eq!(
            text,
            [format!("docs.folders[0] {SEGMENT_RULE}")],
            "{path:?}"
        );
    }
    for path in [
        "docs/console",
        "docs/com0",
        "docs/com10",
        "docs/lpt",
        ".github/docs",
        "a.b/c",
        "docs/nul-x",
    ] {
        assert_eq!(
            folders(&section(&format!(
                "  role: repo\n  folders: [\"{path}\"]\n"
            ))),
            [path],
            "{path:?}"
        );
    }
}

#[test]
fn a_docs_path_is_at_most_1024_bytes_and_each_segment_at_most_255() {
    let folder = |path: &str| format!("  role: repo\n  folders: [\"{path}\"]\n");
    let too_long = "must be at most 1024 bytes, each segment at most 255";
    let segment_255 = "a".repeat(255);
    assert_eq!(
        folders(&section(&folder(&segment_255))),
        [segment_255.as_str()]
    );
    assert_eq!(
        messages(&folder(&"a".repeat(256))),
        [format!("docs.folders[0] {too_long}")]
    );
    let five = |last: usize| {
        let mut segments = vec!["a".repeat(204); 4];
        segments.push("a".repeat(last));
        segments.join("/")
    };
    assert_eq!(five(204).len(), 1024);
    assert_eq!(folders(&section(&folder(&five(204)))), [five(204).as_str()]);
    assert_eq!(five(205).len(), 1025);
    assert_eq!(
        messages(&folder(&five(205))),
        [format!("docs.folders[0] {too_long}")]
    );
}

#[test]
fn a_sources_file_name_is_refused_for_a_colon_a_trailing_dot_white_space_or_a_device_name() {
    let manifest = |name: &str| format!("  role: repo\n  sources:\n    manifest: \"{name}\"\n");
    for name in [
        "a:b",
        "C:x",
        "c:",
        "x::$DATA",
        "SHA256SUMS:x",
        "zz.",
        " zz",
        "zz ",
        "CON",
        "nul.md",
        "Lpt1.txt",
        "COM3",
        "CONOUT$",
    ] {
        assert_eq!(
            messages(&manifest(name)),
            [format!("docs.sources.manifest {FILE_NAME_RULE}")],
            "{name:?}"
        );
    }
    for name in ["MANIFEST.md", ".manifest", "console.md", "a.b", "com10"] {
        assert_eq!(
            section(&manifest(name)).sources().manifest().as_str(),
            name,
            "{name:?}"
        );
    }
}

#[test]
fn a_sources_name_with_a_colon_cannot_dodge_the_clash_check() {
    assert_eq!(
        messages("  role: repo\n  sources:\n    checksums: \"SHA256SUMS:x\"\n"),
        [format!("docs.sources.checksums {FILE_NAME_RULE}")]
    );
}

#[test]
fn an_ignore_glob_is_at_most_512_characters_and_holds_no_control_or_format_character() {
    let glob = |text: &str| format!("  role: repo\n  ignore: [\"{text}\"]\n");
    let rule = "must be a glob of 1 to 512 characters that is not blank, with no control or format character";
    let longest = "é".repeat(512);
    assert_eq!(section(&glob(&longest)).ignore().len(), 1);
    assert_eq!(
        messages(&glob(&"é".repeat(513))),
        [format!("docs.ignore[0] {rule}")]
    );
    let bidi = format!("a{}b", scalar(0x202e));
    let zero_width = format!("a{}b", scalar(0x200b));
    for text in ["a\\nb", "a\\tb", bidi.as_str(), zero_width.as_str()] {
        assert_eq!(
            messages(&glob(text)),
            [format!("docs.ignore[0] {rule}")],
            "{text:?}"
        );
    }
}
