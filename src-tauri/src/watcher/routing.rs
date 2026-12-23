use std::path::{Path, PathBuf};

use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Runtime};
use trunk_watch::batch::Batch;
use trunk_watch::git_dirs::{GitDirs, PathKind};
use trunk_watch::roots::root_forms;

use super::ref_reconciliation::{RefReconciliation, RefReconciliations};
use super::repo_changed::{RepoChanged, publish_worktree_change};
use crate::activity::Activity;

/// Tells the subscribers of one repository what each batch of changes was to it.
pub(super) struct ChangeRouter<R: Runtime> {
    repository: PathBuf,
    roots: Vec<PathBuf>,
    common: PathBuf,
    app: AppHandle<R>,
    reconciliations: RefReconciliations,
}

impl<R: Runtime> ChangeRouter<R> {
    pub(super) fn new(
        repository: &Path,
        git: &GitDirs,
        app: AppHandle<R>,
        reconciliations: RefReconciliations,
    ) -> Self {
        Self {
            repository: repository.to_owned(),
            roots: root_forms(repository),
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

        let _ = publish_worktree_change(&self.app, self.change_of(batch));
        None
    }

    fn change_of(&self, batch: Batch) -> RepoChanged {
        match batch {
            Batch::Unscoped => RepoChanged::whole_repo(self.repository.to_string_lossy()),
            Batch::Paths(paths) => {
                let changed: Vec<PathBuf> = paths.into_iter().map(|(path, _)| path).collect();
                RepoChanged::scoped_to(&self.repository, &self.roots, &changed)
            }
        }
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
            common: self.common.clone(),
            app: self.app.clone(),
            activity,
            reconciliations: self.reconciliations.clone(),
        };
        Some(tauri::async_runtime::spawn(reconciliation.run()))
    }
}
