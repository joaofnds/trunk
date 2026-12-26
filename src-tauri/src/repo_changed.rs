use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::{Code, TrunkError};
use ts_rs::TS;

use crate::event::Event;
use crate::repo_path::RepoPath;
use crate::state::{GraphRevision, PublishedGraphs, ReconciledGraph, RepoSession};

pub(crate) const REPO_CHANGED: Event<RepoChanged> = Event::named("repo-changed");

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq, TS)]
pub struct RepoChanged {
    pub repo: RepoPath,
    pub change: WhatChanged,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WhatChanged {
    /// The writer could not say, so anything may have, and every subscriber refreshes.
    Unscoped,
    /// These files, relative to the repository's root and sorted.
    Files { paths: Vec<String> },
    Refs {
        revision: GraphRevision,
        worktree_context_changed: bool,
    },
    /// A command of Trunk's own ended. It has no revision where no graph could be
    /// published for what it left.
    Command { revision: Option<GraphRevision> },
    /// The server that answered for the repository ended and this one took its place. It
    /// numbers its graphs from its own start, so the window forgets the number of the
    /// graph it shows and reads again what it shows.
    ServerReplaced,
}

impl RepoChanged {
    #[must_use]
    pub const fn whole_repo(repo: RepoPath) -> Self {
        Self {
            repo,
            change: WhatChanged::Unscoped,
        }
    }

    #[must_use]
    pub(crate) fn completed(repo: RepoPath, cache: &PublishedGraphs) -> Self {
        let revision = cache.checked_revision(&repo);

        Self {
            repo,
            change: WhatChanged::Command { revision },
        }
    }

    #[must_use]
    pub(crate) const fn reconciled(repo: RepoPath, graph: &ReconciledGraph) -> Self {
        Self {
            repo,
            change: WhatChanged::Refs {
                revision: graph.revision,
                worktree_context_changed: graph.worktree_context_changed,
            },
        }
    }

    /// A change of `files`, each relative to the root of `repo`. The root itself, or a path
    /// that names no file under it, leaves the change unscoped rather than naming a file no
    /// subscriber can match.
    #[must_use]
    pub fn scoped_to(repo: RepoPath, files: &[PathBuf]) -> Self {
        let names: Option<Vec<String>> = files.iter().map(|file| as_git_names(file)).collect();
        let Some(mut paths) = names.filter(|names| !names.is_empty()) else {
            return Self::whole_repo(repo);
        };

        paths.sort_unstable();
        paths.dedup();

        Self {
            repo,
            change: WhatChanged::Files { paths },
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

/// Tells the window what reading a repository's refs again came to, in the opening `session`
/// the reading began in.
pub(crate) fn announce_reconciled<R: Runtime>(
    app: &AppHandle<R>,
    session: RepoSession<'_>,
    reconciled: &Result<Option<ReconciledGraph>, TrunkError>,
) {
    match reconciled {
        Ok(Some(graph)) => {
            REPO_CHANGED.emit(app, &RepoChanged::reconciled(session.path.clone(), graph));
        }
        Ok(None) => {}
        Err(error) if error.code == Code::NotOpen => {}
        Err(_) => announce_unreconciled(app, session),
    }
}

/// Has the window read the repository for itself, unless the opening `session` is over.
pub(crate) fn announce_unreconciled<R: Runtime>(app: &AppHandle<R>, session: RepoSession<'_>) {
    if app.state::<PublishedGraphs>().is_open(session) {
        REPO_CHANGED.emit(app, &RepoChanged::whole_repo(session.path.clone()));
    }
}

#[cfg(test)]
pub(crate) mod test_reports;
#[cfg(test)]
mod tests;
