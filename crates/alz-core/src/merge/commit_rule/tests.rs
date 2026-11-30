//! The commit identity rule (§7.12 "Each person's own identity", acceptance test 33): who wins
//! when `each-person` meets a named identity, and the laws of that merge, over in-memory stacks
//! whose layers lie outside the repository except the ones a test names.

use proptest::collection::vec;
use proptest::prelude::{Just, Strategy, prop_assert, prop_assert_eq, prop_oneof, proptest};

use super::CommitRule;
use crate::diagnostic::Diagnostics;
use crate::layer::Visibility;
use crate::merge::Merging;
use crate::merge::testing::{layer_from_yaml, lines, merged_placed};
use crate::stack::ResolvedLayer;

const OWNER: &str = "commit_identity:\n  name: Owner Example\n  email: owner@example.com\n";
const CLIENT: &str = "commit_identity:\n  name: Owner Example\n  email: owner@client.example\n";
const EACH: &str = "commit_identity: each-person\n";

fn layer(name: &str, kind: &str, visibility: &str, extra: &str) -> ResolvedLayer {
    layer_from_yaml(
        &format!("name: {name}\nkind: {kind}\nvisibility: {visibility}\n{extra}"),
        &[],
    )
}

/// The rule of a stack that built; a stack with errors has no merged model and no rule.
fn rule_of(found: &Merging) -> CommitRule<'_> {
    found
        .merged()
        .expect("a stack without errors")
        .commit_rule()
}

fn layer_of(rule: &CommitRule<'_>) -> Option<String> {
    rule.origin().map(|origin| origin.layer().to_string())
}

#[test]
fn each_person_in_the_repo_layer_wins_over_the_named_identity_of_the_first_layer() {
    let found = merged_placed(
        vec![
            layer("personal", "personal", "public", OWNER),
            layer("repo", "repo", "private", EACH),
        ],
        &["repo"],
    );
    let rule = rule_of(&found);
    assert!(matches!(rule, CommitRule::EachPerson { .. }), "{rule:?}");
    assert_eq!(layer_of(&rule).as_deref(), Some("repo"));
}

#[test]
fn each_person_in_an_earlier_layer_still_wins_over_a_later_client_identity() {
    let found = merged_placed(
        vec![
            layer("team", "team", "public", EACH),
            layer("client", "client", "private", CLIENT),
        ],
        &[],
    );
    let rule = rule_of(&found);
    assert!(matches!(rule, CommitRule::EachPerson { .. }), "{rule:?}");
    assert_eq!(layer_of(&rule).as_deref(), Some("team"));
}

#[test]
fn the_most_specific_layer_that_declares_each_person_is_the_declaring_one() {
    let found = merged_placed(
        vec![
            layer("first", "personal", "public", EACH),
            layer("group", "group", "private", EACH),
            layer("repo", "repo", "private", ""),
        ],
        &["repo"],
    );
    assert_eq!(layer_of(&rule_of(&found)).as_deref(), Some("group"));
}

#[test]
fn a_named_identity_alone_is_the_named_rule_and_no_declaration_is_no_rule() {
    let named = merged_placed(vec![layer("personal", "personal", "public", OWNER)], &[]);
    assert!(matches!(rule_of(&named), CommitRule::Named { .. }));
    let none = merged_placed(vec![layer("personal", "personal", "public", "")], &[]);
    assert_eq!(rule_of(&none), CommitRule::None);
}

#[test]
fn a_refused_named_identity_is_still_an_error_next_to_each_person() {
    // A group layer may not declare a named identity (§7.12); `each-person` does not excuse it.
    let found = merged_placed(
        vec![
            layer("personal", "personal", "public", EACH),
            layer("group", "group", "private", OWNER),
        ],
        &[],
    );
    assert!(found.merged().is_none());
    assert_eq!(
        lines(&found),
        [
            "error [identity] group:layer.yaml: layer 'group' cannot declare commit_identity: its kind is 'group', not 'client'. Only the first layer, or one private layer with kind: client outside the repository, may"
        ]
    );
}

#[test]
fn two_client_layers_with_named_identities_still_conflict_next_to_each_person() {
    let found = merged_placed(
        vec![
            layer("personal", "personal", "public", EACH),
            layer("client-a", "client", "private", OWNER),
            layer("client-b", "client", "private", CLIENT),
        ],
        &[],
    );
    assert!(found.merged().is_none());
    assert_eq!(lines(&found).len(), 1, "{:?}", lines(&found));
}

#[test]
fn a_layer_inside_the_repository_may_declare_each_person_in_any_kind_and_visibility() {
    for (kind, visibility) in [
        ("repo", "private"),
        ("group", "public"),
        ("personal", "confidential"),
    ] {
        let found = merged_placed(vec![layer("inner", kind, visibility, EACH)], &["inner"]);
        assert!(
            matches!(rule_of(&found), CommitRule::EachPerson { .. }),
            "{kind}"
        );
        assert!(lines(&found).is_empty(), "{kind}");
    }
}

// ---- the laws ----

/// What a layer of a generated stack declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Declares {
    Nothing,
    Named,
    EachPerson,
}

#[derive(Debug, Clone, Copy)]
struct Spec {
    kind: &'static str,
    visibility: Visibility,
    inside: bool,
    declares: Declares,
}

