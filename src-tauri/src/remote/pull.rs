mod safety_copy;

use serde::{Deserialize, Serialize};
use tauri::{Manager, Runtime};
use trunk_git::copy_after_pull::CopyAfterPull;
use trunk_git::error::{Code, TrunkError};
use trunk_git::head;
use trunk_git::operation::conflict_stop::{ConflictStop, Outcome};
use trunk_git::operation::integration::Integration;
use trunk_git::remote_name::RemoteName;
use trunk_git::user_config::UserConfig;
use trunk_git::write_gate::{self, Turn};
use ts_rs::TS;

use super::command::{RemoteCommand, Slot};
use super::fetch;
use safety_copy::Guard;

use crate::background_fetch::{BackgroundFetch, FetchReport};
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

#[derive(Debug, Serialize, TS)]
pub struct Pulled {
    pub outcome: Integration,
    /// Set where the user has to hear of the copy, whichever way the pull ended.
    pub safety_copy: Option<CopyAfterPull>,
    pub fetched: Option<FetchReport>,
}

/// # Errors
///
/// Returns a `git_*` code when the repository will not open, `spawn_error` when a blocking
/// step cannot be joined, `autostash_conflict` when the pull finished but restoring the
/// autostash conflicted, `cancelled` when a cancel or a close stopped git partway,
/// and otherwise the code [`remote_failure::classify`](trunk_git::remote_failure::classify) gives what
/// git said, such as `not_fast_forward` when the pull may only fast-forward and cannot. Each
/// carries what became of the safety copy when the pull kept one or could not save one.
pub async fn run<R: Runtime>(
    command: &RemoteCommand<'_, R>,
    strategy: Option<PullStrategy>,
) -> Result<Pulled, TrunkError> {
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
    let safety_copy = guard.settle(command).await;
    let ended = match ran {
        Ok(ended @ (Integration::UpToDate | Integration::Landed)) => {
            finish_pull(command, turn, slot.session)
                .await
                .map(|()| ended)
        }
        halted => {
            command.announce_failed(slot.session);
            halted
        }
    };

    match ended {
        Ok(outcome) => Ok(Pulled {
            outcome,
            safety_copy,
            fetched: fetch::report(command),
        }),
        Err(refused) => Err(TrunkError {
            pull_safety_copy: safety_copy,
            ..refused
        }),
    }
}

async fn run_pull<R: Runtime>(
    command: &RemoteCommand<'_, R>,
    args: &[&str],
    slot: &Slot<'_>,
) -> Result<Integration, TrunkError> {
    let (stop_before, head_before) = command
        .in_repository(|repo| Ok((ConflictStop::read(repo)?, head::commit_id(repo)?)))
        .await?;

    let Err(refused) = command.run_git(args, &slot.reservation).await else {
        return command
            .in_repository(move |repo| Integration::of(repo, Outcome::Landed, head_before))
            .await;
    };

    let after = command
        .in_repository(|repo| ConflictStop::read(repo))
        .await?;

    after
        .filter(|stop| Some(stop) != stop_before.as_ref())
        .map(Integration::Stopped)
        .ok_or(refused)
}

async fn finish_pull<R: Runtime>(
    command: &RemoteCommand<'_, R>,
    turn: Turn,
    session: RepoSession<'_>,
) -> Result<(), TrunkError> {
    mark_upstream_checked(command, session).await;
    let conflicted = command
        .in_repository(|repo| trunk_git::operation::mid_operation::has_unmerged_paths(repo))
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

/// `None` when the checked-out branch tracks a local one.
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

/// git's own pull wherever the configuration decides, and where git would refuse, what
/// `GitKraken`'s pull does: merge a diverged branch, and stash uncommitted changes around
/// the pull.
///
/// git decides whether the pull rebases, so each stash setting the user left unset is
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
