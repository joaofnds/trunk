//! Every case is listed with a summary and in docs/fixtures.md, and has an oracle test,
//! which also checks that each repository a person opens carries its document.

use trunk_fixtures::cases::CASES;

#[test]
fn every_case_has_a_summary() {
    let without: Vec<&str> = CASES
        .iter()
        .filter(|case| case.summary.trim().is_empty())
        .map(|case| case.name)
        .collect();

    assert_eq!(without, Vec::<&str>::new());
}

/// The oracle suite checks each case's build for its documents, so a case without a
/// test there would ship a repository nobody checked.
#[test]
fn every_case_has_an_oracle_test() {
    let suite = include_str!("oracle.rs");
    let missing: Vec<&str> = CASES
        .iter()
        .map(|case| case.name)
        .filter(|name| !suite.contains(&format!("assert_matches_oracle(\"{name}\")")))
        .collect();

    assert!(
        missing.is_empty(),
        "cases without a test in tests/oracle.rs: {missing:?}"
    );
}

#[test]
fn every_case_is_listed_in_the_catalogue_document() {
    let doc = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/fixtures.md");
    let text =
        std::fs::read_to_string(&doc).unwrap_or_else(|e| panic!("read {}: {e}", doc.display()));

    let missing: Vec<&str> = CASES
        .iter()
        .map(|case| case.name)
        .filter(|name| !text.contains(&format!("| `{name}` |")))
        .collect();

    assert!(
        missing.is_empty(),
        "cases without a row in docs/fixtures.md: {missing:?}"
    );
}
