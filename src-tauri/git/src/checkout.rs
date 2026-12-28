use std::process::{Command, Output};

use git2::Repository;

use crate::branch_name::BranchName;
use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use crate::git_process::{UsersGit, output_or, refusal};
use crate::head;
use crate::write_gate;

/// # Errors
///
/// Returns every error [`switch`] names and [`PostCheckout::report`]'s.
pub fn commit(repo: &Repository, oid: CommitId, users_git: UsersGit) -> Result<(), TrunkError> {
    switch(repo, &NewHead::Commit(oid), users_git)?.report()
}

pub(crate) enum NewHead<'a> {
    Branch(&'a BranchName),
    NewBranch(&'a NewBranch<'a>),
    Commit(CommitId),
}

pub(crate) struct NewBranch<'a> {
    pub(crate) name: &'a BranchName,
    pub(crate) start: Option<&'a str>,
}

impl NewHead<'_> {
    fn name_to(&self, git: &mut Command) {
        match self {
            Self::Branch(name) => git.args(["--no-guess", name.as_str()]),
            Self::NewBranch(new) => git
                .args(["--no-track", "--create", new.name.as_str()])
                .args(new.start),
            Self::Commit(oid) => git.args(["--detach", &oid.to_string()]),
        };
    }

    fn is_head_of(&self, repo: &Repository) -> Result<bool, TrunkError> {
        let Some(head) = head::reference(repo)? else {
            return Ok(false);
        };

        Ok(match self {
            Self::Branch(name) | Self::NewBranch(NewBranch { name, .. }) => {
                head.name_bytes() == name.ref_name().as_bytes()
            }
            Self::Commit(oid) => !head.is_branch() && head.target() == Some(oid.oid()),
        })
    }
}

/// Git runs the hook once everything is checked out, so its failure undoes nothing.
#[must_use]
pub(crate) enum PostCheckout {
    Passed,
    Failed(String),
}

impl PostCheckout {
    /// # Errors
    ///
    /// Returns `post_checkout_failed` with what the hook printed when it failed.
    pub(crate) fn report(self) -> Result<(), TrunkError> {
        match self {
            Self::Passed => Ok(()),
            Self::Failed(printed) => Err(TrunkError::new(Code::PostCheckoutFailed, printed)),
        }
    }
}

/// # Errors
///
/// Returns `dirty_workdir` when the checkout would overwrite an uncommitted change and
/// `checkout_error` carrying git's own message when git will not run or refuses for another
/// reason, both with nothing changed.
pub(crate) fn switch(
    repo: &Repository,
    to: &NewHead<'_>,
    users_git: UsersGit,
) -> Result<PostCheckout, TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        let mut git = users_git(repo);
        git.args(["switch", "--quiet"]);
        to.name_to(&mut git);
        let output = output_or(&mut git, Code::CheckoutError)?;

        if output.status.success() {
            Ok(PostCheckout::Passed)
        } else if to.is_head_of(repo)? {
            Ok(PostCheckout::Failed(refusal(&output)))
        } else {
            Err(refused(&output))
        }
    })
}

fn refused(output: &Output) -> TrunkError {
    let message = refusal(output);
    let would_overwrite = [
        "would be overwritten by checkout",
        "would be removed by checkout",
        "would lose untracked files",
    ]
    .iter()
    .any(|sign| message.contains(sign));
    if !would_overwrite {
        return TrunkError::new(Code::CheckoutError, message);
    }

    let files: Vec<_> = message
        .lines()
        .filter_map(|line| line.strip_prefix('\t'))
        .collect();

    TrunkError::new(
        Code::DirtyWorkdir,
        format!(
            "Checking this out would overwrite your uncommitted changes to {}. Commit them first, or stage and stash them.",
            listed(&files)
        ),
    )
}

const NAMES_SHOWN: usize = 3;

fn listed(files: &[&str]) -> String {
    let (named, rest) = files.split_at(files.len().min(NAMES_SHOWN));
    if !rest.is_empty() {
        return format!("{} and {} more", named.join(", "), rest.len());
    }

    match named {
        [before @ .., last] if !before.is_empty() => format!("{} and {last}", before.join(", ")),
        _ => named.concat(),
    }
}

#[cfg(test)]
mod tests;
