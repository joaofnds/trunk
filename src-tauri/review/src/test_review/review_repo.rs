mod commit_set;
mod drafts;
mod replies;
mod reviews;
mod threads;

pub(crate) use commit_set::member;

use std::fmt::Debug;
use std::path::{Path, PathBuf};

use rusqlite::Transaction;
use trunk_git::error::{Code, TrunkError};

use crate::reviewdb::{self, Store};
use crate::test_context::TestContext;

pub(crate) struct ReviewRepo {
    pub(crate) context: TestContext,
    pub(crate) store: Store,
    pub(crate) canonical: PathBuf,
}

impl ReviewRepo {
    pub(crate) fn empty() -> Self {
        Self::over(TestContext::new_empty())
    }

    pub(crate) fn new() -> Self {
        Self::holding("one")
    }

    pub(crate) fn holding(content: &str) -> Self {
        Self::over(
            TestContext::builder()
                .with_file("a.txt", content)
                .with_commit("c1")
                .build(),
        )
    }

    pub(crate) fn over(context: TestContext) -> Self {
        let store = reviewdb::open(context.data_dir()).unwrap();
        let canonical = context.repo_path().canonicalize().unwrap();

        Self {
            context,
            store,
            canonical,
        }
    }

    pub(crate) fn storing_under(self, data_dir: &Path) -> Self {
        let store = reviewdb::open(data_dir).unwrap();

        Self { store, ..self }
    }

    /// Another repository, whose reviews the same store holds.
    pub(crate) fn beside(&self) -> Self {
        Self::empty().storing_under(self.context.data_dir())
    }

    /// The same repository and store, as a restart finds them.
    pub(crate) fn reopened(self) -> Self {
        let Self { context, store, .. } = self;
        drop(store);

        Self::over(context)
    }

    pub(crate) fn refusal_of<T: Debug>(
        &self,
        change: impl FnOnce(&Transaction, &Path) -> Result<T, TrunkError>,
    ) -> Code {
        self.store
            .write(|transaction| change(transaction, &self.canonical))
            .unwrap_err()
            .code
    }

    pub(crate) fn edit(&self, content: &str) {
        self.edit_file("a.txt", content);
    }

    pub(crate) fn edit_file(&self, name: &str, content: &str) {
        std::fs::write(self.context.repo_path().join(name), content).unwrap();
    }
}
