use std::sync::mpsc;

use crate::common::application::{ApplicationHarness, announced_changes};
use crate::common::context::TestContext;
#[cfg(unix)]
use crate::common::process::wait_for_exit;
use tauri::Manager;
use trunk_git::error::TrunkError;
use trunk_git::graph_input::GraphSnapshot;
use trunk_git::remote_name::RemoteName;
use trunk_git::repository::shared_directory;
use trunk_lib::activity::ActivityState;
use trunk_lib::headless::{self, Headless};
use trunk_lib::remote::{self, ConfirmedPush, PullStrategy, RemoteCommand, TagOnRemote};
use trunk_lib::repo_path::RepoPath;
use trunk_lib::state::{CommitCache, RepoState, RunningOp};
use trunk_lib::watcher::RepoChanged;

/// Drives the remote commands against a real `git` subprocess and a real bare
/// remote, in an application a test can read the `CommitCache` of at the moment a
/// command returns.
pub(crate) struct RemoteDriver<'a> {
    ctx: &'a TestContext,
    application: Headless,
}

impl TestContext {
    pub(crate) fn remote(&self) -> RemoteDriver<'_> {
        let application = ApplicationHarness::setup(env!("CARGO_BIN_EXE_trunk")).boot();
        let app = application.app();
        *app.state::<RepoState>().0.lock().unwrap() = self.state_map().clone();
        app.state::<CommitCache>().open_session(self.path());

        RemoteDriver {
            ctx: self,
            application,
        }
    }
}

