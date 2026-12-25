use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime};
use ts_rs::TS;

use crate::event::Event;

pub(crate) const REPO_CHANGED: Event<RepoChanged> = Event::named("repo-changed");

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq, TS)]
pub struct RepoChanged {
    pub repo: String,
    /// The files the change touched, relative to the repository's root and sorted. Empty
    /// where the writer could not say, so every subscriber refreshes.
    pub paths: Vec<String>,
    pub graph_revision: Option<u64>,
    pub refs_only: bool,
    pub command_completed: bool,
    /// The server that answered for the repository ended and this one took its place. It
    /// numbers its graphs from its own start, so the window forgets the number of the
    /// graph it shows and reads again what it shows.
    pub server_replaced: bool,
}

/// A repository whose files are watched, and the forms of its root a reported path may
/// carry.
///
/// They are the watched path and its canonical form, because `notify` reports through
/// resolved symlinks: on macOS a repository under `/var/...` is reported under
/// `/private/var/...`, and stripping only the watched path would leave every event
/// unscoped.
#[derive(Clone)]
pub struct WatchedRepository {
    pub path: PathBuf,
    pub root_forms: Vec<PathBuf>,
}

impl RepoChanged {
    /// A change whose extent is unknown, so every subscriber refreshes.
    #[must_use]
    pub fn whole_repo(repo: impl Into<String>) -> Self {
        Self {
            repo: repo.into(),
            paths: Vec::new(),
            graph_revision: None,
            refs_only: false,
            command_completed: false,
            server_replaced: false,
        }
    }

    /// A finished command requests immediate reads and advertises only a checked graph.
    #[must_use]
    pub fn completed(repo: impl Into<String>, cache: &crate::state::CommitCache) -> Self {
        let repo = repo.into();
        let graph_revision = cache.checked_revision(&repo);
        Self {
            graph_revision,
            command_completed: true,
            ..Self::whole_repo(repo)
        }
    }

    #[must_use]
    pub(crate) fn reconciled(
        repo: impl Into<String>,
        graph: &crate::state::ReconciledGraph,
    ) -> Self {
        Self {
            graph_revision: Some(graph.revision),
            refs_only: !graph.worktree_context_changed,
            ..Self::whole_repo(repo)
        }
    }

    /// A change confined to `changed`. A path outside `repository`, or one that
    /// cannot be made relative to it, leaves the payload unscoped rather than naming a
    /// file no subscriber can match.
    #[must_use]
    pub fn scoped_to(repository: &WatchedRepository, changed: &[PathBuf]) -> Self {
        let repo_string = repository.path.to_string_lossy().to_string();
        let mut paths = Vec::with_capacity(changed.len());

        for path in changed {
            let Some(relative) = repository
                .root_forms
                .iter()
                .find_map(|root| path.strip_prefix(root).ok())
            else {
                return Self::whole_repo(repo_string);
            };

            // The root stripped against itself, so the report names the whole
            // repository rather than a file in it.
            if relative.as_os_str().is_empty() {
                return Self::whole_repo(repo_string);
            }

            paths.push(relative.to_string_lossy().replace('\\', "/"));
        }

        paths.sort_unstable();
        paths.dedup();

        Self {
            paths,
            ..Self::whole_repo(repo_string)
        }
    }
}

/// Marks the cached graph unchecked, then tells subscribers the working tree changed.
/// # Errors
/// Returns the emit failure. The cache is already marked unchecked by then.
pub fn publish_worktree_change<R: Runtime>(
    app: &AppHandle<R>,
    change: &RepoChanged,
) -> tauri::Result<()> {
    app.state::<crate::state::CommitCache>()
        .invalidate(&change.repo);
    REPO_CHANGED.emit(app, change)
}

#[cfg(test)]
mod tests;
