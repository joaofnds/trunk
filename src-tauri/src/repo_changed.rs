use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::{Code, TrunkError};
use ts_rs::TS;

use crate::event::Event;
use crate::repo_path::RepoPath;
use crate::state::{GraphRevision, PublishedGraphs, ReconciledGraph, SessionId};

pub(crate) const REPO_CHANGED: Event<RepoChanged> = Event::named("repo-changed");

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq, TS)]
pub struct RepoChanged {
    pub repo: RepoPath,
    /// The files the change touched, relative to the repository's root and sorted. Empty
    /// where the writer could not say, so every subscriber refreshes.
    pub paths: Vec<String>,
    pub graph_revision: Option<GraphRevision>,
    pub refs_only: bool,
    pub command_completed: bool,
    /// The server that answered for the repository ended and this one took its place. It
    /// numbers its graphs from its own start, so the window forgets the number of the
    /// graph it shows and reads again what it shows.
    pub server_replaced: bool,
}

impl RepoChanged {
    #[must_use]
    pub const fn whole_repo(repo: RepoPath) -> Self {
        Self {
            repo,
            paths: Vec::new(),
            graph_revision: None,
            refs_only: false,
            command_completed: false,
            server_replaced: false,
        }
    }

    #[must_use]
    pub fn completed(repo: RepoPath, cache: &PublishedGraphs) -> Self {
        let graph_revision = cache.checked_revision(&repo);

        Self {
            graph_revision,
            command_completed: true,
            ..Self::whole_repo(repo)
        }
    }

    #[must_use]
    pub(crate) fn reconciled(repo: RepoPath, graph: &ReconciledGraph) -> Self {
        Self {
            graph_revision: Some(graph.revision),
            refs_only: !graph.worktree_context_changed,
            ..Self::whole_repo(repo)
        }
    }

    /// A change of `files`, each relative to the root of `repo`. The root itself, or a path
    /// that names no file under it, leaves the change unscoped rather than naming a file no
    /// subscriber can match.
    #[must_use]
    pub fn scoped_to(repo: RepoPath, files: &[PathBuf]) -> Self {
        let names: Option<Vec<String>> = files.iter().map(|file| as_git_names(file)).collect();
        let Some(mut paths) = names else {
            return Self::whole_repo(repo);
        };

        paths.sort_unstable();
        paths.dedup();

        Self {
            paths,
            ..Self::whole_repo(repo)
        }
    }
}

/// `file` with the `/` git puts between folders on every system. `None` where it names no
/// file under a root, or where a part of it is not text.
fn as_git_names(file: &Path) -> Option<String> {
    let mut parts = Vec::new();
    for component in file.components() {
        let Component::Normal(part) = component else {
            return None;
        };

        parts.push(part.to_str()?);
    }

    (!parts.is_empty()).then(|| parts.join("/"))
}

pub fn publish_worktree_change<R: Runtime>(app: &AppHandle<R>, change: &RepoChanged) {
    app.state::<PublishedGraphs>().invalidate(&change.repo);
    REPO_CHANGED.emit(app, change);
}

/// Tells the window what reading the refs of `repo` again came to, in the opening `session`
/// the reading began in.
pub(crate) fn announce_reconciled<R: Runtime>(
    app: &AppHandle<R>,
    repo: &RepoPath,
    session: SessionId,
    reconciled: &Result<Option<ReconciledGraph>, TrunkError>,
) {
    match reconciled {
        Ok(Some(graph)) => {
            REPO_CHANGED.emit(app, &RepoChanged::reconciled(repo.clone(), graph));
        }
        Ok(None) => {}
        Err(error) if error.code == Code::NotOpen => {}
        Err(_) => announce_unreconciled(app, repo, session),
    }
}

/// Has the window read `repo` for itself, unless the opening `session` is over.
pub(crate) fn announce_unreconciled<R: Runtime>(
    app: &AppHandle<R>,
    repo: &RepoPath,
    session: SessionId,
) {
    if app.state::<PublishedGraphs>().session_id(repo) == Some(session) {
        REPO_CHANGED.emit(app, &RepoChanged::whole_repo(repo.clone()));
    }
}

#[cfg(test)]
mod tests;
