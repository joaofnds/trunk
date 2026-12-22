use std::path::Path;
use ts_rs::TS;

use serde::Deserialize;
use tauri::{AppHandle, Manager, Runtime};
use trunk_git::conflict_stop::{ConflictStop, StoppedOperation};
use trunk_git::error::{Code, TrunkError};
use trunk_git::write_gate::{self, Turn};

use super::command::{RemoteCommand, Slot};
use super::fetch::fetch_report;
use super::safety_copy::Guard;
use crate::activity::Activity;
use crate::background_fetch::{BackgroundFetch, FetchReport};
use crate::remote_ops;
use crate::state::CommitCache;
use crate::user_git::UserConfig;
use crate::watcher::WatcherState;

/// How the user asked this pull to combine the two sides, in place of what their
/// configuration says.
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
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn git_pull<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    strategy: Option<PullStrategy>,
    app: AppHandle<R>,
) -> Result<Option<FetchReport>, TrunkError> {
    git_pull_inner(&activity, &app, &path, strategy).await?;

    Ok(fetch_report(&app, &path))
}

/// Pull with the chosen strategy, then rebuild the graph.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, a `git_*` code when the
/// repository will not open, `spawn_error` when a blocking step cannot be joined,
/// `rebase_conflict` or `merge_conflict` when the pull stops on a conflict, `autostash_conflict` when the pull finished
/// but restoring the autostash conflicted, `cancelled` when the repository closed while
/// git ran, `auth_failure` when the remote refuses the credentials, and `remote_error`
/// carrying git's own message otherwise. Each carries `pull_safety_copy` when the pull
/// kept one, or `pull_safety_copy_refused` when it could not save one. A pull git finished
/// returns `pull_kept_copy` or `pull_without_copy` then, so the user always hears of it.
pub async fn git_pull_inner<R: Runtime>(
    activity: &Activity,
    app: &AppHandle<R>,
    path: &str,
    strategy: Option<PullStrategy>,
) -> Result<(), TrunkError> {
    let command = RemoteCommand::on(activity, app, path)?;
    let location = command.location().to_path_buf();
    let dir = location.clone();
    let config = activity
        .run_blocking(move || PullConfig::read(&dir))
        .await?;
    let args = pull_args(strategy, &config);

    let slot = command.take_slot().await?;
    // Held from the copy to its settling, so no other writer in the app stages over the
    // merge git writes, or moves the stash list between finding the copy and dropping
    // it. A cancel ends the pull while it still waits, and the abandoned wait frees
    // the turn the moment it takes it.
    let turn = tokio::select! {
        turn = command.read(|repo| Ok(write_gate::wait_for_turn(repo))) => turn?,
        () = slot.reservation.until_cancelled() => {
            return Err(remote_ops::operation_cancelled());
        }
    };
    let guard = Guard::save(activity, location.clone()).await;
    let ran = run_pull(&command, &args, &slot).await;
    let left = guard.settle(activity, location).await;
    let finished = match ran {
        Ok(()) => finish_pull(&command, turn, slot.session).await,
        Err(refused) => Err(refused),
    };

    left.named_on(finished)
}

/// Runs the pull, and names a conflict stop it reaches, which the app has its own words
/// and controls for.
async fn run_pull<R: Runtime>(
    command: &RemoteCommand<'_, R>,
    args: &[&str],
    slot: &Slot<'_>,
) -> Result<(), TrunkError> {
    let before = command.read(ConflictStop::read).await?;

    let Err(mut refused) = command.run_git(args, &slot.reservation).await else {
        return Ok(());
    };
    if slot.reservation.cancelled() {
        return Err(refused);
    }

    let after = command.read(ConflictStop::read).await?;
    if let Some(stop) = after.filter(|stop| Some(stop) != before.as_ref()) {
        refused.code = match stop.operation {
            StoppedOperation::Merge => Code::MergeConflict,
            StoppedOperation::Rebase => Code::RebaseConflict,
        };
    }
    Err(refused)
}

/// Publishes what a finished pull left, and reports the conflicts its autostash made.
async fn finish_pull<R: Runtime>(
    command: &RemoteCommand<'_, R>,
    turn: Turn,
    session: u64,
) -> Result<(), TrunkError> {
    mark_upstream_checked(command, session).await;
    let conflicted = command
        .read(trunk_git::repository::has_unmerged_paths)
        .await?;

    let cache = command.app.state::<CommitCache>();
    let watch_refresh = match command.app.try_state::<WatcherState>() {
        Some(watcher) => {
            watcher
                .cover_pending(command.path, session, &cache, &turn)
                .await
        }
        None => None,
    };
    // Other Git actions may wait for the write turn while holding the graph rebuild lock.
    drop(turn);

    // Refresh before reporting the conflict, or the UI never repaints and the files the
    // message points at stay invisible.
    command.publish_graph(session).await?;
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

async fn mark_upstream_checked<R: Runtime>(command: &RemoteCommand<'_, R>, session: u64) {
    let upstream = command.read(|repo| Ok(upstream_remote(repo)?)).await;
    if let Ok(remote) = upstream
        && remote != "."
    {
        command.app.state::<BackgroundFetch>().checked(
            command.path,
            session,
            Some(&remote),
            &command.app.state::<CommitCache>(),
        );
    }
}

/// The remote the checked-out branch pulls from, `.` when it tracks a local branch.
fn upstream_remote(repo: &git2::Repository) -> Result<String, git2::Error> {
    let head = repo.head()?;
    let branch = head.shorthand()?;
    let config = repo.config()?.snapshot()?;

    config
        .get_str(&format!("branch.{branch}.remote"))
        .map(str::to_owned)
}

/// What the user's configuration already says about how a pull combines a branch that
/// diverged from its upstream and what it does with uncommitted changes, as git reads it.
struct PullConfig {
    ff: bool,
    merge_autostash: bool,
    rebase_autostash: bool,
}

impl PullConfig {
    fn read(dir: &Path) -> Result<Self, TrunkError> {
        let config = UserConfig::read(
            dir,
            r"^(pull\.ff|rebase\.autostash|merge\.autostash)$",
            Code::RemoteError,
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
