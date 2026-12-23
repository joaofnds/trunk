use super::{emit_header, shell_word};
use crate::doc::tests::fixtures::{bare_review, on_nothing, review};
use crate::doc::{DocThread, RenderInput};
use crate::thread_state::ThreadState;
use std::path::{Path, PathBuf};

fn header(review: &RenderInput) -> String {
    let mut out = String::new();
    emit_header(&mut out, review);

    out
}

fn in_state(state: ThreadState) -> DocThread {
    DocThread {
        state,
        ..on_nothing("a")
    }
}

#[track_caller]
fn assert_says(header: &str, part: &str) {
    assert!(header.contains(part), "expected {part:?} in:\n{header}");
}

#[track_caller]
fn assert_leaves_out(header: &str, part: &str) {
    assert!(!header.contains(part), "unexpected {part:?} in:\n{header}");
}

/// The count is what lets an agent check its own report for a missing line.
mod the_count_of_comments {
    use super::*;

    #[test]
    fn asks_for_as_many_lines_of_report() {
        let header = header(&review(vec![on_nothing("a"), on_nothing("b")]));

        assert_says(&header, "This review contains 2 comments.");
        assert_says(&header, "End your reply with exactly 2 lines,");
    }

    #[test]
    fn is_singular_for_one() {
        let header = header(&review(vec![on_nothing("a")]));

        assert_says(&header, "This review contains 1 comment.");
        assert_says(&header, "End your reply with exactly 1 line,");
    }

    #[test]
    fn leaves_out_the_comments_the_user_settled() {
        let header = header(&review(vec![
            in_state(ThreadState::Open),
            in_state(ThreadState::Addressed),
            in_state(ThreadState::Done),
            in_state(ThreadState::Dismissed),
        ]));

        assert_says(&header, "This review contains 2 comments.");
        assert_says(&header, "End your reply with exactly 2 lines,");
    }
}

mod a_comment_the_user_settled {
    use super::*;

    const LEAVE_IT: &str = "leave it out of your report";

    #[test]
    fn asks_for_nothing_once_done() {
        let header = header(&review(vec![
            in_state(ThreadState::Open),
            in_state(ThreadState::Done),
        ]));

        assert_says(&header, LEAVE_IT);
    }

    #[test]
    fn asks_for_nothing_once_dismissed() {
        let header = header(&review(vec![
            in_state(ThreadState::Open),
            in_state(ThreadState::Dismissed),
        ]));

        assert_says(&header, LEAVE_IT);
    }

    #[test]
    fn is_not_mentioned_when_there_is_none() {
        let header = header(&review(vec![
            in_state(ThreadState::Open),
            in_state(ThreadState::Addressed),
        ]));

        assert_leaves_out(&header, LEAVE_IT);
    }
}

mod in_a_working_tree {
    use super::*;

    #[test]
    fn the_paths_are_relative_to_its_root() {
        let header = header(&review(vec![on_nothing("a")]));

        assert!(header.starts_with("# Code review: pager\n"), "{header}");
        assert_says(&header, "below are relative to `/work/pager`.");
    }
}

mod in_a_bare_repository {
    use super::*;

    #[test]
    fn the_document_is_named_after_the_repository_folder() {
        let header = header(&bare_review(vec![on_nothing("a")]));

        assert!(header.starts_with("# Code review: pager.git\n"), "{header}");
    }

    #[test]
    fn the_code_is_read_through_git() {
        let header = header(&bare_review(vec![on_nothing("a")]));

        assert_says(
            &header,
            "`git --no-optional-locks show <commit>:<path>` from `/srv/pager.git`",
        );
        assert_says(&header, "below are repository-relative");
        assert_leaves_out(&header, "Edit files in the working tree");
        assert_leaves_out(&header, "uncommitted diff");
    }

    #[test]
    fn there_is_no_check_to_run() {
        let header = header(&bare_review(vec![on_nothing("a")]));

        assert_says(&header, "`check: not run: bare repository`");
        assert_leaves_out(&header, "run the project's check command");
    }
}

mod the_review_commands {
    use super::*;

    #[test]
    fn are_left_out_of_a_review_the_agent_cannot_reach() {
        let header = header(&review(vec![on_nothing("a")]));

        assert_leaves_out(&header, "review reply");
        assert_leaves_out(&header, "`watch`");
    }

    #[test]
    fn can_be_pasted_when_the_path_of_the_binary_has_a_space() {
        let mut review = review(vec![on_nothing("a")]);
        review.cli_binary = Some(PathBuf::from("/a/My Tools/trunk"));

        assert_says(&header(&review), "\n'/a/My Tools/trunk' review list\n");
    }
}

mod a_shell_word {
    use super::*;

    #[test]
    fn is_bare_when_every_character_is_safe() {
        assert_eq!(
            shell_word(Path::new("/Applications/Trunk.app/Contents/MacOS/trunk")),
            "/Applications/Trunk.app/Contents/MacOS/trunk"
        );
    }

    #[test]
    fn is_quoted_around_a_space() {
        assert_eq!(
            shell_word(Path::new("/a/My Tools/trunk")),
            "'/a/My Tools/trunk'"
        );
    }

    #[test]
    fn escapes_a_quote_of_its_own() {
        assert_eq!(
            shell_word(Path::new("/a/it's/trunk")),
            "'/a/it'\\''s/trunk'"
        );
    }
}
