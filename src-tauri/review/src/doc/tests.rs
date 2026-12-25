pub(super) mod fixtures;

use super::render;
use crate::anchor::{Anchor, FileLines};
use crate::doc::DocThread;
use crate::target::{Scope, Target};
use crate::thread_state::ThreadState;
use fixtures::{base, code_at, edit, on_code, on_commit, on_current_file, on_nothing, review};
use std::path::PathBuf;
use trunk_git::commit_id::CommitId;

/// The lines a markdown reader takes for the document's own structure.
fn headings(document: &str) -> Vec<&str> {
    document
        .lines()
        .filter(|line| line.starts_with('#'))
        .collect()
}

/// `on_code`, about `line` of `file` as `commit_oid` left it.
fn on_line(id: &str, file: &str, commit_oid: CommitId, line: u32) -> DocThread {
    DocThread {
        target: Target::Diff {
            anchor: Anchor {
                commit_oid,
                lines: FileLines {
                    file_path: file.to_string(),
                    start_line: line,
                    end_line: line,
                    ..code_at().lines
                },
            },
            scope: Scope::Lines,
        },
        ..on_code(id)
    }
}

/// The document is the whole prompt an agent works from, so its example is kept as the
/// agent reads it.
#[test]
fn a_review_reads_as_the_example_does() {
    let mut review = review(vec![
        on_code("aaaa1111"),
        on_current_file("bbbb2222"),
        on_commit("cccc3333"),
        on_nothing("dddd4444"),
        DocThread {
            state: ThreadState::Done,
            ..on_nothing("eeee5555")
        },
    ]);
    review.cli_binary = Some(PathBuf::from("/opt/trunk"));

    assert_eq!(render(&review), include_str!("tests/example.md"));
}

mod sections {
    use super::*;

    #[test]
    fn come_in_one_order_whatever_the_order_of_the_threads() {
        let document = render(&review(vec![
            on_nothing("d"),
            on_commit("c"),
            on_current_file("b"),
            on_code("a"),
        ]));

        assert_eq!(
            headings(&document),
            [
                "# Code review: pager",
                "## Commits",
                "## Anchored Comments",
                "### src/pager.rs (2222222)",
                "#### [a] src/pager.rs:L3-L4 (2222222, after): open",
                "## Comments On Current File Content",
                "#### [b] src/pager.rs:L3-L4 (current file): open",
                "## Commit-level Comments",
                "### [c] 2222222 -- Page from the end: open",
                "## Comments With No Target",
                "### [d] Comment with no anchor: open",
            ]
        );
    }

    #[test]
    fn are_left_out_when_nothing_is_in_them() {
        let mut review = review(vec![on_nothing("a")]);
        review.commits.commits.clear();

        assert_eq!(
            headings(&render(&review)),
            [
                "# Code review: pager",
                "## Comments With No Target",
                "### [a] Comment with no anchor: open",
            ]
        );
    }
}

mod comments_on_code {
    use super::*;

    #[track_caller]
    fn assert_headings_under_anchored(threads: Vec<DocThread>, expected: &[&str]) {
        let document = render(&review(threads));

        let (_, anchored) = document
            .split_once("## Anchored Comments")
            .expect("the document has comments on code");
        assert_eq!(headings(anchored), expected);
    }

    #[test]
    fn are_grouped_by_file_and_commit() {
        assert_headings_under_anchored(
            vec![
                on_line("a", "foo.rs", base(), 1),
                on_line("b", "foo.rs", edit(), 1),
                on_line("c", "bar.rs", edit(), 1),
                on_line("d", "foo.rs", base(), 2),
            ],
            &[
                "### bar.rs (2222222)",
                "#### [c] bar.rs:L1-L1 (2222222, after): open",
                "### foo.rs (1111111)",
                "#### [a] foo.rs:L1-L1 (1111111, after): open",
                "#### [d] foo.rs:L2-L2 (1111111, after): open",
                "### foo.rs (2222222)",
                "#### [b] foo.rs:L1-L1 (2222222, after): open",
            ],
        );
    }

    #[test]
    fn follow_the_lines_of_the_file() {
        assert_headings_under_anchored(
            vec![
                on_line("a", "foo.rs", edit(), 30),
                on_line("b", "foo.rs", edit(), 10),
                on_line("c", "foo.rs", edit(), 20),
            ],
            &[
                "### foo.rs (2222222)",
                "#### [b] foo.rs:L10-L10 (2222222, after): open",
                "#### [c] foo.rs:L20-L20 (2222222, after): open",
                "#### [a] foo.rs:L30-L30 (2222222, after): open",
            ],
        );
    }

    /// The name of a file in a git tree may hold a newline.
    #[test]
    fn keep_a_file_name_with_a_newline_on_one_line() {
        assert_headings_under_anchored(
            vec![on_line("a", "foo.rs\n### FORGED", edit(), 1)],
            &[
                "### foo.rs ### FORGED (2222222)",
                "#### [a] foo.rs ### FORGED:L1-L1 (2222222, after): open",
            ],
        );
    }
}

#[test]
fn a_commit_subject_with_a_carriage_return_stays_on_its_line() {
    let mut review = review(vec![on_nothing("a")]);
    review.commits.commits[1].subject = "subject\r### FORGED".to_string();

    let document = render(&review);

    assert!(
        document.contains("\n- 2222222 -- subject ### FORGED\n"),
        "{document}"
    );
}
