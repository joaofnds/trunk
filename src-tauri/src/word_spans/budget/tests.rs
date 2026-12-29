use super::*;
use fake_clock::FakeClock;

pub(crate) mod fake_clock;

const ALMOST_ALL: Duration = Duration::from_millis(499);
const THE_REST: Duration = Duration::from_millis(1);

#[test]
fn lets_the_first_diff_run() {
    let clock = FakeClock::stopped();
    let now = || clock.now();

    let is_past = WordDiffBudget::timed_by(&now).spend(WordDiffDeadline::is_past);

    assert!(!is_past);
}

#[test]
fn stops_a_diff_that_spends_it_all() {
    let clock = FakeClock::stopped();
    let now = || clock.now();

    let is_past = WordDiffBudget::timed_by(&now).spend(|deadline| {
        clock.advance(WORD_DIFF_BUDGET);
        deadline.is_past()
    });

    assert!(is_past);
}

#[test]
fn leaves_a_later_diff_what_the_earlier_ones_did_not_spend() {
    let clock = FakeClock::stopped();
    let now = || clock.now();
    let mut budget = WordDiffBudget::timed_by(&now);
    budget.spend(|_| clock.advance(ALMOST_ALL));

    let before_and_after = budget.spend(|deadline| {
        let before = deadline.is_past();
        clock.advance(THE_REST);

        (before, deadline.is_past())
    });

    assert_eq!(before_and_after, (false, true));
}

#[test]
fn is_not_spent_between_diffs() {
    let clock = FakeClock::stopped();
    let now = || clock.now();
    let mut budget = WordDiffBudget::timed_by(&now);
    budget.spend(|_| ());
    clock.advance(WORD_DIFF_BUDGET);

    let is_past = budget.spend(WordDiffDeadline::is_past);

    assert!(!is_past);
}
