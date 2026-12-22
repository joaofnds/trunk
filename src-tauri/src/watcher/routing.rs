use std::path::{Path, PathBuf};

use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Runtime};
use trunk_watch::changes::{Changes, Paths};
use trunk_watch::git_dirs::{GitDirs, PathKind};
use trunk_watch::ignores::Ignores;
use trunk_watch::roots::root_forms;

use super::ref_reconciliation::{RefReconciliation, RefReconciliations};
use super::repo_changed::{RepoChanged, publish_worktree_change};
use crate::activity::Activity;

/// Tells the subscribers of one repository what each batch of changes was to it.
pub(super) struct ChangeRouter<R: Runtime> {
    repository: PathBuf,
    roots: Vec<PathBuf>,
    git: Option<GitDirs>,
    ignores: Ignores,
    app: AppHandle<R>,
    reconciliations: RefReconciliations,
}

/// What routing a batch did.
pub(super) enum Routed {
    /// Nothing in the batch concerned a subscriber.
    Nothing,
    /// Subscribers were told, or will be once the ref reconciliation this
    /// holds, or one already running, ends.
    Published(Option<JoinHandle<()>>),
}

/// What of a repository a batch changed.
enum Extent {
    Nothing,
    Refs,
    /// The work tree or the index, with every path the batch touched.
    Worktree(Vec<PathBuf>),
}

impl<R: Runtime> ChangeRouter<R> {
    pub(super) fn new(
        repository: &Path,
        git: Option<GitDirs>,
        app: AppHandle<R>,
        reconciliations: RefReconciliations,
    ) -> Self {
        Self {
            repository: repository.to_owned(),
            roots: root_forms(repository),
            git,
            ignores: Ignores::of(repository),
            app,
            reconciliations,
        }
    }

    pub(super) fn route(&mut self, changed: Changes) -> Routed {
        let Ok(activity) = Activity::for_app(&self.app) else {
            return Routed::Nothing;
        };
        let Changes::Paths(changed) = changed else {
            return self.publish(RepoChanged::whole_repo(self.repository.to_string_lossy()));
        };

        match self.extent(changed) {
            Extent::Nothing => Routed::Nothing,
            Extent::Refs => Routed::Published(self.reconcile_refs(activity)),
            Extent::Worktree(paths) => self.publish(RepoChanged::scoped_to(
                &self.repository,
                &self.roots,
                &paths,
            )),
        }
    }

    fn extent(&mut self, changed: Paths) -> Extent {
        let ignores = self.ignores.view().ok();
        let mut relevant = Vec::new();
        let mut worktree = false;

        for path in changed {
            let kind = self
                .git
                .as_ref()
                .map_or(PathKind::Worktree, |git| git.classify(&path));
            let git_ignores_it = kind == PathKind::Worktree
                && ignores
                    .as_ref()
                    .is_some_and(|ignores| ignores.ignores(&path));
            if git_ignores_it || kind == PathKind::Bookkeeping {
                continue;
            }

            worktree |= kind != PathKind::Refs;
            relevant.push(path);
        }

        if worktree {
            Extent::Worktree(relevant)
        } else if relevant.is_empty() {
            Extent::Nothing
        } else {
            Extent::Refs
        }
    }

    fn publish(&self, change: RepoChanged) -> Routed {
        let _ = publish_worktree_change(&self.app, change);
        Routed::Published(None)
    }

    /// Starts reconciling the graph with the refs, unless a reconciliation already running
    /// will read them again.
    fn reconcile_refs(&self, activity: Activity) -> Option<JoinHandle<()>> {
        let repo = self.repository.to_string_lossy().to_string();
        if !self.reconciliations.begin(&repo) {
            return None;
        }

        let reconciliation = RefReconciliation {
            repo,
            common: self
                .git
                .as_ref()
                .map(|git| git.common().to_string_lossy().to_string()),
            app: self.app.clone(),
            activity,
            reconciliations: self.reconciliations.clone(),
        };
        Some(tauri::async_runtime::spawn(reconciliation.run()))
    }
}

#[cfg(test)]
mod tests;
