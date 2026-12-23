use std::path::Path;

use tauri::{AppHandle, Emitter, Manager, Runtime};
use trunk_git::error::{Code, TrunkError};

use super::git_error::classify_git_error;
use crate::activity::Activity;
use crate::remote_ops::{self, RemoteProcess, RemoteReservation, RemoteTarget};
use crate::state::{CommitCache, GraphRebuild, OpenRepo, RefVisibilityState, RepoState, RunningOp};
use crate::user_git::{UserGit, refusal};
use crate::watcher::RepoChanged;

/// A command the user started against the remotes of the repository open as `path`.
pub struct RemoteCommand<'a, R: Runtime> {
    pub(super) activity: &'a Activity,
    pub(super) app: &'a AppHandle<R>,
    pub(super) path: &'a str,
    pub(super) repository: OpenRepo,
}

/// The repository's one foreground remote slot, held until this drops, and the opening
/// of the repository it was taken under.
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
        path: &'a str,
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

    /// Runs `work` on the repository off the async runtime.
    pub(super) async fn in_repository<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut git2::Repository) -> Result<T, TrunkError> + Send + 'static,
    ) -> Result<T, TrunkError> {
        let location = self.location().to_path_buf();
        self.activity
            .run_blocking(move || work(&mut git2::Repository::open(location)?))
            .await
    }

    /// Runs git with `args`, then publishes the graph it left.
    pub(super) async fn run(&self, args: &[&str]) -> Result<(), TrunkError> {
        let slot = self.run_in_slot(args).await?;

        self.publish_graph(slot.session).await
    }

    /// Runs git with `args`, handing back the slot it ran in for what follows to keep.
    pub(super) async fn run_in_slot(&self, args: &[&str]) -> Result<Slot<'a>, TrunkError> {
        let slot = self.take_slot().await?;
        self.run_git(args, &slot.reservation).await?;

        Ok(slot)
    }

    /// Takes the repository's one foreground remote slot, so nothing else runs git
    /// against it until the slot drops. A background fetch holding the repository is
    /// waited for, never failed on.
    pub(super) async fn take_slot(&self) -> Result<Slot<'a>, TrunkError> {
        let cache = self.app.state::<CommitCache>();
        let session = cache
            .session_id(self.path)
            .ok_or_else(remote_ops::session_closed)?;
        let common = self
            .in_repository(|repo| {
                repo.commondir()
                    .canonicalize()
                    .map(|path| path.to_string_lossy().to_string())
                    .map_err(|error| TrunkError::new(Code::RemoteError, error.to_string()))
            })
            .await?;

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

    /// Runs git under `reservation`, where a cancel finds the process to stop. A failure
    /// is named by [`classify_git_error`].
    pub(super) async fn run_git(
        &self,
        args: &[&str],
        reservation: &RemoteReservation<'_>,
    ) -> Result<(), TrunkError> {
        let mut git = UserGit::in_dir(self.location());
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
        if reservation.cancelled() {
            return Err(remote_ops::operation_cancelled());
        }

        if !output.status.success() {
            let mut refused = classify_git_error(&String::from_utf8_lossy(&output.stderr));
            refused.message = what_git_said(&output);
            return Err(refused);
        }

        Ok(())
    }

    /// Publishes the graph the command left and tells every window. A repository closed
    /// since the opening `session` has no window left to tell.
    pub(super) async fn publish_graph(&self, session: u64) -> Result<(), TrunkError> {
        let cache = self.app.state::<CommitCache>();
        let visibility = self.app.state::<RefVisibilityState>();
        let repository = self.repository.clone();
        let rebuilt = GraphRebuild::new(self.activity.clone(), &cache, &visibility)
            .rebuild_in_session(self.path.to_owned(), session, move || {
                repository.read_graph()
            })
            .await;
        match rebuilt {
            Err(error) if error.code == Code::NotOpen => return Ok(()),
            outcome => outcome?,
        };

        let changed = RepoChanged::completed(self.path.to_owned(), &cache);
        let _ = self.app.emit("repo-changed", changed);
        Ok(())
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