fn spec() -> impl Strategy<Value = Spec> {
    (
        prop_oneof![
            Just("personal"),
            Just("client"),
            Just("group"),
            Just("repo")
        ],
        prop_oneof![
            Just(Visibility::Public),
            Just(Visibility::Private),
            Just(Visibility::Confidential)
        ],
        proptest::bool::ANY,
        prop_oneof![
            Just(Declares::Nothing),
            Just(Declares::Named),
            Just(Declares::EachPerson)
        ],
    )
        .prop_map(|(kind, visibility, inside, declares)| Spec {
            kind,
            visibility,
            inside,
            declares,
        })
}

/// One to five layers, with visibilities in the order a stack needs (§3.1).
fn specs() -> impl Strategy<Value = Vec<Spec>> {
    vec(spec(), 1..6).prop_map(|mut specs| {
        specs.sort_by_key(|spec| spec.visibility);
        specs
    })
}

fn word(visibility: Visibility) -> &'static str {
    match visibility {
        Visibility::Public => "public",
        Visibility::Private => "private",
        Visibility::Confidential => "confidential",
    }
}

fn build(specs: &[Spec]) -> Merging {
    let layers = specs
        .iter()
        .enumerate()
        .map(|(index, spec)| {
            let extra = match spec.declares {
                Declares::Nothing => "",
                Declares::Named => OWNER,
                Declares::EachPerson => EACH,
            };
            layer(
                &format!("layer-{index}"),
                spec.kind,
                word(spec.visibility),
                extra,
            )
        })
        .collect();
    let inside: Vec<String> = specs
        .iter()
        .enumerate()
        .filter(|(_, spec)| spec.inside)
        .map(|(index, _)| format!("layer-{index}"))
        .collect();
    let inside: Vec<&str> = inside.iter().map(String::as_str).collect();
    merged_placed(layers, &inside)
}

fn diagnostics_of(found: &Merging) -> &Diagnostics {
    found.diagnostics()
}

/// The stack with every `each-person` declaration left out.
fn without_each_person(specs: &[Spec]) -> Vec<Spec> {
    specs
        .iter()
        .map(|spec| Spec {
            declares: match spec.declares {
                Declares::EachPerson => Declares::Nothing,
                kept @ (Declares::Nothing | Declares::Named) => kept,
            },
            ..*spec
        })
        .collect()
}

fn last_each_person(specs: &[Spec]) -> Option<usize> {
    specs
        .iter()
        .rposition(|spec| spec.declares == Declares::EachPerson)
}

proptest! {
    /// L1, absorption: whenever the stack builds, a stack with an `each-person` declaration has
    /// the rule `EachPerson` of the last such layer, whatever else it declares.
    #[test]
    fn each_person_wins_over_every_named_identity_in_any_order(specs in specs()) {
        let found = build(&specs);
        if let (Some(merged), Some(last)) = (found.merged(), last_each_person(&specs)) {
            let expected = format!("layer-{last}");
            match merged.commit_rule() {
                CommitRule::EachPerson { origin } => {
                    prop_assert_eq!(origin.layer().as_str(), expected.as_str());
                }
                other @ (CommitRule::None | CommitRule::Named { .. }) => {
                    prop_assert!(false, "not each-person: {other:?}");
                }
            }
        }
    }

    /// L2, conservativity: without `each-person` the rule is today's: the named winner, or none.
    #[test]
    fn without_each_person_the_rule_is_the_named_winner_or_none(specs in specs()) {
        let found = build(&without_each_person(&specs));
        if let Some(merged) = found.merged() {
            let named = merged.commit_identity().declared();
            match (merged.commit_rule(), named.winner()) {
                (CommitRule::Named { origin, identity }, Some((layer, value))) => {
                    prop_assert_eq!(origin.layer(), layer);
                    prop_assert_eq!(identity, value);
                }
                (CommitRule::None, None) => {}
                (rule, winner) => prop_assert!(false, "{rule:?} against {winner:?}"),
            }
        }
    }

    /// L3, free to declare: an `each-person` declaration never adds a diagnostic.
    #[test]
    fn each_person_never_adds_a_diagnostic(specs in specs()) {
        prop_assert_eq!(
            diagnostics_of(&build(&specs)).to_string(),
            diagnostics_of(&build(&without_each_person(&specs))).to_string()
        );
    }

    /// L4, idempotence: one more `each-person` before the last one changes nothing.
    #[test]
    fn one_more_each_person_before_the_last_changes_nothing(specs in specs()) {
        if let Some(last) = last_each_person(&specs) {
            let more: Vec<Spec> = specs
                .iter()
                .enumerate()
                .map(|(index, spec)| Spec {
                    declares: if index < last && spec.declares == Declares::Nothing {
                        Declares::EachPerson
                    } else {
                        spec.declares
                    },
                    ..*spec
                })
                .collect();
            let (before, after) = (build(&specs), build(&more));
            prop_assert_eq!(
                diagnostics_of(&before).to_string(),
                diagnostics_of(&after).to_string()
            );
            prop_assert_eq!(
                before.merged().map(|merged| layer_of(&merged.commit_rule())),
                after.merged().map(|merged| layer_of(&merged.commit_rule()))
            );
        }
    }
}
