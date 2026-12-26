mod safety_copy;

use serde::Deserialize;
use tauri::{Manager, Runtime};
use trunk_git::conflict_stop::{ConflictStop, StoppedOperation};
use trunk_git::error::{Code, TrunkError};
use trunk_git::remote_name::RemoteName;
use trunk_git::user_config::UserConfig;
use trunk_git::write_gate::{self, Turn};
use ts_rs::TS;

use super::command::{RemoteCommand, Slot};
use safety_copy::Guard;

use crate::background_fetch::BackgroundFetch;
use crate::remote_ops;
use crate::state::{PublishedGraphs, RepoSession};
use crate::user_git;
use crate::watcher::WatcherState;

#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq, TS)]
#[serde(rename_all = "kebab-case")]
pub enum PullStrategy {
    Ff,
    FfOnly,
    Rebase,
}

impl PullStrategy {
    const fn flag(self) -> &'static str {
        match self {
            Self::Ff => "--ff",
            Self::FfOnly => "--ff-only",
            Self::Rebase => "--rebase",
        }
    }
}

/// # Errors
///
/// Returns a `git_*` code when the repository will not open, `spawn_error` when a blocking
/// step cannot be joined, `rebase_conflict` or `merge_conflict` when the pull stops on a
/// conflict, `autostash_conflict` when the pull finished but restoring the autostash
/// conflicted, `cancelled` when a cancel or a close stopped git partway, `auth_failure` when
/// the remote refuses the credentials, and `remote_error` carrying git's own message
/// otherwise. Each carries `pull_safety_copy` when the pull
/// kept one, or `pull_safety_copy_refused` when it could not save one. A pull git finished
/// returns `pull_kept_copy` or `pull_without_copy` then, so the user always hears of it.
pub async fn run<R: Runtime>(
    command: &RemoteCommand<'_, R>,
    strategy: Option<PullStrategy>,
) -> Result<(), TrunkError> {
    let config = command.in_repository(|repo| PullConfig::read(repo)).await?;
    let args = pull_args(strategy, &config);

    let slot = command.take_slot().await?;
    // Held from the copy to its settling, so no other writer in the app stages over the
    // merge git writes, or moves the stash list between finding the copy and dropping
    // it. A cancel ends the pull while it still waits, and the abandoned wait frees
    // the turn the moment it takes it.
    let turn = tokio::select! {
        turn = command.in_repository(|repo| Ok(write_gate::wait_for_turn(repo))) => turn?,
        () = slot.reservation.until_cancelled() => {
            return Err(remote_ops::operation_cancelled());
        }
    };
    let guard = Guard::save(command).await;
    let ran = run_pull(command, &args, &slot).await;
    let left = guard.settle(command).await;
    let finished = match ran {
        Ok(()) => finish_pull(command, turn, slot.session).await,
        Err(refused) => {
            command.announce_failed(slot.session);
            Err(refused)
        }
    };

    left.named_on(finished)
}

async fn run_pull<R: Runtime>(
    command: &RemoteCommand<'_, R>,
    args: &[&str],
    slot: &Slot<'_>,
) -> Result<(), TrunkError> {
    let before = command
        .in_repository(|repo| ConflictStop::read(repo))
        .await?;

    let Err(mut refused) = command.run_git(args, &slot.reservation).await else {
        return Ok(());
    };

    let after = command
        .in_repository(|repo| ConflictStop::read(repo))
        .await?;
    if let Some(stop) = after.filter(|stop| Some(stop) != before.as_ref()) {
        refused.code = match stop.operation {
            StoppedOperation::Merge => Code::MergeConflict,
            StoppedOperation::Rebase => Code::RebaseConflict,
            StoppedOperation::CherryPick | StoppedOperation::Revert => refused.code,
        };
    }
    Err(refused)
}

async fn finish_pull<R: Runtime>(
    command: &RemoteCommand<'_, R>,
    turn: Turn,
    session: RepoSession<'_>,
) -> Result<(), TrunkError> {
    mark_upstream_checked(command, session).await;
    let conflicted = command
        .in_repository(|repo| trunk_git::mid_operation::has_unmerged_paths(repo))
        .await?;

    let cache = command.app.state::<PublishedGraphs>();
    let watch_refresh = match command.app.try_state::<WatcherState>() {
        Some(watcher) => watcher.cover_pending(session, &cache, &turn).await,
        None => None,
    };
    drop(turn);

    // Refresh before reporting the conflict, or the UI never repaints and the files the
    // message points at stay invisible.
    command.publish_graph(session).await;
    if let Some(watch_refresh) = watch_refresh {
        watch_refresh.complete();
    }

    if conflicted {
        return Err(TrunkError::new(
            Code::AutostashConflict,
            "Pull finished, but restoring your local changes conflicted. Resolve the conflicts before continuing. Your changes are also saved in the stash.",
        ));
    }

    Ok(())
}

async fn mark_upstream_checked<R: Runtime>(
    command: &RemoteCommand<'_, R>,
    session: RepoSession<'_>,
) {
    let upstream = command
        .in_repository(|repo| Ok(upstream_remote(repo)?))
        .await;
    if let Ok(Some(remote)) = upstream {
        command.app.state::<BackgroundFetch>().checked_by_user(
            &command.app.state::<PublishedGraphs>(),
            session,
            &remote,
        );
    }
}

/// The remote the checked-out branch pulls from, or `None` when it tracks a local branch.
fn upstream_remote(repo: &git2::Repository) -> Result<Option<RemoteName>, git2::Error> {
    let head = repo.head()?;
    let branch = head.shorthand()?;
    let config = repo.config()?.snapshot()?;
    let remote = config.get_str(&format!("branch.{branch}.remote"))?;

    Ok((remote != ".").then(|| RemoteName(remote.to_owned())))
}

struct PullConfig {
    ff: bool,
    merge_autostash: bool,
    rebase_autostash: bool,
}

impl PullConfig {
    fn read(repo: &git2::Repository) -> Result<Self, TrunkError> {
        let config = UserConfig::read(
            repo,
            r"^(pull\.ff|rebase\.autostash|merge\.autostash)$",
            Code::RemoteError,
            user_git::command,
        )?;

        Ok(Self {
            ff: config.is_set("pull.ff"),
            merge_autostash: config.is_set("merge.autostash"),
            rebase_autostash: config.is_set("rebase.autostash"),
        })
    }
}

/// git's own pull wherever the configuration decides, and where it is silent and git
/// would refuse, what `GitKraken`'s pull does: merge a diverged branch, and stash
/// uncommitted changes around the pull. git decides whether the pull rebases and reads
/// the stash setting of the way it chose, so each stash setting the user left unset is
/// given for this pull alone. `--ff` outranks only `pull.ff`, so a configured
/// `pull.rebase` still rebases.
fn pull_args(strategy: Option<PullStrategy>, config: &PullConfig) -> Vec<&'static str> {
    let mut args = Vec::new();
    if !config.merge_autostash {
        args.extend(["-c", "merge.autostash=true"]);
    }
    if !config.rebase_autostash {
        args.extend(["-c", "rebase.autostash=true"]);
    }

    args.push("pull");
    match strategy {
        Some(chosen) => args.push(chosen.flag()),
        None if config.ff => {}
        None => args.push(PullStrategy::Ff.flag()),
    }
    args
}
