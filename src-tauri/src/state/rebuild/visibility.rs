use trunk_git::error::TrunkError;
use trunk_git::graph_input::RefVisibility;

use super::GraphRebuild;
use crate::state::open_repos::RepoState;
use crate::state::published_graphs::VersionedGraph;
use crate::state::repo_session::RepoSession;

impl GraphRebuild<'_> {
    pub(crate) async fn set_visibility_in_session(
        &self,
        session: RepoSession<'_>,
        visibility: RefVisibility,
        repositories: &RepoState,
    ) -> Result<VersionedGraph, TrunkError> {
        let (_gate, ticket) = self.cache.begin_rebuild(session).await?;

        if let Some(cached) = self.cache.snapshot(session.path) {
            let snapshot = self
                .activity
                .run_blocking(move || Ok(cached.with_visibility(visibility)))
                .await?;
            self.publish_relayout(session.path, snapshot, None, ticket)?;
        } else {
            let repository = repositories.snapshot().repository(session.path)?.clone();
            let (snapshot, refs) = self
                .activity
                .run_blocking(move || repository.read_graph()?.laid_out(visibility))
                .await?;
            self.publish_relayout(session.path, snapshot, Some(refs), ticket.requiring_fresh())?;
        }

        self.cache.versioned_in_session(session)
    }
}

#[cfg(test)]
mod tests;
