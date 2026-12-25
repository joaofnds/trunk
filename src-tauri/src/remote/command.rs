use std::path::Path;

use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::{Code, TrunkError};
use trunk_git::repository::shared_directory;

use super::git_error::classify_git_error;
use crate::activity::Activity;
use crate::completed_change;
use crate::remote_ops::{self, RemoteProcess, RemoteReservation, RemoteTarget};
use crate::repo_path::RepoPath;
use crate::state::{CommitCache, OpenRepo, RepoState, RunningOp};
use crate::user_git::{UserGit, refusal};

pub struct RemoteCommand<'a, R: Runtime> {
    pub(super) activity: &'a Activity,
    pub(super) app: &'a AppHandle<R>,
    pub(super) path: &'a RepoPath,
    pub(super) repository: OpenRepo,
}

pub(super) struct Slot<'a> {
    pub(super) reservation: RemoteReservation<'a>,
    pub(super) session: u64,
}

impl<'a, R: Runtime> RemoteCommand<'a, R> {
    /// # Errors
    ///
    /// Returns `not_open` when `path` names no open repository.
    pub fn on(
        activity: &'a Activity,
        app: &'a AppHandle<R>,
        path: &'a RepoPath,
    ) -> Result<Self, TrunkError> {
        let repository = app
            .state::<RepoState>()
            .snapshot()
            .repository(path)?
            .clone();

        Ok(Self {
            activity,
            app,
            path,
            repository,
        })
    }

    fn location(&self) -> &Path {
        self.repository.location()
    }

    pub(super) async fn in_repository<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut git2::Repository) -> Result<T, TrunkError> + Send + 'static,
    ) -> Result<T, TrunkError> {
        let location = self.location().to_path_buf();
        self.activity
            .run_blocking(move || work(&mut git2::Repository::open(location)?))
            .await
    }

    pub(super) async fn run(&self, args: &[&str]) -> Result<(), TrunkError> {
        let slot = self.run_in_slot(args).await?;

        self.publish_graph(slot.session).await;
        Ok(())
    }

    pub(super) async fn run_in_slot(&self, args: &[&str]) -> Result<Slot<'a>, TrunkError> {
        let slot = self.take_slot().await?;
        if let Err(refused) = self.run_git(args, &slot.reservation).await {
            self.announce_failed(slot.session);
            return Err(refused);
        }

        Ok(slot)
    }

    pub(super) async fn take_slot(&self) -> Result<Slot<'a>, TrunkError> {
        let cache = self.app.state::<CommitCache>();
        let session = cache
            .session_id(self.path)
            .ok_or_else(remote_ops::session_closed)?;
        let common = self.in_repository(|repo| shared_directory(repo)).await?;

        let reservation = RemoteReservation::acquire_foreground_when_free(
            &self.app.state::<RunningOp>().inner().0,
            RemoteTarget {
                path: self.path,
                common: &common,
            },
            || cache.session_id(self.path) == Some(session),
        )
        .await?;

        Ok(Slot {
            reservation,
            session,
        })
    }

    pub(super) async fn run_git(
        &self,
        args: &[&str],
        reservation: &RemoteReservation<'_>,
    ) -> Result<(), TrunkError> {
        let location = self.location().to_path_buf();
        let mut git = self
            .activity
            .run_blocking(move || Ok(UserGit::in_dir(location)))
            .await?;
        git.args(args);
        let git = git
            .spawn()
            .map_err(|e| TrunkError::new(Code::RemoteError, e.to_string()))?;
        if let Some(pid) = git.id() {
            reservation.attach(RemoteProcess::foreground(pid));
        }

        let output = git.wait().await;
        reservation.exited();
        let output = output.map_err(|e| TrunkError::new(Code::RemoteError, e.to_string()))?;
        if output.status.success() {
            return Ok(());
        }

        if reservation.cancelled() {
            return Err(remote_ops::operation_cancelled());
        }

        let mut refused = classify_git_error(&String::from_utf8_lossy(&output.stderr));
        refused.message = what_git_said(&output);
        Err(refused)
    }

    pub(super) fn announce_failed(&self, session: u64) {
        completed_change::announce_failed(self.app, self.path, session);
    }

    pub(super) async fn publish_graph(&self, session: u64) {
        completed_change::publish(
            self.activity,
            self.app,
            self.path,
            session,
            self.repository.clone(),
        )
        .await;
    }
}

/// Everything git said about a remote command that failed: its stderr, where fetch
/// and push report, then its stdout, where the merge a pull runs names its conflicts.
fn what_git_said(output: &std::process::Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let said: Vec<&str> = [stderr.trim(), stdout.trim()]
        .into_iter()
        .filter(|text| !text.is_empty())
        .collect();
    if said.is_empty() {
        return refusal(output);
    }

    said.join("\n")
}

#[cfg(all(test, unix))]
mod tests;
