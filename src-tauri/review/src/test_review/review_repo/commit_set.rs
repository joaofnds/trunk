use trunk_git::commit_id::CommitId;

use super::ReviewRepo;
use crate::reviewdb::commits::{self, Member};
use crate::reviewdb::ids::ReviewId;

pub(crate) fn member(oid: CommitId, subject: &str) -> Member {
    Member {
        oid,
        subject: subject.to_owned(),
    }
}

impl ReviewRepo {
    pub(crate) fn review_of(&self, members: &[Member]) -> ReviewId {
        let review = self.create_review();
        self.add_members(&review, members);

        review
    }

    pub(crate) fn add_members(&self, review: &ReviewId, members: &[Member]) {
        self.store
            .write(|transaction| commits::seed(transaction, review, members))
            .unwrap();
    }

    pub(crate) fn remove_member(&self, review: &ReviewId, oid: CommitId) {
        self.store
            .write(|transaction| commits::remove(transaction, review, oid))
            .unwrap();
    }

    pub(crate) fn members(&self, review: &ReviewId) -> Vec<Member> {
        self.store
            .read(|connection| commits::list(connection, review))
            .unwrap()
    }
}
