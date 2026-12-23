use super::{LineOrigin, UncommittedChange, line_origins};
use crate::test_versions::{
    EXACT, HEAD, IGNORING_WHITESPACE, MERGE_HEAD, head, index, merge_head, start_at, working_tree,
};

fn held_by_head(line: u32) -> LineOrigin {
    LineOrigin::Held {
        start: start_at(HEAD),
        line,
    }
}

fn held_by_merge_head(line: u32) -> LineOrigin {
    LineOrigin::Held {
        start: start_at(MERGE_HEAD),
        line,
    }
}

const UNSTAGED: LineOrigin = LineOrigin::Written(UncommittedChange::Unstaged);
const STAGED: LineOrigin = LineOrigin::Written(UncommittedChange::Staged);

#[test]
fn holds_every_line_of_an_unchanged_file_on_its_start() {
    let shown = working_tree("a\nb\n", vec![head("a\nb\n")]);

    let origins = line_origins(&shown, EXACT)
        .unwrap()
        .iter()
        .collect::<Vec<_>>();

    assert_eq!(origins, vec![held_by_head(1), held_by_head(2)]);
}

#[test]
fn writes_a_line_added_in_the_working_tree_by_unstaged() {
    let shown = working_tree("a\nnew\nb\n", vec![index("a\nb\n", vec![head("a\nb\n")])]);

    let origins = line_origins(&shown, EXACT)
        .unwrap()
        .iter()
        .collect::<Vec<_>>();

    assert_eq!(origins, vec![held_by_head(1), UNSTAGED, held_by_head(2)]);
}

#[test]
fn writes_a_staged_line_by_staged() {
    let shown = working_tree(
        "a\nnew\nb\n",
        vec![index("a\nnew\nb\n", vec![head("a\nb\n")])],
    );

    let origins = line_origins(&shown, EXACT)
        .unwrap()
        .iter()
        .collect::<Vec<_>>();

    assert_eq!(origins, vec![held_by_head(1), STAGED, held_by_head(2)]);
}

#[test]
fn reaches_the_start_through_the_index_for_a_line_the_working_tree_moved() {
    let shown = working_tree("b\na\n", vec![index("a\n", vec![head("a\nb\n")])]);

    let origins = line_origins(&shown, EXACT)
        .unwrap()
        .iter()
        .collect::<Vec<_>>();

    assert_eq!(origins, vec![UNSTAGED, held_by_head(1)]);
}

#[test]
fn writes_a_locally_reverted_line_by_the_change_that_reverted_it() {
    let shown = working_tree("a\n", vec![index("A\n", vec![head("a\n")])]);

    let origins = line_origins(&shown, EXACT)
        .unwrap()
        .iter()
        .collect::<Vec<_>>();

    assert_eq!(origins, vec![UNSTAGED]);
}

#[test]
fn writes_every_line_of_a_version_with_nothing_below() {
    let shown = working_tree("a\nb\n", Vec::new());

    let origins = line_origins(&shown, EXACT)
        .unwrap()
        .iter()
        .collect::<Vec<_>>();

    assert_eq!(origins, vec![UNSTAGED, UNSTAGED]);
}

#[test]
fn counts_a_last_line_without_a_newline() {
    let shown = working_tree("a\nb", vec![head("a\nb")]);

    let origins = line_origins(&shown, EXACT)
        .unwrap()
        .iter()
        .collect::<Vec<_>>();

    assert_eq!(origins, vec![held_by_head(1), held_by_head(2)]);
}

mod during_a_merge {
    use super::*;

    #[test]
    fn holds_a_merged_in_line_by_the_merged_commit() {
        let merged = index(
            "a\ntheirs\nb\n",
            vec![head("a\nb\n"), merge_head("a\ntheirs\nb\n")],
        );
        let shown = working_tree("a\ntheirs\nb\n", vec![merged]);

        let origins = line_origins(&shown, EXACT)
            .unwrap()
            .iter()
            .collect::<Vec<_>>();

        assert_eq!(
            origins,
            vec![held_by_head(1), held_by_merge_head(2), held_by_head(2)]
        );
    }

    #[test]
    fn holds_untouched_lines_between_both_sides_changes_by_head() {
        let ours = "1\nOURS\n3\n4\n5\n6\n";
        let theirs = "1\n2\n3\n4\nTHEIRS\n6\n";
        let both = "1\nOURS\n3\n4\nTHEIRS\n6\n";
        let merged = index(both, vec![head(ours), merge_head(theirs)]);
        let shown = working_tree(both, vec![merged]);

        let origins = line_origins(&shown, EXACT)
            .unwrap()
            .iter()
            .collect::<Vec<_>>();

        assert_eq!(
            origins,
            vec![
                held_by_head(1),
                held_by_head(2),
                held_by_head(3),
                held_by_head(4),
                held_by_merge_head(5),
                held_by_head(6),
            ]
        );
    }

    #[test]
    fn writes_a_line_neither_side_has_by_staged() {
        let merged = index(
            "a\nresolved\n",
            vec![head("a\nours\n"), merge_head("a\ntheirs\n")],
        );
        let shown = working_tree("a\nresolved\n", vec![merged]);

        let origins = line_origins(&shown, EXACT)
            .unwrap()
            .iter()
            .collect::<Vec<_>>();

        assert_eq!(origins, vec![held_by_head(1), STAGED]);
    }
}

mod when_whitespace_is_ignored {
    use super::*;

    #[test]
    fn holds_a_reindented_line() {
        let shown = working_tree("    a\nb\n", vec![head("a\nb\n")]);

        let origins = line_origins(&shown, IGNORING_WHITESPACE)
            .unwrap()
            .iter()
            .collect::<Vec<_>>();

        assert_eq!(origins, vec![held_by_head(1), held_by_head(2)]);
    }

    #[test]
    fn still_writes_a_reindented_line_when_whitespace_counts() {
        let shown = working_tree("    a\nb\n", vec![head("a\nb\n")]);

        let origins = line_origins(&shown, EXACT)
            .unwrap()
            .iter()
            .collect::<Vec<_>>();

        assert_eq!(origins, vec![UNSTAGED, held_by_head(2)]);
    }
}
