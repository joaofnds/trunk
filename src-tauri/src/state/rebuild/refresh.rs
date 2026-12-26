use trunk_git::error::TrunkError;
use trunk_git::graph_input::{GraphSnapshot, RefVisibility};

use super::GraphRebuild;
use crate::ref_state::RefState;
use crate::repo_path::RepoPath;
use crate::state::graph_cache::{GraphTicket, PublishedGraph};
use crate::state::graph_read::read_graph;
use crate::state::graph_revision::GraphRevision;
use crate::state::open_repos::OpenRepo;
use crate::state::session_id::SessionId;

impl GraphRebuild<'_> {
    pub(crate) async fn refresh_worktree_in_session(
        &self,
        path: RepoPath,
        repository: OpenRepo,
        session: SessionId,
    ) -> Result<GraphSnapshot, TrunkError> {
        let (_gate, ticket) = self.cache.begin_rebuild(&path, session).await?;

        self.refresh_locked(path, repository, ticket.requiring_fresh())
            .await
    }

    /// # Errors
    ///
    /// Returns repository, capture or publication errors.
    ///
    /// # Panics
    ///
    /// Panics when the cache lock is poisoned.
    pub async fn reconcile_refs(
        &self,
        path: RepoPath,
        repository: OpenRepo,
    ) -> Result<Option<ReconciledGraph>, TrunkError> {
        let session = self.cache.capture_session(&path)?;
        self.reconcile_refs_in_session(path, repository, session)
            .await
    }

    pub(crate) async fn reconcile_refs_in_session(
        &self,
        path: RepoPath,
        repository: OpenRepo,
        session: SessionId,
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
        let shown = self.cache.versioned_in_session(&path, session)?;

        Ok(Some(ReconciledGraph {
            revision: shown.revision,
            worktree_context_changed,
        }))
    }

    async fn refresh_locked(
        &self,
        path: RepoPath,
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
    pub revision: GraphRevision,
    pub worktree_context_changed: bool,
}

fn refresh(
    repository: &OpenRepo,
    previous: Option<(GraphSnapshot, RefState)>,
    visibility: RefVisibility,
) -> Result<(GraphSnapshot, RefState), TrunkError> {
    let mut repo = git2::Repository::open(repository.location())?;
    if let Some((snapshot, captured)) = previous
        && RefState::read(&repo)? == captured
    {
        let dirty = trunk_git::status::worktree_dirty(&repo);
        if RefState::read(&repo)? == captured {
            return Ok((snapshot.with_worktree_dirty(dirty), captured));
        }
    }

    read_graph(&mut repo, &repository.commits)?.laid_out(visibility)
}

#[cfg(test)]
mod tests;
