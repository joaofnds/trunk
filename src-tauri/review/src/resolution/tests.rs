mod file_history;

use super::*;
use crate::anchor::FileLines;
use crate::test_history::missing_commit;
use crate::test_review::{diff_lines, lines_of};
use file_history::{FILE, FileHistory, on_the_old_side_in};

#[test]
fn every_comment_is_answered_under_its_own_id() {
    let history = FileHistory::new();
    let [standing, orphaned] = ["standing", "orphaned"].map(ThreadId::from);
    let comments = [
        (standing.clone(), history.on_lines(1..=3)),
        (orphaned.clone(), Target::Commit(missing_commit().into())),
    ];

    let answers = resolve_all(comments, &history.repo());

    assert_eq!(
        answers,
        [
            CommentResolution {
                id: standing,
                resolvable: true,
                reason: None,
            },
            CommentResolution {
                id: orphaned,
                resolvable: false,
                reason: Some(OrphanReason::CommitGone),
            },
        ]
    );
}

mod on_lines {
    use super::*;

    #[test]
    fn a_comment_ending_on_the_last_line_stands() {
        let history = FileHistory::new();

        let reason = history.why_orphaned(history.on_lines(3..=3));

        assert_eq!(reason, None);
    }

    #[test]
    fn a_comment_ending_past_the_last_line_is_out_of_range() {
        let history = FileHistory::new();

        let reason = history.why_orphaned(history.on_lines(3..=4));

        assert_eq!(reason, Some(OrphanReason::LineOutOfRange));
    }

    #[test]
    fn a_comment_starting_before_the_first_line_is_out_of_range() {
        let history = FileHistory::new();

        let reason = history.why_orphaned(history.on_lines(0..=1));

        assert_eq!(reason, Some(OrphanReason::LineOutOfRange));
    }

    #[test]
    fn a_comment_ending_before_it_starts_is_out_of_range() {
        let history = FileHistory::new();
        let backwards = FileLines {
            end_line: 2,
            ..lines_of(FILE, 3..=3)
        };

        let reason = history.why_orphaned(diff_lines(history.adding, backwards));

        assert_eq!(reason, Some(OrphanReason::LineOutOfRange));
    }

    #[test]
    fn a_comment_in_a_commit_the_repository_lacks_lost_its_commit() {
        let history = FileHistory::new();

        let reason =
            history.why_orphaned(diff_lines(missing_commit().into(), lines_of(FILE, 1..=1)));

        assert_eq!(reason, Some(OrphanReason::CommitGone));
    }

    #[test]
    fn a_comment_in_a_file_the_commit_lacks_lost_its_file() {
        let history = FileHistory::new();

        let reason =
            history.why_orphaned(diff_lines(history.adding, lines_of("src/bar.rs", 1..=1)));

        assert_eq!(reason, Some(OrphanReason::FileGone));
    }

    #[test]
    fn a_comment_in_what_the_commit_holds_as_a_folder_lost_its_file() {
        let history = FileHistory::new();

        let reason = history.why_orphaned(diff_lines(history.adding, lines_of("src", 1..=1)));

        assert_eq!(reason, Some(OrphanReason::FileGone));
    }

    #[test]
    fn a_comment_in_a_file_whose_text_is_missing_is_unreadable() {
        let history = FileHistory::new();
        history.lose(FILE);

        let reason = history.why_orphaned(history.on_lines(1..=1));

        assert_eq!(reason, Some(OrphanReason::Unreadable));
    }

    #[test]
    fn a_comment_in_a_folder_whose_listing_is_missing_is_unreadable() {
        let history = FileHistory::new();
        history.lose("src");

        let reason = history.why_orphaned(history.on_lines(1..=1));

        assert_eq!(reason, Some(OrphanReason::Unreadable));
    }
}

mod on_the_old_side {
    use super::*;

    #[test]
    fn a_comment_in_a_file_the_commit_deletes_stands() {
        let history = FileHistory::new();

        let reason = history.why_orphaned(on_the_old_side_in(history.deleting));

        assert_eq!(reason, None);
    }

    #[test]
    fn a_comment_in_a_file_the_commit_adds_lost_its_file() {
        let history = FileHistory::new();

        let reason = history.why_orphaned(on_the_old_side_in(history.adding));

        assert_eq!(reason, Some(OrphanReason::FileGone));
    }

    #[test]
    fn a_comment_in_the_first_commit_lost_its_file() {
        let history = FileHistory::new();

        let reason = history.why_orphaned(on_the_old_side_in(history.root));

        assert_eq!(reason, Some(OrphanReason::FileGone));
    }
}

#[test]
fn a_comment_on_a_whole_file_stands_once_the_file_is_shorter_than_it_was() {
    let history = FileHistory::new();
    let whole = Target::Diff {
        anchor: history.on_lines(1..=99).anchor().unwrap().clone(),
        scope: Scope::WholeFile,
    };

    let reason = history.why_orphaned(whole);

    assert_eq!(reason, None);
}

#[test]
fn a_comment_on_a_whole_commit_stands_while_the_repository_has_it() {
    let history = FileHistory::new();

    let reason = history.why_orphaned(Target::Commit(history.root));

    assert_eq!(reason, None);
}
