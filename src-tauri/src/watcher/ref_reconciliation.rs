use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Manager, Runtime};

use crate::activity::Activity;
use crate::remote_ops::wait_background_idle;
use crate::repo_changed::announce_reconciled;
use crate::repo_path::RepoPath;
use crate::state::{CommitCache, GraphRebuild, RefVisibilityState, RepoState, RunningOp};

#[derive(Clone, Default)]
pub(super) struct RefReconciliations(Arc<Mutex<HashMap<RepoPath, Progress>>>);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Progress {
    Running,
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
            self.reconcile().await;

            if self.reconciliations.finish(&self.repo) {
                break;
            }
        }
    }

    async fn reconcile(&self) {
        let cache = self.app.state::<CommitCache>();
        let Some(session) = cache.session_id(&self.repo) else {
            return;
        };

        let Some(repository) = self.app.state::<RepoState>().repository(&self.repo) else {
            return;
        };

        let reconciled = GraphRebuild::new(
            self.activity.clone(),
            &cache,
            &self.app.state::<RefVisibilityState>(),
        )
        .reconcile_refs_in_session(self.repo.clone(), repository, session)
        .await;

        announce_reconciled(&self.app, &self.repo, session, &reconciled);
    }
}
