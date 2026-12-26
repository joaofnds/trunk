mod layers;
mod packages;

use layers::depends_on_none_of;
use packages::{
    declared_with_prefix, features_that_enable_test_util, members,
    shipped_dependencies_with_test_util,
};

const TAURI: &[&str] = &["tauri"];
const HIGHLIGHTERS: &[&str] = &["syntect", "two-face"];

depends_on_none_of! {
    the_git_plumbing_depends_on_no_tauri_crate: "trunk-git" declares none of TAURI;
    the_git_plumbing_depends_on_no_highlighter: "trunk-git" declares none of HIGHLIGHTERS;
    the_review_domain_depends_on_no_tauri_crate: "trunk-review" declares none of TAURI;
    the_review_domain_depends_on_no_highlighter: "trunk-review" declares none of HIGHLIGHTERS;
    the_repository_watch_depends_on_no_tauri_crate: "trunk-watch" declares none of TAURI;
}

#[test]
fn no_shipped_dependency_turns_the_test_affordances_on() {
    let found: Vec<String> = members()
        .iter()
        .flat_map(shipped_dependencies_with_test_util)
        .collect();

    assert!(
        found.is_empty(),
        "declare these as dev-dependencies: {found:?}"
    );
}

#[test]
fn no_other_feature_turns_the_test_affordances_on() {
    let found: Vec<String> = members()
        .iter()
        .flat_map(features_that_enable_test_util)
        .collect();

    assert!(
        found.is_empty(),
        "these features enable test-util: {found:?}"
    );
}
