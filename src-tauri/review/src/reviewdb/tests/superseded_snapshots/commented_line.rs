use trunk_git::commit_id::CommitId;
use trunk_git::test_repo::commit_files;

use super::{COMMITTED, EDITED};
use crate::anchor::{FileLines, Side};
use crate::test_review::{Comment, ReviewRepo, diff_lines, lines_of};

pub(super) fn a_thread_on(lines: FileLines) -> (ReviewRepo, CommitId) {
    a_thread_written_over(EDITED, lines)
}

pub(super) fn a_thread_written_over(edited: &str, lines: FileLines) -> (ReviewRepo, CommitId) {
    let repo = ReviewRepo::holding(COMMITTED);
    let snapshot = repo.snapshot(edited, 1_000);
    let comment = Comment::saying("why?").on(diff_lines(snapshot, lines));
    repo.submit(comment, 1_000);

    (repo, snapshot)
}

pub(super) fn a_thread_on_the_changed_line() -> (ReviewRepo, CommitId) {
    a_thread_on(lines_of("a.txt", 3..=3))
}

pub(super) fn the_replaced_line() -> FileLines {
    FileLines {
        side: Side::Old,
        ..lines_of("a.txt", 3..=3)
    }
}

/// A snapshot is reused while the working tree reads the same, so the edit is what takes a
/// new one.
pub(super) fn commit_and_edit_another_file(repo: &ReviewRepo, committed: &str) {
    commit_files(&repo.context.repo(), &[("a.txt", Some(committed))]);
    repo.edit_file("b.txt", "edited");
}
