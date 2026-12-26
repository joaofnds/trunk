use trunk_git::commit_id::CommitId;

use crate::reviewdb::ids::ReviewId;
use crate::test_review::{ReviewRepo, member};

pub(super) fn a_held_review(repo: &ReviewRepo) -> ReviewId {
    repo.hold("first note");
    repo.hold("second note");
    let review = repo.only_review().id;
    repo.add_members(&review, &[member(CommitId::repeating('a'), "a subject")]);

    review
}
