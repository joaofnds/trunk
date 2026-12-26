use trunk_git::error::TrunkError;
use trunk_git::graph_input::RefVisibility;

use super::GraphRebuild;
use crate::repo_path::RepoPath;
use crate::state::open_repos::RepoState;
use crate::state::published_graphs::VersionedGraph;
use crate::state::session_id::SessionId;

impl GraphRebuild<'_> {
    pub(crate) async fn set_visibility_in_session(
        &self,
        path: &RepoPath,
        session: SessionId,
        visibility: RefVisibility,
        repositories: &RepoState,
    ) -> Result<VersionedGraph, TrunkError> {
        let (_gate, ticket) = self.cache.begin_rebuild(path, session).await?;

        if let Some(cached) = self.cache.snapshot(path) {
            let snapshot = self
                .activity
                .run_blocking(move || Ok(cached.with_visibility(visibility)))
                .await?;
            self.publish_relayout(path, snapshot, None, ticket)?;
        } else {
            let repository = repositories.snapshot().repository(path)?.clone();
            let (snapshot, refs) = self
                .activity
                .run_blocking(move || repository.read_graph()?.laid_out(visibility))
                .await?;
            self.publish_relayout(path, snapshot, Some(refs), ticket.requiring_fresh())?;
        }

        self.cache.versioned_in_session(path, session)
    }
}

#[cfg(test)]
mod tests;
