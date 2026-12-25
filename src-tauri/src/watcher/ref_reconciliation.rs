use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::{Code, TrunkError};

use super::repo_changed::{REPO_CHANGED, RepoChanged};
use crate::activity::Activity;
use crate::remote_ops::wait_background_idle;
use crate::repo_path::RepoPath;
use crate::state::{
    CommitCache, GraphRebuild, ReconciledGraph, RefVisibilityState, RepoState, RunningOp,
};

/// The repositories whose graph is being reconciled with their refs, at most once each.
#[derive(Clone, Default)]
pub(super) struct RefReconciliations(Arc<Mutex<HashMap<RepoPath, Progress>>>);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Progress {
    Running,
    /// The refs changed again, so the running reconciliation has to read them once more.
    Outdated,
}

impl RefReconciliations {
    /// Whether the caller is to reconcile `repo`, which it is not while another is at it.
    pub(super) fn begin(&self, repo: &RepoPath) -> bool {
        let mut running = self.0.lock().unwrap();
        if let Some(progress) = running.get_mut(repo) {
            *progress = Progress::Outdated;
            return false;
        }

        running.insert(repo.clone(), Progress::Running);
        true
    }

    /// Records that the refs are read from here on, so an earlier change is covered.
    fn read_refs_now(&self, repo: &RepoPath) {
        self.0
            .lock()
            .unwrap()
            .insert(repo.clone(), Progress::Running);
    }

    /// Whether the reconciliation of `repo` is over, which another ref change prevents.
    fn finish(&self, repo: &RepoPath) -> bool {
        let mut running = self.0.lock().unwrap();
        if running.get(repo) == Some(&Progress::Outdated) {
            return false;
        }

        running.remove(repo);
        true
    }
}

pub(super) struct RefReconciliation<R: Runtime> {
    pub(super) repo: RepoPath,
    /// The Git directory the repository shares with its worktrees, whose background fetch
    /// is waited for.
    pub(super) common: PathBuf,
    pub(super) app: AppHandle<R>,
    pub(super) activity: Activity,
    pub(super) reconciliations: RefReconciliations,
}

impl<R: Runtime> RefReconciliation<R> {
    pub(super) async fn run(self) {
        let running = self.app.state::<RunningOp>();
        loop {
            let _fetch_held_off = wait_background_idle(&running.0, &self.common).await;
            self.reconciliations.read_refs_now(&self.repo);
            self.announce(self.reconcile().await);

            if self.reconciliations.finish(&self.repo) {
                break;
            }
        }
    }

    async fn reconcile(&self) -> Result<Option<ReconciledGraph>, TrunkError> {
        let repository = self
            .app
            .state::<RepoState>()
            .repository(&self.repo)
            .ok_or_else(|| TrunkError::new(Code::NotOpen, "Repository closed"))?;

        GraphRebuild::new(
            self.activity.clone(),
            &self.app.state::<CommitCache>(),
            &self.app.state::<RefVisibilityState>(),
        )
        .reconcile_refs(self.repo.clone(), repository)
        .await
    }

    fn announce(&self, reconciled: Result<Option<ReconciledGraph>, TrunkError>) {
        let change = match reconciled {
            Ok(Some(graph)) => RepoChanged::reconciled(self.repo.clone(), &graph),
            Ok(None) => return,
            Err(error) if error.code == Code::NotOpen => return,
            Err(_) => RepoChanged::whole_repo(self.repo.clone()),
        };

        let _ = REPO_CHANGED.emit(&self.app, &change);
    }
}
