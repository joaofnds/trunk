use trunk_git::error::{Code, TrunkError};
use trunk_git::graph_input::{GraphSnapshot, RefVisibility};

use super::GraphRebuild;
use crate::ref_state::RefState;
use crate::state::graph_cache::{GraphTicket, PublishedGraph};
use crate::state::graph_read::read_graph;
use crate::state::open_repos::OpenRepo;

impl GraphRebuild<'_> {
    /// Refresh worktree state against a checked history, recapturing only changed refs.
    ///
    /// # Errors
    ///
    /// Returns repository read errors, `not_open` after close/reopen, or
    /// `graph_changed` when a concurrent write invalidates the observation.
    ///
    /// # Panics
    ///
    /// Panics when a shared state lock is poisoned.
    pub(crate) async fn refresh_worktree_in_session(
        &self,
        path: String,
        repository: OpenRepo,
        session: u64,
    ) -> Result<GraphSnapshot, TrunkError> {
        let (_gate, ticket) = self.cache.begin_rebuild(&path, session).await?;

        self.refresh_locked(path, repository, ticket.requiring_fresh())
            .await
    }

    /// Reconcile a ref notification against the last checked capture, without recapturing
    /// duplicates from fetch and the filesystem watcher.
    ///
    /// # Errors
    ///
    /// Returns repository, capture or publication errors.
    ///
    /// # Panics
    ///
    /// Panics when the cache lock is poisoned.
    pub async fn reconcile_refs(
        &self,
        path: String,
        repository: OpenRepo,
    ) -> Result<Option<ReconciledGraph>, TrunkError> {
        let session = self.cache.capture_session(&path)?;
        self.reconcile_refs_in_session(path, repository, session)
            .await
    }

    /// Reconcile only the opening session that admitted a remote job.
    ///
    /// # Errors
    /// Returns capture errors or `not_open` when that session has closed.
    ///
    /// # Panics
    /// Panics when a shared state lock is poisoned.
    pub(crate) async fn reconcile_refs_in_session(
        &self,
        path: String,
        repository: OpenRepo,
        session: u64,
    ) -> Result<Option<ReconciledGraph>, TrunkError> {
        let _gate = self.cache.lock_rebuild(&path).await;
        let probe = repository.location().to_owned();
        let refs = self
            .activity
            .run_blocking(move || {
                let repo = git2::Repository::open(probe)?;
                RefState::read(&repo)
            })
            .await?;
        let (ticket, worktree_context_changed) = {
            let mut cache = self.cache.graphs.lock().unwrap();
            cache.require_session(&path, session)?;
            let shown = cache
                .published(&path)
                .and_then(PublishedGraph::checked_refs);
            if shown == Some(&refs) {
                return Ok(None);
            }

            let worktree_context_changed =
                shown.is_none_or(|shown| refs.changes_worktree_context(shown));
            (
                cache.begin(&path)?.requiring_fresh(),
                worktree_context_changed,
            )
        };
        self.refresh_locked(path.clone(), repository, ticket)
            .await?;
        let read = self
            .cache
            .read_versioned_with_session(&path, None, |_, version| {
                Some(ReconciledGraph {
                    revision: version.revision,
                    worktree_context_changed,
                })
            })?;
        if read.session != session {
            return Err(TrunkError::new(Code::NotOpen, "Repository session closed"));
        }

        Ok(read.value)
    }

    async fn refresh_locked(
        &self,
        path: String,
        repository: OpenRepo,
        ticket: GraphTicket,
    ) -> Result<GraphSnapshot, TrunkError> {
        let previous = {
            let cache = self.cache.graphs.lock().unwrap();
            cache
                .published(&path)
                .and_then(|shown| Some((shown.graph.clone(), shown.captured_refs()?.clone())))
        };
        let visibility = self.ref_visibility.get(&path);

        let (snapshot, refs) = self
            .activity
            .run_blocking(move || refresh(&repository, previous, visibility))
            .await?;

        #[cfg(test)]
        self.cache.finish_refresh_observation();

        self.publish(&path, ticket, snapshot, refs).await
    }
}

pub struct ReconciledGraph {
    pub revision: u64,
    pub worktree_context_changed: bool,
}

/// The graph as it stands, reading only the work tree's state when no ref has moved since
/// `previous` was captured.
fn refresh(
    repository: &OpenRepo,
    previous: Option<(GraphSnapshot, RefState)>,
    visibility: RefVisibility,
) -> Result<(GraphSnapshot, Option<RefState>), TrunkError> {
    let mut repo = git2::Repository::open(repository.location())?;
    if let Some((snapshot, captured)) = previous
        && RefState::read(&repo)? == captured
    {
        let dirty = trunk_git::status::worktree_dirty(&repo);
        if RefState::read(&repo)? == captured {
            return Ok((snapshot.with_worktree_dirty(dirty), Some(captured)));
        }
    }

    read_graph(&mut repo, &repository.commits)?.laid_out(visibility)
}

#[cfg(test)]
mod tests;
