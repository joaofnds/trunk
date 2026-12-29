use trunk_git::environment::Environment;
use trunk_git::error::TrunkError;

use crate::channel::Channel;
use crate::doc::{CheckoutPaths, ReviewDoc, Shown, render_review_doc};
use crate::reviewdb::ids::{ReviewId, ThreadId};
use crate::test_review::ReviewRepo;

impl ReviewRepo {
    pub(crate) fn document(&self, review: &ReviewId) -> String {
        let every_thread = self.threads_shown_to(Channel::Human, review);

        self.document_showing(review, &every_thread).unwrap()
    }

    pub(crate) fn document_showing(
        &self,
        review: &ReviewId,
        threads: &[ThreadId],
    ) -> Result<String, TrunkError> {
        let doc = ReviewDoc {
            review_id: review,
            reader: Channel::Human,
            shown: Shown::Only(threads),
        };

        render_review_doc(
            &self.store,
            &self.canonical,
            &doc,
            &CheckoutPaths::of(&self.context.repo()),
            &Environment::default(),
        )
    }
}
