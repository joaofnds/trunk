use std::collections::BTreeSet;

use git2::Oid;
use trunk_git::error::Code;

use super::CommitRange;
use crate::test_history::{TestHistory, missing_commit};

fn commits(history: &TestHistory, base: Oid, tip: Oid) -> Vec<Oid> {
    CommitRange { base, tip }.commits(&history.repo).unwrap()
}

fn refusal(history: &TestHistory, base: Oid, tip: Oid) -> Code {
    CommitRange { base, tip }
        .commits(&history.repo)
        .unwrap_err()
        .code
}

#[test]
fn lists_both_ends_and_what_is_between_them_newest_first() {
    let history = TestHistory::new();

    let commits = commits(&history, history.fork, history.main);

    assert_eq!(commits, [history.main, history.middle, history.fork]);
}

#[test]
fn starts_at_a_root_commit() {
    let history = TestHistory::new();

    let commits = commits(&history, history.root, history.fork);

    assert_eq!(commits, [history.fork, history.root]);
}

#[test]
fn is_one_commit_when_both_ends_are() {
    let history = TestHistory::new();

    let commits = commits(&history, history.middle, history.middle);

    assert_eq!(commits, [history.middle]);
}

#[test]
fn takes_in_the_branch_a_merge_inside_it_brought() {
    let history = TestHistory::new();

    let commits = commits(&history, history.fork, history.merged);

    assert_eq!(
        BTreeSet::from_iter(commits),
        BTreeSet::from([
            history.fork,
            history.middle,
            history.main,
            history.side,
            history.merged
        ])
    );
}

#[test]
fn leaves_out_every_branch_joined_by_the_merge_it_starts_at() {
    let history = TestHistory::new();
    let above = history.commit("above the merge", &[history.merged]);

    let commits = commits(&history, history.merged, above);

    assert_eq!(commits, [above, history.merged]);
}

#[test]
fn refuses_a_tip_that_does_not_descend_from_the_base() {
    let history = TestHistory::new();

    let refusal = refusal(&history, history.side, history.main);

    assert_eq!(refusal, Code::BadRange);
}

#[test]
fn refuses_ends_that_share_no_history() {
    let history = TestHistory::new();
    let unrelated = history.commit("another root", &[]);

    let refusal = refusal(&history, unrelated, history.main);

    assert_eq!(refusal, Code::UnrelatedHistory);
}

#[test]
fn reports_a_base_the_repository_lacks_as_missing() {
    let history = TestHistory::new();

    let refusal = refusal(&history, missing_commit(), history.main);

    assert_eq!(refusal, Code::GitNotFound);
}

#[test]
fn reports_a_tip_the_repository_lacks_as_missing() {
    let history = TestHistory::new();

    let refusal = refusal(&history, history.main, missing_commit());

    assert_eq!(refusal, Code::GitNotFound);
}
