use crate::resolution::{self, OrphanReason};
use crate::test_review::ReviewRepo;

impl ReviewRepo {
    /// Whether each comment of the active review still finds the commit it is on, or why not.
    pub(crate) fn resolved_commits(&self) -> Vec<Result<(), OrphanReason>> {
        resolution::of_commit_threads(&self.store, &self.canonical, None)
            .unwrap()
            .into_iter()
            .map(|comment| {
                assert_eq!(comment.resolvable, comment.reason.is_none());
                comment.reason.map_or(Ok(()), Err)
            })
            .collect()
    }
}
