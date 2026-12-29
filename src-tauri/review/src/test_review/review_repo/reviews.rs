use super::ReviewRepo;
use crate::reviewdb::ids::ReviewId;
use crate::reviewdb::reviews::{self, Review};

impl ReviewRepo {
    pub(crate) fn create_review(&self) -> ReviewId {
        self.store
            .write(|transaction| reviews::create(transaction, &self.canonical, 1_000))
            .unwrap()
    }

    pub(crate) fn start_review(&self) -> ReviewId {
        self.store
            .write(|transaction| reviews::create_active(transaction, &self.canonical, 1_000))
            .unwrap()
    }

    pub(crate) fn switch_to(&self, review: &ReviewId) {
        self.store
            .write(|transaction| reviews::set_active(transaction, &self.canonical, review))
            .unwrap();
    }

    pub(crate) fn active_review(&self) -> Option<ReviewId> {
        self.store
            .read(|connection| reviews::active(connection, &self.canonical))
            .unwrap()
    }

    pub(crate) fn reviews(&self) -> Vec<Review> {
        self.store
            .read(|connection| reviews::list(connection, &self.canonical))
            .unwrap()
    }

    pub(crate) fn only_review(&self) -> Review {
        let [review] = self
            .reviews()
            .try_into()
            .expect("the repository has one review");

        review
    }

    pub(crate) fn review(&self, id: &ReviewId) -> Review {
        self.store
            .read(|connection| reviews::get(connection, id))
            .unwrap()
            .expect("the store holds the review")
    }

    pub(crate) fn rename(&self, review: &ReviewId, title: &str) {
        self.store
            .write(|transaction| {
                reviews::rename(transaction, &self.canonical, review, title, 1_001)
            })
            .unwrap();
    }

    pub(crate) fn send(&self, review: &ReviewId, now: i64) {
        self.store
            .write(|transaction| reviews::send_batch(transaction, &self.canonical, review, now))
            .unwrap();
    }

    pub(crate) fn archive(&self, review: &ReviewId, now: i64) {
        self.store
            .write(|transaction| reviews::archive(transaction, &self.canonical, review, now))
            .unwrap();
    }

    pub(crate) fn delete_review(&self, review: &ReviewId) {
        self.store
            .write(|transaction| reviews::delete(transaction, &self.canonical, review))
            .unwrap();
    }
}
