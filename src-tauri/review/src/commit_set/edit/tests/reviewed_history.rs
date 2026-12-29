use std::path::Path;

use tempfile::TempDir;

use crate::reviewdb;
use crate::reviewdb::{Store, commits, reviews};
use crate::test_history::TestHistory;

pub(super) struct ReviewedHistory {
    pub(super) history: TestHistory,
    pub(super) store: Store,
    _data_dir: TempDir,
}

impl ReviewedHistory {
    pub(super) fn new() -> Self {
        let data_dir = TempDir::new().unwrap();

        Self {
            history: TestHistory::new(),
            store: reviewdb::open(data_dir.path()).unwrap(),
            _data_dir: data_dir,
        }
    }

    pub(super) fn repo_path(&self) -> &Path {
        self.history.repo.workdir().unwrap()
    }

    pub(super) fn members(&self) -> Option<Vec<(git2::Oid, String)>> {
        self.store
            .read(|connection| {
                let Some(review) = reviews::active(connection, self.repo_path())? else {
                    return Ok(None);
                };

                let listed = commits::list(connection, &review)?;

                Ok(Some(
                    listed
                        .into_iter()
                        .map(|member| (member.oid.oid(), member.subject))
                        .collect(),
                ))
            })
            .unwrap()
    }
}
