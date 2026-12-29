use trunk_git::diff::DiffRequestOptions;

use crate::diff::fixtures::commits::head_oid;
use crate::diff::fixtures::drawn::drawn;
use crate::diff::fixtures::edits::{committed_edit, hidden_whitespace_changes, uncommitted_edit};

const NINE_LINES: &str = "1\n2\n3\n4\n5\n6\n7\n8\n9\n";
const FIFTH_CHANGED: &str = "1\n2\n3\n4\nfive\n6\n7\n8\n9\n";

mod around_an_edit {
    use super::*;

    const ONE_LINE: DiffRequestOptions = DiffRequestOptions {
        context_lines: 1,
        ignore_whitespace: false,
        show_full_file: false,
    };

    #[test]
    fn an_unstaged_diff_draws_as_many_lines_as_asked() {
        let context = uncommitted_edit("a.txt", NINE_LINES, FIFTH_CHANGED);

        let diff = context
            .diff_unstaged_with_options("a.txt", &ONE_LINE)
            .unwrap();

        assert_eq!(drawn(&diff), " 4\n-5\n+five\n 6\n");
    }

    #[test]
    fn a_commits_diff_draws_as_many_lines_as_asked() {
        let context = committed_edit("a.txt", NINE_LINES, FIFTH_CHANGED);

        let diff = context
            .diff_commit_file_with_options(&head_oid(&context), "a.txt", &ONE_LINE)
            .unwrap();

        assert_eq!(drawn(&diff), " 4\n-5\n+five\n 6\n");
    }

    #[test]
    fn an_unstaged_diff_draws_the_whole_file_when_asked() {
        let context = uncommitted_edit("a.txt", NINE_LINES, FIFTH_CHANGED);
        let whole = DiffRequestOptions {
            show_full_file: true,
            ..Default::default()
        };

        let diff = context.diff_unstaged_with_options("a.txt", &whole).unwrap();

        assert_eq!(drawn(&diff), " 1\n 2\n 3\n 4\n-5\n+five\n 6\n 7\n 8\n 9\n");
    }
}

const IGNORING: DiffRequestOptions = DiffRequestOptions {
    context_lines: 3,
    ignore_whitespace: true,
    show_full_file: false,
};

mod an_edit_of_whitespace_alone {
    use super::*;

    #[test]
    fn is_drawn_unless_asked_otherwise() {
        let context = uncommitted_edit("a.txt", "return 0;\n", "    return 0;\n");

        let diff = context.diff_unstaged("a.txt").unwrap();

        assert_eq!(drawn(&diff), "-return 0;\n+    return 0;\n");
    }

    #[test]
    fn draws_nothing_where_a_line_is_indented() {
        let context = uncommitted_edit("a.txt", "return 0;\n", "    return 0;\n");

        let diff = context
            .diff_unstaged_with_options("a.txt", &IGNORING)
            .unwrap();

        assert_eq!(drawn(&diff), "");
    }

    #[test]
    fn draws_nothing_where_the_words_are_spaced_anew() {
        let context = uncommitted_edit("a.txt", "hello world\n", "hello  world  \n");

        let diff = context
            .diff_unstaged_with_options("a.txt", &IGNORING)
            .unwrap();

        assert_eq!(drawn(&diff), "");
    }
}

mod whitespace_changes_left_out {
    use super::*;

    const SPACED_AND_REWRITTEN: &str = "1\n  2\n3\n4\nfive\n6\n7\n8\n9\n";

    #[test]
    fn are_counted_beside_a_change_that_is_drawn() {
        assert_eq!(
            hidden_whitespace_changes(NINE_LINES, SPACED_AND_REWRITTEN),
            1
        );
    }

    #[test]
    fn count_as_one_where_their_lines_touch() {
        assert_eq!(
            hidden_whitespace_changes("1\n2\n3\n4\n", "1\n  2\n  3\n4\n"),
            1
        );
    }

    #[test]
    fn count_apart_where_an_unchanged_line_parts_them() {
        assert_eq!(
            hidden_whitespace_changes("1\n2\n3\n4\n", "1\n  2\n3\n  4\n"),
            2
        );
    }

    #[test]
    fn count_apart_where_a_drawn_change_parts_them() {
        assert_eq!(hidden_whitespace_changes("1\n2\n3\n", "  1\ntwo\n  3\n"), 2);
    }

    #[test]
    fn are_counted_below_a_line_that_is_added() {
        assert_eq!(hidden_whitespace_changes("1\n2\n", "0\n1\n  2\n"), 1);
    }

    #[test]
    fn are_counted_below_a_line_that_is_deleted() {
        assert_eq!(hidden_whitespace_changes("0\n1\n2\n", "1\n  2\n"), 1);
    }

    #[test]
    fn are_counted_where_nothing_is_drawn() {
        assert_eq!(
            hidden_whitespace_changes("return 0;\n", "    return 0;\n"),
            1
        );
    }

    #[test]
    fn count_line_endings() {
        assert_eq!(hidden_whitespace_changes("1\n2\n", "1\r\n2\r\n"), 1);
    }

    #[test]
    fn count_none_where_every_change_is_drawn() {
        assert_eq!(hidden_whitespace_changes(NINE_LINES, FIFTH_CHANGED), 0);
    }

    #[test]
    fn count_none_in_a_binary_file() {
        assert_eq!(hidden_whitespace_changes("\0\n1\n2\n", "\0\n1\n3\n"), 0);
    }

    #[test]
    fn count_none_where_the_diff_draws_whitespace() {
        let context = uncommitted_edit("a.txt", NINE_LINES, SPACED_AND_REWRITTEN);

        let diff = context.diff_unstaged("a.txt").unwrap();

        assert_eq!(diff.hidden_whitespace_changes, 0);
    }

    #[test]
    fn are_counted_in_what_is_staged() {
        let context = uncommitted_edit("a.txt", NINE_LINES, SPACED_AND_REWRITTEN);
        context.stage_file("a.txt").unwrap();

        let diff = context
            .diff_staged_with_options("a.txt", &IGNORING)
            .unwrap();

        assert_eq!(diff.hidden_whitespace_changes, 1);
    }

    #[test]
    fn are_counted_in_a_commit() {
        let context = committed_edit("a.txt", NINE_LINES, SPACED_AND_REWRITTEN);

        let diff = context
            .diff_commit_file_with_options(&head_oid(&context), "a.txt", &IGNORING)
            .unwrap();

        assert_eq!(diff.hidden_whitespace_changes, 1);
    }

    #[test]
    fn are_counted_where_the_whole_file_is_drawn() {
        let context = uncommitted_edit("a.txt", NINE_LINES, SPACED_AND_REWRITTEN);
        let whole = DiffRequestOptions {
            show_full_file: true,
            ..IGNORING
        };

        let diff = context.diff_unstaged_with_options("a.txt", &whole).unwrap();

        assert_eq!(diff.hidden_whitespace_changes, 1);
    }
}
