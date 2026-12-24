use crate::branch_name::BranchName;
use crate::error::{Code, TrunkError};
use crate::remote_tracking::spelled_by;

use super::check_out::check_out;
use super::create::create_and_check_out;
use super::settings_edit::SettingsEdit;

/// Check out remote-tracking ref `remote_ref` as `git switch <branch>` does.
///
/// An existing local branch of that name is checked out where it is, and otherwise a new
/// one is created at the remote branch, tracking it, with the same carry-over and refusals
/// as `create`.
///
/// # Errors
///
/// Returns `not_a_remote_branch` when `remote_ref` is not under `refs/remotes/` or its
/// remote's refspec names no branch in it, `no_fetch_refspec` when no fetch refspec of its
/// remote writes it, every error `check_out` and `create` name, and the git error when no
/// remote owns `remote_ref` or its upstream will not save.
pub fn check_out_remote(
    repo: &git2::Repository,
    remote_ref: &str,
) -> Result<BranchName, TrunkError> {
    if !remote_ref.starts_with("refs/remotes/") {
        return Err(TrunkError::new(
            Code::NotARemoteBranch,
            format!("'{remote_ref}' is not a remote branch"),
        ));
    }
    let tracking = Tracking::of(repo, remote_ref)?;
    let name = tracking.name;

    if repo.find_reference(&name.ref_name()).is_ok() {
        check_out(repo, &name)?;
    } else {
        let target = repo.find_reference(remote_ref)?.peel_to_commit()?;
        let new = BranchName::for_a_new_branch(name.as_str())?;
        let upstream = vec![
            ("remote".to_owned(), tracking.remote),
            ("merge".to_owned(), tracking.merge),
        ];
        // The upstream goes first: once the branch exists, trying again checks it out as
        // it is, and nothing would ever set its upstream.
        SettingsEdit::apply(repo, |edit| {
            edit.replace(&new, &upstream)?;
            create_and_check_out(repo, &new, &target, remote_ref)
        })?;
    }

    Ok(name)
}

/// What a remote-tracking ref stands for, read through the fetch refspec that wrote
/// it, as git reads it when it sets an upstream.
struct Tracking {
    /// The remote that fetches into the ref.
    remote: String,
    /// The local branch name: the part of the ref the refspec's `*` matched.
    name: BranchName,
    /// The branch on the remote, which a renaming refspec makes differ from `name`.
    merge: String,
}

impl Tracking {
    fn of(repo: &git2::Repository, remote_ref: &str) -> Result<Self, TrunkError> {
        let remote = repo.branch_remote_name(remote_ref)?.as_str()?.to_owned();
        let found = repo.find_remote(&remote)?;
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
