use trunk_git::diff::DiffRequestOptions;

use crate::diff::fixtures::commits::head_oid;
use crate::diff::fixtures::drawn::drawn;
use crate::diff::fixtures::edits::{committed_edit, uncommitted_edit};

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
        let ctx = uncommitted_edit("a.txt", NINE_LINES, FIFTH_CHANGED);

        let diff = ctx.diff_unstaged_with_options("a.txt", &ONE_LINE).unwrap();

        assert_eq!(drawn(&diff), " 4\n-5\n+five\n 6\n");
    }

    #[test]
    fn a_commits_diff_draws_as_many_lines_as_asked() {
        let ctx = committed_edit("a.txt", NINE_LINES, FIFTH_CHANGED);

        let diff = ctx
            .diff_commit_file_with_options(&head_oid(&ctx), "a.txt", &ONE_LINE)
            .unwrap();

        assert_eq!(drawn(&diff), " 4\n-5\n+five\n 6\n");
    }

    #[test]
    fn an_unstaged_diff_draws_the_whole_file_when_asked() {
        let ctx = uncommitted_edit("a.txt", NINE_LINES, FIFTH_CHANGED);
        let whole = DiffRequestOptions {
            show_full_file: true,
            ..Default::default()
        };

        let diff = ctx.diff_unstaged_with_options("a.txt", &whole).unwrap();

        assert_eq!(drawn(&diff), " 1\n 2\n 3\n 4\n-5\n+five\n 6\n 7\n 8\n 9\n");
    }
}

mod an_edit_of_whitespace_alone {
    use super::*;

    const IGNORING: DiffRequestOptions = DiffRequestOptions {
        context_lines: 3,
        ignore_whitespace: true,
        show_full_file: false,
    };

    #[test]
    fn is_drawn_unless_asked_otherwise() {
        let ctx = uncommitted_edit("a.txt", "return 0;\n", "    return 0;\n");

        let diff = ctx.diff_unstaged("a.txt").unwrap();

        assert_eq!(drawn(&diff), "-return 0;\n+    return 0;\n");
    }

    #[test]
    fn draws_nothing_where_a_line_is_indented() {
        let ctx = uncommitted_edit("a.txt", "return 0;\n", "    return 0;\n");

        let diff = ctx.diff_unstaged_with_options("a.txt", &IGNORING).unwrap();

        assert_eq!(drawn(&diff), "");
    }

    #[test]
    fn draws_nothing_where_the_words_are_spaced_anew() {
        let ctx = uncommitted_edit("a.txt", "hello world\n", "hello  world  \n");

        let diff = ctx.diff_unstaged_with_options("a.txt", &IGNORING).unwrap();

        assert_eq!(drawn(&diff), "");
    }
}
