use serde::Serialize;
use ts_rs::TS;

use crate::branch_name::BranchName;
use crate::error::{Code, TrunkError};
use crate::git_process::UsersGit;
use crate::head;
use crate::remote_name::RemoteName;
use crate::user_config::UserConfig;

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
pub struct PushTarget {
    pub remote: Option<RemoteName>,
    pub branch: Option<BranchName>,
}

impl PushTarget {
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
    /// Returns the git error when HEAD will not read, `git_error` with git's message when
    /// git cannot read the configuration, and `invalid_ref` when the upstream it sets is no
    /// branch name. A detached HEAD, a branch with no commit or a missing remote is not an
    /// error: the corresponding field is `None`.
    pub fn read(repo: &git2::Repository, users_git: UsersGit) -> Result<Self, TrunkError> {
        let head = head::reference(repo)?;
        let branch = head
            .as_ref()
            .filter(|head| head.is_branch())
            .and_then(|head| head.shorthand().ok())
            .map(str::parse)
            .transpose()?;

        Self::of(&read_config(repo, users_git)?, branch)
    }

    /// The remote and branch `config` sends `branch` to.
    ///
    /// # Errors
    ///
    /// Returns `invalid_ref` when the upstream it sets is no branch name.
    pub fn of(config: &UserConfig, branch: Option<BranchName>) -> Result<Self, TrunkError> {
        let value = |name: &str| config.get(name).map(str::to_owned);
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

        Ok(Self {
            remote: remote.map(RemoteName),
            branch,
        })
    }
}

/// The settings that decide where a push goes.
///
/// # Errors
///
/// Returns `git_error` with git's message when git cannot read the configuration.
pub fn read_config(repo: &git2::Repository, users_git: UsersGit) -> Result<UserConfig, TrunkError> {
    UserConfig::read(
        repo,
        r"^(branch\..*\.(pushremote|remote|merge)|remote\.pushdefault|push\.default|remote\.origin\.url)$",
        Code::GitError,
        users_git,
    )
}

#[cfg(test)]
mod tests;
