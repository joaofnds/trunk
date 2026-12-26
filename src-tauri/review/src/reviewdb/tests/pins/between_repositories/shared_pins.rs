use trunk_git::commit_id::CommitId;

use crate::reviewdb::pins;
use crate::test_review::ReviewRepo;

pub(super) fn shared() -> CommitId {
    CommitId::repeating('1')
}

pub(super) fn two_repos_holding_one_oid() -> (ReviewRepo, ReviewRepo) {
    let (mine, other) = (ReviewRepo::new(), ReviewRepo::new());
    mine.store
        .write(|tx| {
            pins::mark_minted(tx, &mine.canonical, shared(), 1_000)?;
            pins::mark_minted(tx, &other.canonical, shared(), 1_000)
        })
        .unwrap();

    (mine, other)
}
