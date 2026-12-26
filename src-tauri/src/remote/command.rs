use std::path::Path;

use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::TrunkError;
use trunk_git::repository::shared_directory;

use crate::activity::Activity;
use crate::completed_change;
use crate::remote_ops::{self, RemoteReservation, RemoteTarget};
use crate::repo_path::RepoPath;
use crate::state::{OpenRepo, PublishedGraphs, RepoState, RunningOp, SessionId};
use crate::user_git::{ReservedGit, UserGit};

pub struct RemoteCommand<'a, R: Runtime> {
    pub(super) activity: &'a Activity,
    pub(super) app: &'a AppHandle<R>,
    pub(super) path: &'a RepoPath,
    pub(super) repository: OpenRepo,
}

pub(super) struct Slot<'a> {
    pub(super) reservation: RemoteReservation<'a>,
    pub(super) session: SessionId,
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
        let cache = self.app.state::<PublishedGraphs>();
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

        ReservedGit::start(git, reservation)?.finish().await
    }

    pub(super) fn announce_failed(&self, session: SessionId) {
        completed_change::announce_failed(self.app, self.path, session);
    }

    pub(super) async fn publish_graph(&self, session: SessionId) {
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
