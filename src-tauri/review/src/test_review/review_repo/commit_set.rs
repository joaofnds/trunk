use trunk_git::commit_id::CommitId;

use super::ReviewRepo;
use crate::reviewdb::commits::{self, ReviewCommit};
use crate::reviewdb::ids::ReviewId;

pub(crate) fn member(oid: CommitId, subject: &str) -> ReviewCommit {
    ReviewCommit {
        oid,
        subject: subject.to_owned(),
    }
}

impl ReviewRepo {
    pub(crate) fn review_of(&self, members: &[ReviewCommit]) -> ReviewId {
        let review = self.create_review();
        self.add_members(&review, members);

        review
    }

    pub(crate) fn add_members(&self, review: &ReviewId, members: &[ReviewCommit]) {
        self.store
            .write(|tx| commits::seed(tx, review, members))
            .unwrap();
    }

    pub(crate) fn remove_member(&self, review: &ReviewId, oid: CommitId) {
        self.store
            .write(|tx| commits::remove(tx, review, oid))
            .unwrap();
    }

    pub(crate) fn members(&self, review: &ReviewId) -> Vec<ReviewCommit> {
        self.store.read(|conn| commits::list(conn, review)).unwrap()
    }
}
