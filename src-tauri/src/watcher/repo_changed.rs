use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, Runtime};

/// The `repo-changed` payload.
///
/// `paths` names the files the change touched, relative to the repository root
/// and sorted, so a subscriber can tell whether a write concerns what it is
/// showing. An empty `paths` means the writer could not say, and every
/// subscriber refreshes: that is what the command sites emit, since a commit or
/// a checkout changes more than any list they could give.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct RepoChanged {
    pub repo: String,
    pub paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graph_revision: Option<u64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub refs_only: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub command_completed: bool,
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
            repo: repo.into(),
            paths: Vec::new(),
            graph_revision: Some(graph.revision),
            refs_only: !graph.worktree_context_changed,
            command_completed: false,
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
            repo: repo_string,
            paths,
            graph_revision: None,
            refs_only: false,
            command_completed: false,
        }
    }
}

/// Marks the cached graph unchecked, then tells subscribers the working tree changed.
/// # Errors
/// Returns the emit failure. The cache is already marked unchecked by then.
pub fn publish_worktree_change<R: Runtime>(
    app: &AppHandle<R>,
    change: RepoChanged,
) -> tauri::Result<()> {
    app.state::<crate::state::CommitCache>()
        .invalidate(&change.repo);
    app.emit("repo-changed", change)
}

#[cfg(test)]
mod tests;
