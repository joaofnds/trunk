use trunk_git::error::TrunkError;
use trunk_git::graph_input::GraphSnapshot;

use super::commit_cache::CommitCache;
use super::graph_read::GraphRead;
use super::ref_visibility::RefVisibilityState;
use crate::repo_path::RepoPath;

mod publish;
mod refresh;
mod visibility;

pub use refresh::ReconciledGraph;

/// Rebuilds a repository's graph and publishes it under the refs the user hides now.
///
/// A rebuild's closure hands back a capture, never a laid-out graph, so no caller can
/// publish one laid out under a visibility of its own choosing.
///
/// Every path that takes both locks takes the visibility lock before the cache lock.
pub struct GraphRebuild<'a> {
    activity: crate::activity::Activity,
    cache: &'a CommitCache,
    ref_visibility: &'a RefVisibilityState,
}

impl<'a> GraphRebuild<'a> {
    #[must_use]
    pub const fn new(
        activity: crate::activity::Activity,
        cache: &'a CommitCache,
        ref_visibility: &'a RefVisibilityState,
    ) -> Self {
        Self {
            activity,
            cache,
            ref_visibility,
        }
    }

    /// Look up the visibility set for `path`, run `walk` off the calling task to capture the
    /// repository, lay the capture out under the visibility just looked up, and write the
    /// resulting snapshot into the cache under `path`.
    ///
    /// Production `walk` closures use `read_graph` to capture and stamp ref inputs.
    /// The closure cannot choose the published visibility: this owner reads its latest
    /// value and checks the opening session and publication generation before writing.
    ///
    /// # Errors
    ///
    /// Returns whatever `walk` returns, and `spawn_error` when the blocking task cannot be
    /// joined. The cache is left untouched on either error.
    ///
    /// # Panics
    ///
    /// Panics when the cache's lock is poisoned.
    pub async fn rebuild<F, S>(&self, path: RepoPath, walk: F) -> Result<GraphSnapshot, TrunkError>
    where
        F: FnOnce() -> Result<S, TrunkError> + Send + 'static,
        S: Into<GraphRead> + Send + 'static,
    {
        let session = self.cache.capture_session(&path)?;

        self.rebuild_in_session(path, session, walk).await
    }

    /// `rebuild`, for the opening `session` that owned a completed change.
    pub(crate) async fn rebuild_in_session<F, S>(
        &self,
        path: RepoPath,
        session: u64,
        walk: F,
    ) -> Result<GraphSnapshot, TrunkError>
    where
        F: FnOnce() -> Result<S, TrunkError> + Send + 'static,
        S: Into<GraphRead> + Send + 'static,
    {
        let (_gate, ticket) = self.cache.begin_rebuild(&path, session).await?;
        let read: GraphRead = self.activity.run_blocking(walk).await?.into();
        if read.changed {
            return self
                .cache
                .graphs
                .lock()
                .unwrap()
                .retain_current(&path, ticket);
        }

        let refs = read.ref_state;
        let visibility = self.ref_visibility.get(&path);
        let snapshot = self
            .activity
            .run_blocking(move || Ok(GraphSnapshot::new(read.source, visibility)))
            .await?;

        self.publish(&path, ticket, snapshot, refs).await
    }
}

#[cfg(test)]
mod tests;
