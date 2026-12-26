use crate::branch_name::BranchName;
use crate::error::{Code, TrunkError};
use crate::ref_name::RefName;
use crate::refs;
use crate::remote_name::RemoteName;
use crate::remote_tracking::spelled_by;

use super::check_out::check_out;
use super::create::create_and_check_out;
use super::settings_edit::SettingsEdit;
use crate::checkout::NewBranch;
use crate::git_process::UsersGit;

/// # Errors
///
/// Returns `not_a_remote_branch` when `remote_ref` is not under `refs/remotes/` or its
/// remote's refspec names no branch in it, `no_fetch_refspec` when no fetch refspec of its
/// remote writes it, every error `check_out` and `create` name, and the git error when no
/// remote owns `remote_ref` or its upstream will not save.
pub fn check_out_remote(
    repo: &git2::Repository,
    RefName(remote_ref): &RefName,
    users_git: UsersGit,
) -> Result<BranchName, TrunkError> {
    if !remote_ref.starts_with("refs/remotes/") {
        return Err(TrunkError::new(
            Code::NotARemoteBranch,
            format!("'{remote_ref}' is not a remote branch"),
        ));
    }

    let tracking = Tracking::of(repo, remote_ref)?;
    let name = tracking.name;

    if refs::exists(repo, &name.ref_name())? {
        check_out(repo, &name, users_git)?;
    } else {
        let name = BranchName::for_a_new_branch(name.as_str())?;
        let new = NewBranch {
            name: &name,
            start: Some(remote_ref),
        };
        let upstream = vec![
            ("remote".to_owned(), tracking.remote.0),
            ("merge".to_owned(), tracking.merge),
        ];
        // The upstream goes first: once the branch exists, trying again checks it out as
        // it is, and nothing would ever set its upstream.
        SettingsEdit::apply(repo, |edit| {
            edit.replace(&name, &upstream)?;
            create_and_check_out(repo, &new, users_git)
        })?
        .report()?;
    }

    Ok(name)
}

struct Tracking {
    remote: RemoteName,
    name: BranchName,
    /// The branch on the remote, which a renaming refspec makes differ from `name`.
    merge: String,
}

impl Tracking {
    fn of(repo: &git2::Repository, remote_ref: &str) -> Result<Self, TrunkError> {
        let remote = RemoteName(repo.branch_remote_name(remote_ref)?.as_str()?.to_owned());
        let found = repo.find_remote(&remote.0)?;
        let (spec, spelled) = found
            .refspecs()
            .find_map(|spec| spelled_by(&spec, remote_ref).map(|spelled| (spec, spelled)))
            .ok_or_else(|| {
                TrunkError::new(
                    Code::NoFetchRefspec,
                    format!("No fetch refspec of '{remote}' writes '{remote_ref}'"),
                )
            })?;
        let merge = spec.rtransform(spelled)?.as_str()?.to_owned();
        let name = spec
            .dst()?
            .split_once('*')
            .and_then(|(prefix, _)| spelled.strip_prefix(prefix))
            .filter(|name| !name.is_empty())
            .ok_or_else(|| {
                TrunkError::new(
                    Code::NotARemoteBranch,
                    format!("'{remote_ref}' names no branch of '{remote}'"),
                )
            })?
            .parse()?;

        Ok(Self {
            remote,
            name,
            merge,
        })
    }
}

#[cfg(test)]
mod tests;
