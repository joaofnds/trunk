//! Checks a rule this app shares with the GUI against the cases the GUI's own tests
//! read, one JSON file beside each rule under `src/lib`.

use std::fmt::Debug;

/// Fails with every case this app answers otherwise than its row says, where `outcome`
/// gives what this app shows for a case and what the case says it shows.
pub(crate) fn assert_each<Case: Debug, Shown: Debug + PartialEq>(
    cases: &[Case],
    outcome: impl Fn(&Case) -> (Shown, Shown),
) {
    let wrong: Vec<(&Case, Shown)> = cases
        .iter()
        .filter_map(|case| {
            let (shown, expected) = outcome(case);
            (shown != expected).then_some((case, shown))
        })
        .collect();

    assert!(!cases.is_empty(), "the GUI states no case");
    assert!(wrong.is_empty(), "shown otherwise: {wrong:#?}");
}
