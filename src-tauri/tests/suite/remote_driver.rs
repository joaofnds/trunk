use std::sync::mpsc;

use tauri::Manager;
use trunk_git::error::TrunkError;
use trunk_git::graph_input::GraphSnapshot;
use trunk_git::ref_name::RefName;
use trunk_git::remote_name::RemoteName;
use trunk_git::repository::shared_directory;
use trunk_lib::activity::ActivityState;
use trunk_lib::headless::{self, Headless};
use trunk_lib::remote::pull::Pulled;
use trunk_lib::remote::{self, ConfirmedPush, PullStrategy, Pushed, RemoteCommand, TagOnRemote};
use trunk_lib::repo_changed::RepoChanged;
use trunk_lib::repo_path::RepoPath;
use trunk_lib::state::{PublishedGraphs, RepoState, RunningOp};

use crate::common::application::{ApplicationHarness, announced_changes};
use crate::common::context::TestContext;
#[cfg(unix)]
use crate::common::process::wait_for_exit;

pub(crate) struct RemoteDriver<'a> {
    context: &'a TestContext,
    application: Headless,
}

impl TestContext {
    pub(crate) fn remote(&self) -> RemoteDriver<'_> {
        let application = ApplicationHarness::setup().boot();
        let app = application.app();
        *app.state::<RepoState>().0.lock().unwrap() = self.state_map().clone();
        app.state::<PublishedGraphs>().open_session(self.path());

        RemoteDriver {
            context: self,
            application,
        }
    }
}

impl RemoteDriver<'_> {
    pub(crate) fn pull(&self, strategy: Option<PullStrategy>) -> Result<Pulled, TrunkError> {
        self.block_on(async |command| remote::pull::run(command, strategy).await)
    }

    pub(crate) fn pull_cancelled_once(
        &self,
        strategy: Option<PullStrategy>,
        reached: impl FnOnce() + Send + 'static,
    ) -> Result<Pulled, TrunkError> {
        let running = &self.application.app().state::<RunningOp>().0;
        let reached = tauri::async_runtime::spawn_blocking(reached);

        self.block_on(async |command| {
            let pull = remote::pull::run(command, strategy);
            tokio::pin!(pull);
            tokio::select! {
                pulled = &mut pull => return pulled,
                _ = reached => {}
            }
            let process = running.lock().unwrap().cancel(self.context.path());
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
    ) -> Result<Pulled, TrunkError> {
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
    ) -> Result<Pushed, TrunkError> {
        self.cancelled_too_late(
            async |command| remote::push::head(command).await,
            reached,
            release,
        )
    }

    #[cfg(unix)]
    fn cancelled_too_late<T>(
        &self,
        operation: impl AsyncFnOnce(&RemoteCommand<'_, headless::Runtime>) -> Result<T, TrunkError>,
        reached: impl FnOnce() + Send + 'static,
        release: impl FnOnce(),
    ) -> Result<T, TrunkError> {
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
                .cancel(self.context.path())
                .expect("git is running where the test stopped it");
            release();
            wait_for_exit(git.pid);
            git.stop();

            running_operation.await
        })
    }

    pub(crate) fn push(&self) -> Result<Pushed, TrunkError> {
        self.block_on(async |command| remote::push::head(command).await)
    }

    pub(crate) fn fetch(
        &self,
    ) -> Result<Option<trunk_lib::background_fetch::FetchReport>, TrunkError> {
        self.block_on(async |command| remote::fetch::every_remote(command).await)
    }

    pub(crate) fn delete_remote_branch(&self, name: &str) -> Result<(), TrunkError> {
        let name = RefName(name.to_owned());
        self.block_on(async |command| remote::branch::delete(command, name).await)
    }

    pub(crate) fn push_branch(&self, branch: &str) -> Result<Pushed, TrunkError> {
        let branch = branch.parse()?;
        self.block_on(async |command| remote::push::branch(command, &branch).await)
    }

    pub(crate) fn publish_branch(&self, branch: &str) -> Result<(), TrunkError> {
        let branch = branch.parse()?;
        self.block_on(async |command| remote::push::publish_branch(command, &branch).await)
    }

    pub(crate) fn push_tag(&self, remote: &str, tag: &str) -> Result<Pushed, TrunkError> {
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
        let command = RemoteCommand::on(&activity, app.handle(), self.context.path())?;

        tauri::async_runtime::block_on(run(&command))
    }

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

    pub(crate) fn cached_graph(&self) -> Option<GraphSnapshot> {
        self.application
            .app()
            .state::<PublishedGraphs>()
            .snapshot(self.context.path())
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
