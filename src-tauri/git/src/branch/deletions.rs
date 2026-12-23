use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use crate::branch_name::BranchName;
use crate::commit_id::CommitId;

use super::settings_edit::Settings;

/// The branches deleted in this session, each under the number its delete was given.
///
/// An undo puts one back with its settings. The settings stay here rather than travel
/// to the webview and back, because a branch's settings decide where its pushes go and
/// what its pulls bring in.
#[derive(Default)]
pub struct Deletions(Mutex<DeletionLog>);

impl Deletions {
    pub(super) fn keep(&self, deletion: Deletion) -> u64 {
        let mut log = self.lock();
        log.issued += 1;
        let number = log.issued;
        log.kept.insert(number, deletion);
        number
    }

    pub(super) fn find(&self, repo: &git2::Repository, number: u64) -> Option<Deletion> {
        self.lock()
            .kept
            .get(&number)
            .filter(|deletion| deletion.git_dir == repo.path())
            .cloned()
    }

    pub(super) fn forget(&self, number: u64) {
        self.lock().kept.remove(&number);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, DeletionLog> {
        self.0.lock().unwrap()
    }
}

#[derive(Default)]
struct DeletionLog {
    issued: u64,
    kept: HashMap<u64, Deletion>,
}

#[derive(Clone)]
pub(super) struct Deletion {
    /// The git directory of the worktree the delete was made from, since each is a tab.
    pub(super) git_dir: PathBuf,
    pub(super) name: BranchName,
    pub(super) tip: CommitId,
    pub(super) settings: Settings,
}
