use trunk_git::error::TrunkError;
use trunk_git::graph_input::GraphSnapshot;

use super::GraphRebuild;
use crate::ref_state::RefState;
use crate::repo_path::RepoPath;
use crate::state::graph_cache::{GraphTicket, Publication};

impl GraphRebuild<'_> {
    /// Publishes `snapshot` under the refs hidden now, laying it out again when they changed
    /// while it was read.
    pub(super) async fn publish(
        &self,
        path: &RepoPath,
        ticket: GraphTicket,
        mut snapshot: GraphSnapshot,
        refs: Option<RefState>,
    ) -> Result<GraphSnapshot, TrunkError> {
        for _ in 0..3 {
            let visibility = self.ref_visibility.get(path);
            if snapshot.visibility() != &visibility {
                snapshot = self
                    .activity
                    .run_blocking(move || Ok(snapshot.with_visibility(visibility)))
                    .await?;
            }

            // Visibility cannot change between this comparison and publication.
            let visibility = self.ref_visibility.0.lock().unwrap();
            if visibility.get(path).cloned().unwrap_or_default() == *snapshot.visibility() {
                let mut cache = self.cache.graphs.lock().unwrap();
                let publication = cache.publish(path, ticket, snapshot, refs)?;
                drop(cache);
                drop(visibility);

                return Ok(self.finish(path, publication));
            }
        }

        let mut cache = self.cache.graphs.lock().unwrap();
        cache.retain_current(path, ticket)
    }

    /// Publishes a graph laid out under a visibility the user has just chosen, and records
    /// that visibility with it.
    pub(super) fn publish_relayout(
        &self,
        path: &RepoPath,
        snapshot: GraphSnapshot,
        refs: Option<RefState>,
        ticket: GraphTicket,
    ) -> Result<GraphSnapshot, TrunkError> {
        let mut visibility = self.ref_visibility.0.lock().unwrap();
        let mut cache = self.cache.graphs.lock().unwrap();
        cache.require_latest(path, ticket)?;
        let shown = cache.published(path);
        let refs = refs.or_else(|| shown?.checked_refs().cloned());
        let publication = cache.publish(path, ticket, snapshot, refs)?;
        drop(cache);
        visibility.insert(path.to_owned(), publication.graph.visibility().clone());
        drop(visibility);

        Ok(self.finish(path, publication))
    }

    fn finish(&self, path: &RepoPath, publication: Publication) -> GraphSnapshot {
        // Lay out the other worktree state now, so the first edit only selects its plan.
        let graph = publication.graph.clone();
        drop(self.activity.spawn_blocking(move || {
            graph.lay_out_unobserved_worktree_state();
        }));

        if publication.replaced_history {
            self.cache.announce_publication(path, &publication.graph);
        }
        publication.graph
    }
}

#[cfg(test)]
mod tests;
