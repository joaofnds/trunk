use trunk_git::error::{Code, TrunkError};
use trunk_git::graph_input::{GraphSnapshot, RefVisibility};

use super::GraphRebuild;
use crate::repo_path::RepoPath;
use crate::state::commit_cache::GraphVersion;
use crate::state::open_repos::RepoState;

impl GraphRebuild<'_> {
    pub(crate) async fn set_visibility_in_session<T>(
        &self,
        path: &RepoPath,
        session: u64,
        visibility: RefVisibility,
        repositories: &RepoState,
        render: impl FnOnce(&GraphSnapshot, GraphVersion) -> T,
    ) -> Result<T, TrunkError> {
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
            self.publish_relayout(path, snapshot, refs, ticket.requiring_fresh())?;
        }

        let read = self.cache.read_versioned_with_session(path, None, render)?;
        if read.session != session {
            return Err(TrunkError::new(Code::NotOpen, "Repository session closed"));
        }

        Ok(read.value)
    }
}

#[cfg(test)]
mod tests;
