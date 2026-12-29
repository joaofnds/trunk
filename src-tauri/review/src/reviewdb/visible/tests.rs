mod named_candidates;

use super::*;
use named_candidates::resolve;

#[test]
fn an_id_resolves_from_an_unambiguous_prefix() {
    assert_eq!(
        resolve(&["3F7K2QAB", "9XJ4M1TT"], "3F7").unwrap(),
        "3F7K2QAB"
    );
}

#[test]
fn a_prefix_typed_in_lower_case_resolves() {
    assert_eq!(resolve(&["3F7K2QAB"], "3f7").unwrap(), "3F7K2QAB");
}

#[test]
fn an_exact_id_wins_over_a_longer_candidate_it_prefixes() {
    // `3F7K` is a whole id AND a prefix of `3F7K2QAB`. Without the exact
    // check the pair reads as ambiguous and neither resolves.
    assert_eq!(resolve(&["3F7K2QAB", "3F7K"], "3F7K").unwrap(), "3F7K");
}

#[test]
fn a_prefix_matching_two_candidates_is_ambiguous_not_a_silent_pick() {
    let error = resolve(&["3F7K2QAB", "3F7K9ZZZ"], "3F7").unwrap_err();

    assert_eq!(error.code, Code::AmbiguousId);
    assert!(
        error.message.contains("3F7K2QAB") && error.message.contains("3F7K9ZZZ"),
        "the error must name both candidates, got {:?}",
        error.message,
    );
}

#[test]
fn a_prefix_matching_nothing_is_not_found() {
    assert_eq!(
        resolve(&["3F7K2QAB"], "ZZZ").unwrap_err().code,
        Code::NotFound,
    );
}

#[test]
fn an_empty_id_matches_nothing_rather_than_everything() {
    assert_eq!(resolve(&["3F7K2QAB"], "").unwrap_err().code, Code::NotFound);
}
