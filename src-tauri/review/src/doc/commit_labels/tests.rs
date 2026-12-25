use crate::doc::tests::fixtures::{base, edit, labels};
use trunk_git::commit_id::CommitId;

#[test]
fn a_commit_is_called_by_the_subject_it_was_added_under() {
    assert_eq!(labels().subject(edit()), "Page from the end");
}

#[test]
fn a_commit_stored_without_a_subject_says_so() {
    let mut labels = labels();
    labels.commits[0].subject.clear();

    assert_eq!(labels.subject(base()), "(no subject)");
}

#[test]
fn a_commit_outside_the_review_has_no_subject() {
    let outside = CommitId::repeating('3');

    assert_eq!(labels().subject(outside), "(no subject)");
}

/// The subject of a snapshot is a raw timestamp.
mod a_snapshot {
    use super::*;

    #[test]
    fn of_the_working_tree_is_called_uncommitted_changes() {
        let mut labels = labels();
        labels.snapshots.working_tree_snapshot = Some(edit());

        assert_eq!(
            labels.subject(edit()),
            "(uncommitted changes in the working tree, not a real commit)"
        );
    }

    #[test]
    fn of_the_index_is_called_staged_changes() {
        let mut labels = labels();
        labels.snapshots.index_snapshot = Some(edit());

        assert_eq!(
            labels.subject(edit()),
            "(staged changes, not a real commit)"
        );
    }
}
