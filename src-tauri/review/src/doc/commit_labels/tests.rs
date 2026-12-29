use trunk_git::commit_id::CommitId;

use crate::doc::tests::fixtures::{base, edit, labels};

#[test]
fn a_commit_is_called_by_the_subject_it_was_added_under() {
    assert_eq!(labels().name(edit()), "2222222 -- Page from the end");
}

#[test]
fn a_commit_stored_without_a_subject_is_called_by_its_hash() {
    let mut labels = labels();
    labels.commits[0].subject.clear();

    assert_eq!(labels.name(base()), "1111111");
}

#[test]
fn a_commit_outside_the_review_is_called_by_its_hash() {
    let outside = CommitId::repeating('3');

    assert_eq!(labels().name(outside), "3333333");
}

#[test]
fn a_snapshot_is_called_uncommitted_changes() {
    let mut labels = labels();
    labels.snapshots.push(edit());

    assert_eq!(
        labels.name(edit()),
        "2222222 -- (uncommitted changes, not a real commit)"
    );
}
