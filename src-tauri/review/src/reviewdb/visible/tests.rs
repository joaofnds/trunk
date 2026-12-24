use super::*;
use trunk_git::error::TrunkError;

fn resolve(candidates: &[&str], raw: &str) -> Result<String, TrunkError> {
    Candidates {
        noun: "review",
        all: candidates.iter().map(|id| (*id).to_owned()).collect(),
        id_of: |id: &String| id.as_str(),
    }
    .named(raw)
}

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
    // Ambiguity is judged after the caller's visibility filter, so this
    // arm is what stops a colliding prefix from resolving to whichever
    // row the store happened to return first.
    let err = resolve(&["3F7K2QAB", "3F7K9ZZZ"], "3F7").unwrap_err();

    assert_eq!(err.code, Code::AmbiguousId);
    assert!(
        err.message.contains("3F7K2QAB") && err.message.contains("3F7K9ZZZ"),
        "the error must name both candidates, got {:?}",
        err.message,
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
    // Every id starts with "", so without the emptiness guard a bare
    // prefix would resolve to the only review a repo has.
    assert_eq!(resolve(&["3F7K2QAB"], "").unwrap_err().code, Code::NotFound);
}
