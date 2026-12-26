use super::ReviewRepo;
use crate::reviewdb::ids::ReviewId;
use crate::reviewdb::reviews::{self, Review};

impl ReviewRepo {
    pub(crate) fn create_review(&self) -> ReviewId {
        self.store
            .write(|tx| reviews::create(tx, &self.canonical, 1_000))
            .unwrap()
    }

    /// Creates a review and makes it the active one.
    pub(crate) fn start_review(&self) -> ReviewId {
        self.store
            .write(|tx| reviews::create_active(tx, &self.canonical, 1_000))
            .unwrap()
    }

    pub(crate) fn switch_to(&self, review: &ReviewId) {
        self.store
            .write(|tx| reviews::set_active(tx, &self.canonical, review))
            .unwrap();
    }

    pub(crate) fn active_review(&self) -> Option<ReviewId> {
        self.store
            .read(|conn| reviews::active(conn, &self.canonical))
            .unwrap()
    }

    pub(crate) fn reviews(&self) -> Vec<Review> {
        self.store
            .read(|conn| reviews::list(conn, &self.canonical))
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
            .read(|conn| reviews::get(conn, id))
            .unwrap()
            .expect("the store holds the review")
    }

    pub(crate) fn rename(&self, review: &ReviewId, title: &str) {
        self.store
            .write(|tx| reviews::rename(tx, &self.canonical, review, title, 1_001))
            .unwrap();
    }

    pub(crate) fn send(&self, review: &ReviewId, now: i64) {
        self.store
            .write(|tx| reviews::send_batch(tx, &self.canonical, review, now))
            .unwrap();
    }

    pub(crate) fn archive(&self, review: &ReviewId, now: i64) {
        self.store
            .write(|tx| reviews::archive(tx, &self.canonical, review, now))
            .unwrap();
    }

    pub(crate) fn delete_review(&self, review: &ReviewId) {
        self.store
            .write(|tx| reviews::delete(tx, &self.canonical, review))
            .unwrap();
    }
}
