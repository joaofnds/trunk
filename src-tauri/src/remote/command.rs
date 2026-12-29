use std::path::Path;
use std::process::Output;

use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::{Code, TrunkError};
use trunk_git::remote_name::RemoteName;
use trunk_git::repository::shared_directory;

use crate::activity::Activity;
use crate::completed_change;
use crate::remote_ops::{RemoteReservation, RemoteTarget};
use crate::repo_path::RepoPath;
use crate::state::{OpenRepo, PublishedGraphs, RepoSession, RepoState, RunningOp};
use crate::user_git::{ReservedGit, UserGit};

pub struct RemoteCommand<'a, R: Runtime> {
    pub(super) activity: &'a Activity,
    pub(super) app: &'a AppHandle<R>,
    pub(super) path: &'a RepoPath,
    pub(super) repository: OpenRepo,
}

pub(super) struct Slot<'a> {
    pub(super) reservation: RemoteReservation<'a>,
    pub(super) session: RepoSession<'a>,
}

pub(super) struct Ran<'a> {
    pub(super) slot: Slot<'a>,
    pub(super) git: Output,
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

    pub(super) async fn run(&self, args: &[&str]) -> Result<Output, TrunkError> {
        let ran = self.run_in_slot(args).await?;

        self.publish_graph(ran.slot.session).await;

        Ok(ran.git)
    }

    pub(super) async fn run_in_slot(&self, args: &[&str]) -> Result<Ran<'a>, TrunkError> {
        let slot = self.take_slot().await?;

        match self.run_git(args, &slot.reservation).await {
            Ok(git) => Ok(Ran { slot, git }),
            Err(refused) => {
                self.announce_failed(slot.session);
                Err(refused)
            }
        }
    }

    pub(super) async fn take_slot(&self) -> Result<Slot<'a>, TrunkError> {
        let cache = self.app.state::<PublishedGraphs>();
        let session = cache
            .session(self.path)
            .ok_or_else(|| self.path.not_open())?;
        let common = self.in_repository(|repo| shared_directory(repo)).await?;

        let reservation = RemoteReservation::acquire_foreground_when_free(
            &self.app.state::<RunningOp>().inner().0,
            RemoteTarget {
                path: self.path,
                common: &common,
            },
            || cache.is_open(session),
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
    ) -> Result<Output, TrunkError> {
        let location = self.location().to_path_buf();
        let mut git = self
            .activity
            .run_blocking(move || Ok(UserGit::in_dir(location)))
            .await?;
        git.args(args);

        match ReservedGit::start(git, reservation)?.finish().await {
            Err(refused) if refused.code == Code::NoUpstream => {
                self.require_a_remote().await?;
                Err(refused)
            }
            ended => ended,
        }
    }

    /// # Errors
    ///
    /// Returns `no_remote` when the repository has none.
    pub(super) async fn require_a_remote(&self) -> Result<(), TrunkError> {
        self.in_repository(|repo| RemoteName::require_any(repo))
            .await
    }

    pub(super) fn announce_failed(&self, session: RepoSession<'_>) {
        completed_change::announce_failed(self.app, session);
    }

    pub(super) async fn publish_graph(&self, session: RepoSession<'_>) {
        completed_change::publish(self.activity, self.app, session, self.repository.clone()).await;
    }
}
