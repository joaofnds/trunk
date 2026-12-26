use std::path::PathBuf;

use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Runtime};
use trunk_watch::batch::Batch;
use trunk_watch::git_dirs::{GitDirs, PathKind};

use super::ref_reconciliation::{RefReconciliation, RefReconciliations};
use crate::activity::Activity;
use crate::repo_changed::{RepoChanged, publish_worktree_change};
use crate::repo_path::RepoPath;

pub(super) struct ChangeRouter<R: Runtime> {
    repo: RepoPath,
    common: PathBuf,
    app: AppHandle<R>,
    reconciliations: RefReconciliations,
}

impl<R: Runtime> ChangeRouter<R> {
    pub(super) fn new(
        repo: RepoPath,
        git: &GitDirs,
        app: AppHandle<R>,
        reconciliations: RefReconciliations,
    ) -> Self {
        Self {
            repo,
            common: git.common().to_owned(),
            app,
            reconciliations,
        }
    }

    /// Tells the subscribers of `batch`. Where only refs moved they hear once the graph
    /// is reconciled with them, by the task this answers with or by one already running.
    pub(super) fn route(&self, batch: Batch) -> Option<JoinHandle<()>> {
        let activity = Activity::for_app(&self.app).ok()?;
        if batch.is_only(PathKind::Refs) {
            return self.reconcile_refs(activity);
        }

        publish_worktree_change(&self.app, &self.change_of(batch));
        None
    }

    fn change_of(&self, batch: Batch) -> RepoChanged {
        match batch {
            Batch::Unscoped => RepoChanged::whole_repo(self.repo.clone()),
            Batch::Paths(paths) => {
                let changed: Vec<PathBuf> = paths.into_iter().map(|(path, _)| path).collect();
                RepoChanged::scoped_to(self.repo.clone(), &changed)
            }
        }
    }

    fn reconcile_refs(&self, activity: Activity) -> Option<JoinHandle<()>> {
        if !self.reconciliations.begin(&self.repo) {
            return None;
        }

        let reconciliation = RefReconciliation {
            repo: self.repo.clone(),
            common: self.common.clone(),
            app: self.app.clone(),
            activity,
            reconciliations: self.reconciliations.clone(),
        };
        Some(tauri::async_runtime::spawn(reconciliation.run()))
    }
}
