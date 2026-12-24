use super::*;
use crate::line_origin::UncommittedChange;
use crate::test_versions::{HEAD, MERGE_HEAD, head, index, merge_head, uncommitted, working_tree};

fn starts_of(version: &Version) -> Vec<String> {
    file_history_starts(version)
        .unwrap()
        .into_iter()
        .map(|start| start.commit.to_string())
        .collect()
}

#[test]
fn starts_from_a_shown_commit() {
    assert_eq!(starts_of(&head("a\n")), [HEAD]);
}

#[test]
fn starts_only_from_the_commits_that_hold_a_line() {
    let merged = index("a\nb\n", vec![head("a\nb\n"), merge_head("x\n")]);

    assert_eq!(starts_of(&working_tree("a\nb\n", vec![merged])), [HEAD]);
}

#[test]
fn starts_from_every_commit_below_a_file_no_commit_holds_a_line_of() {
    let merged = index("x\n", vec![head("a\n"), merge_head("b\n")]);

    assert_eq!(
        starts_of(&working_tree("y\n", vec![merged])),
        [HEAD, MERGE_HEAD]
    );
}

#[test]
fn starts_from_nothing_below_an_untracked_file() {
    let shown = uncommitted(UncommittedChange::Untracked, "a\n", Vec::new());

    assert_eq!(starts_of(&shown), Vec::<String>::new());
}
