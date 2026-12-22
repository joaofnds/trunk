use std::collections::HashMap;
use std::sync::Mutex;

use trunk_git::branch_name::BranchName;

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

    pub(super) fn find(&self, path: &str, number: u64) -> Option<Deletion> {
        self.lock()
            .kept
            .get(&number)
            .filter(|deletion| deletion.path == path)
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
    pub(super) path: String,
    pub(super) name: BranchName,
    pub(super) tip: git2::Oid,
    pub(super) settings: Settings,
}