impl RemoteDriver<'_> {
    pub(crate) fn pull(&self, strategy: Option<PullStrategy>) -> Result<(), TrunkError> {
        self.block_on(async |command| remote::pull::run(command, strategy).await)
    }

    /// Pull, and once `reached` returns, cancel the pull as `cancel_remote_op` does,
    /// which is also how closing the repository stops it. `reached` blocks until git is
    /// where the test wants it stopped. A pull that ends first returns its own result,
    /// so the test fails on it rather than waiting on a cancel that never comes.
    pub(crate) fn pull_cancelled_once(
        &self,
        strategy: Option<PullStrategy>,
        reached: impl FnOnce() + Send + 'static,
    ) -> Result<(), TrunkError> {
        let running = &self.application.app().state::<RunningOp>().0;
        let reached = tauri::async_runtime::spawn_blocking(reached);
        self.block_on(async |command| {
            let pull = remote::pull::run(command, strategy);
            tokio::pin!(pull);
            tokio::select! {
                pulled = &mut pull => return pulled,
                _ = reached => {}
            }
            let process = running.lock().unwrap().cancel(self.ctx.path());
            if let Some(process) = process {
                process.stop();
            }
            pull.await
        })
    }

    #[cfg(unix)]
    pub(crate) fn pull_cancelled_too_late(
        &self,
        strategy: PullStrategy,
        reached: impl FnOnce() + Send + 'static,
        release: impl FnOnce(),
    ) -> Result<(), TrunkError> {
        self.cancelled_too_late(
            async |command| remote::pull::run(command, Some(strategy)).await,
            reached,
            release,
        )
    }

    #[cfg(unix)]
    pub(crate) fn push_cancelled_too_late(
        &self,
        reached: impl FnOnce() + Send + 'static,
        release: impl FnOnce(),
    ) -> Result<(), TrunkError> {
        self.cancelled_too_late(
            async |command| remote::push::head(command).await,
            reached,
            release,
        )
    }

    /// Runs `operation` until its git is where `reached` waits for it, and cancels it with
    /// the signal arriving only after `release` has let git run to its own end.
    #[cfg(unix)]
    fn cancelled_too_late(
        &self,
        operation: impl AsyncFnOnce(&RemoteCommand<'_, headless::Runtime>) -> Result<(), TrunkError>,
        reached: impl FnOnce() + Send + 'static,
        release: impl FnOnce(),
    ) -> Result<(), TrunkError> {
        let running = &self.application.app().state::<RunningOp>().0;
        let reached = tauri::async_runtime::spawn_blocking(reached);

        self.block_on(async |command| {
            let running_operation = operation(command);
            tokio::pin!(running_operation);
            tokio::select! {
                ended = &mut running_operation => return ended,
                _ = reached => {}
            }

            let git = running
                .lock()
                .unwrap()
                .cancel(self.ctx.path())
                .expect("git is running where the test stopped it");
            release();
            wait_for_exit(git.pid);
            git.stop();

            running_operation.await
        })
    }

    pub(crate) fn push(&self) -> Result<(), TrunkError> {
        self.block_on(async |command| remote::push::head(command).await)
    }

    pub(crate) fn fetch(
        &self,
    ) -> Result<Option<trunk_lib::background_fetch::FetchReport>, TrunkError> {
        self.block_on(async |command| remote::fetch::every_remote(command).await)
    }

    /// Delete `name`, a remote-tracking name such as `origin/feature`, from its remote.
    pub(crate) fn delete_remote_branch(&self, name: &str) -> Result<(), TrunkError> {
        self.block_on(async |command| remote::branch::delete(command, name).await)
    }

    /// Push `branch` as its menu entry first does, refusing one that tracks nothing
    pub(crate) fn push_branch(&self, branch: &str) -> Result<(), TrunkError> {
        let branch = branch.parse()?;
        self.block_on(async |command| remote::push::branch(command, &branch).await)
    }

    /// Push `branch` once the user agreed to publish it and track it
    pub(crate) fn publish_branch(&self, branch: &str) -> Result<(), TrunkError> {
        let branch = branch.parse()?;
        self.block_on(async |command| remote::push::publish_branch(command, &branch).await)
    }

    pub(crate) fn push_tag(&self, remote: &str, tag: &str) -> Result<(), TrunkError> {
        let target = tag_on(remote, tag)?;
        self.block_on(async |command| remote::tag::push(command, target).await)
    }

    pub(crate) fn delete_remote_tag(&self, remote: &str, tag: &str) -> Result<(), TrunkError> {
        let target = tag_on(remote, tag)?;
        self.block_on(async |command| remote::tag::delete(command, target).await)
    }

    pub(crate) fn push_force(&self, remote: &str, branch: &str) -> Result<(), TrunkError> {
        let confirmed = confirmed(remote, branch)?;
        self.block_on(async |command| remote::confirmed_push::force(command, confirmed).await)
    }

    pub(crate) fn push_publish(&self, remote: &str, branch: &str) -> Result<(), TrunkError> {
        let confirmed = confirmed(remote, branch)?;
        self.block_on(async |command| remote::confirmed_push::publish(command, confirmed).await)
    }

    fn block_on<T>(
        &self,
        run: impl AsyncFnOnce(&RemoteCommand<'_, headless::Runtime>) -> Result<T, TrunkError>,
    ) -> Result<T, TrunkError> {
        let app = self.application.app();
        let activity = app.state::<ActivityState>().acquire()?;
        let command = RemoteCommand::on(&activity, app.handle(), self.ctx.path())?;

        tauri::async_runtime::block_on(run(&command))
    }

    /// Mark `path` as having a remote op in flight, as a live `git` child would. Lets a
    /// test observe the mutual-exclusion guard without a real process to signal.
    pub(crate) fn seed_running_op(&self, path: &RepoPath) {
        let repo = git2::Repository::open(path.location()).unwrap();
        let common = shared_directory(&repo).unwrap();
        self.application
            .app()
            .state::<RunningOp>()
            .0
            .lock()
            .unwrap()
            .reserve_foreground(trunk_lib::remote_ops::RemoteTarget {
                path,
                common: &common,
            })
            .unwrap();
    }

    pub(crate) fn announced_changes(&self) -> mpsc::Receiver<RepoChanged> {
        announced_changes(self.application.app())
    }

    /// The graph the last successful command cached, as the UI would receive it.
    pub(crate) fn cached_graph(&self) -> Option<GraphSnapshot> {
        self.application
            .app()
            .state::<CommitCache>()
            .snapshot(self.ctx.path())
    }
}

fn confirmed(remote: &str, branch: &str) -> Result<ConfirmedPush, TrunkError> {
    Ok(ConfirmedPush {
        remote: RemoteName(remote.to_owned()),
        branch: branch.parse()?,
    })
}

fn tag_on(remote: &str, tag: &str) -> Result<TagOnRemote, TrunkError> {
    Ok(TagOnRemote {
        remote: RemoteName(remote.to_owned()),
        tag: tag.parse()?,
    })
}
