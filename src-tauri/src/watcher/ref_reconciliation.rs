use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Emitter, Manager, Runtime};
use trunk_git::error::{Code, TrunkError};

use super::repo_changed::RepoChanged;
use crate::activity::Activity;
use crate::remote_ops::wait_background_idle;
use crate::state::{
    CommitCache, GraphRebuild, ReconciledGraph, RefVisibilityState, RepoState, RunningOp,
};

/// The repositories whose graph is being reconciled with their refs, at most once each.
#[derive(Clone, Default)]
pub(super) struct RefReconciliations(Arc<Mutex<HashMap<String, Progress>>>);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Progress {
    Running,
    /// The refs changed again, so the running reconciliation has to read them once more.
    Outdated,
}

impl RefReconciliations {
    /// Whether the caller is to reconcile `repo`, which it is not while another is at it.
    pub(super) fn begin(&self, repo: &str) -> bool {
        let mut running = self.0.lock().unwrap();
        if let Some(progress) = running.get_mut(repo) {
            *progress = Progress::Outdated;
            return false;
        }

        running.insert(repo.to_owned(), Progress::Running);
        true
    }

    /// Records that the refs are read from here on, so an earlier change is covered.
    fn read_refs_now(&self, repo: &str) {
        self.0
            .lock()
            .unwrap()
            .insert(repo.to_owned(), Progress::Running);
    }

    /// Whether the reconciliation of `repo` is over, which another ref change prevents.
    fn finish(&self, repo: &str) -> bool {
        let mut running = self.0.lock().unwrap();
        if running.get(repo) == Some(&Progress::Outdated) {
            return false;
        }

        running.remove(repo);
        true
    }
}

pub(super) struct RefReconciliation<R: Runtime> {
    pub(super) repo: String,
    /// The Git directory the repository shares with its worktrees, whose background fetch
    /// is waited for.
    pub(super) common: Option<PathBuf>,
    pub(super) app: AppHandle<R>,
    pub(super) activity: Activity,
    pub(super) reconciliations: RefReconciliations,
}

impl<R: Runtime> RefReconciliation<R> {
    pub(super) async fn run(self) {
        let running = self.app.state::<RunningOp>();
        loop {
            let _fetch_held_off = match &self.common {
                Some(common) => Some(wait_background_idle(&running.0, common).await),
                None => None,
            };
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
            Ok(Some(graph)) => RepoChanged::reconciled(&self.repo, &graph),
            Ok(None) => return,
            Err(error) if error.code == Code::NotOpen => return,
            Err(_) => RepoChanged::whole_repo(&self.repo),
        };

        let _ = self.app.emit("repo-changed", change);
    }
}
