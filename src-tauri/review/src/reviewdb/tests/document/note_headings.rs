use trunk_git::commit_id::CommitId;

use crate::target::Target;
use crate::test_review::{Comment, ReviewRepo};

pub(super) fn heading_of_a_note_on(repo: &ReviewRepo, commit: CommitId) -> String {
    let note = Comment::saying("a note").on(Target::Commit(commit));
    let thread = repo.submit(note, 1_000);
    repo.snapshot("changed since", 2_000);

    let document = repo.document(&repo.only_review().id);

    document
        .lines()
        .find(|line| line.starts_with("### ["))
        .unwrap()
        .replace(thread.as_str(), "id")
}
