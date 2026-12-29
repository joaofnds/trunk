use super::ReviewRepo;
use crate::reviewdb::drafts::{self, Draft};

impl ReviewRepo {
    pub(crate) fn autosave(&self, draft: &Draft) {
        drafts::autosave(&self.store, &self.canonical, draft, 1_000).unwrap();
    }

    pub(crate) fn draft(&self) -> Option<Draft> {
        self.store
            .read(|connection| drafts::get(connection, &self.canonical))
            .unwrap()
    }

    pub(crate) fn discard_draft(&self) {
        drafts::discard(&self.store, &self.canonical).unwrap();
    }
}
