use tauri::State;
use trunk_git::branch_name::BranchName;
use trunk_git::error::{Code, TrunkError};
use trunk_git::remote_name::RemoteName;
use ts_rs::TS;

use super::on_repository;
use crate::state::{OpenRepos, RepoState};
use crate::user_git::UserConfig;

/// Where a bare `git push` would send the current branch.
#[derive(Debug, serde::Serialize, TS)]
pub struct PushTarget {
    pub remote: Option<RemoteName>,
    pub branch: Option<BranchName>,
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn get_push_target(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<PushTarget, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        get_push_target_inner(&path, repos)
    })
    .await
}

/// Which remote and branch a push from here would target.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error
/// when the repository config will not read.
pub fn get_push_target_inner(path: &str, state_map: &OpenRepos) -> Result<PushTarget, TrunkError> {
    let repo = state_map.open(path)?;
    resolve_push_target(&repo)
}

/// Resolve the *remote* the way git does, through the full `pushRemote` /
/// `pushDefault` chain, which git2's `branch.upstream()` cannot see because it reads
/// `branch.<name>.remote` only.
///
/// The *branch* is HEAD's shorthand, except under `push.default=upstream` (or its old
/// name `tracking`) when pushing to the upstream's remote, where git pushes to
/// `branch.<name>.merge`. A renaming `remote.<name>.push` is not consulted, so under it
/// this names a different ref than a bare `git push` would.
///
/// # Errors
///
/// Returns `git_error` with git's message when git cannot read the configuration, and
/// `invalid_ref` when the upstream it sets is no branch name. A
/// detached HEAD or a missing remote is not an error: the corresponding field is
/// `None`.
pub fn resolve_push_target(repo: &git2::Repository) -> Result<PushTarget, TrunkError> {
    let head = repo.head().ok();
    let branch = head
        .as_ref()
        .filter(|head| head.is_branch())
        .and_then(|head| head.shorthand().ok())
        .map(str::parse)
        .transpose()?;

    push_target_of(&push_config(repo)?, branch)
}

/// The settings a bare push reads to pick its remote and branch, as the user's git
/// reads them.
pub(super) fn push_config(repo: &git2::Repository) -> Result<UserConfig, TrunkError> {
    UserConfig::read(
        repo.workdir().unwrap_or_else(|| repo.path()),
        r"^(branch\..*\.(pushremote|remote|merge)|remote\.pushdefault|push\.default|remote\.origin\.url)$",
        Code::GitError,
    )
}

pub(super) fn push_target_of(
    config: &UserConfig,
    branch: Option<BranchName>,
) -> Result<PushTarget, TrunkError> {
    let value = |name: &str| config.get(name).flatten().map(str::to_owned);
    let branch_key = |suffix: &str| {
        branch
            .as_ref()
            .and_then(|name| value(&format!("branch.{name}.{suffix}")))
    };
    let remote = branch_key("pushremote")
        .or_else(|| value("remote.pushdefault"))
        .or_else(|| branch_key("remote"))
        // A bare push falls back to `origin` by name, not to "the only remote":
        // with a sole differently-named remote git fatals with "no upstream branch".
        .or_else(|| {
            config
                .is_set("remote.origin.url")
                .then(|| "origin".to_owned())
        });

    let pushes_to_upstream = matches!(
        value("push.default").as_deref(),
        Some("upstream" | "tracking")
    ) && remote.is_some()
        && branch_key("remote") == remote;
    let upstream_branch = branch_key("merge")
        .filter(|_| pushes_to_upstream)
        .and_then(|merge| merge.strip_prefix("refs/heads/").map(str::parse))
        .transpose()?;
    let branch = upstream_branch.or(branch);

    Ok(PushTarget {
        remote: remote.map(RemoteName),
        branch,
    })
}
