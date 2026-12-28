mod autostash;

use std::process::{Command, Output};

use git2::Repository;
use serde::Deserialize;
use ts_rs::TS;

use crate::branch_name::BranchName;
use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use crate::git_process::{UsersGit, output_or, refusal};
use crate::head;
use crate::write_gate;

#[derive(Clone, Copy)]
pub struct Checkout {
    pub git: UsersGit,
    pub edits_in_the_way: EditsInTheWay,
}

/// Edits the checkout does not touch ride along either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum EditsInTheWay {
    Refuse,
    Autostash,
}

/// # Errors
///
/// Returns every error [`switch`] names and [`PostCheckout::report`]'s.
pub fn commit(repo: &Repository, oid: CommitId, how: Checkout) -> Result<(), TrunkError> {
    switch(repo, &NewHead::Commit(oid), how)?.report()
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

    fn shown(&self) -> String {
        match self {
            Self::Branch(name) | Self::NewBranch(NewBranch { name, .. }) => name.to_string(),
            Self::Commit(oid) => oid.short(),
        }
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

/// What went wrong once everything was checked out, which undoes nothing.
#[must_use]
#[derive(Default)]
pub(crate) struct PostCheckout {
    hook_printed: Option<String>,
    edits_stashed: Option<String>,
}

impl PostCheckout {
    fn with_edits_stashed(self, why: String) -> Self {
        Self {
            edits_stashed: Some(why),
            ..self
        }
    }

    /// # Errors
    ///
    /// Returns `post_checkout_failed` with what the hook printed when it failed, and
    /// `autostash_conflict` when the edits stashed for the checkout are still in the stash.
    pub(crate) fn report(self) -> Result<(), TrunkError> {
        match (self.edits_stashed, self.hook_printed) {
            (None, None) => Ok(()),
            (None, Some(printed)) => Err(TrunkError::new(Code::PostCheckoutFailed, printed)),
            (Some(why), None) => Err(TrunkError::new(
                Code::AutostashConflict,
                format!("Checked out, but {why}"),
            )),
            (Some(why), Some(printed)) => Err(TrunkError::new(
                Code::AutostashConflict,
                format!(
                    "Checked out, but {why}\n\nThe repository's post-checkout hook failed too. {printed}"
                ),
            )),
        }
    }
}

/// # Errors
///
/// Returns `dirty_workdir` when the checkout would overwrite an edit to a tracked file,
/// `untracked_in_the_way` when it would overwrite a file git does not track, and
/// `checkout_error` carrying git's own message when git will not run or refuses for another
/// reason, each with nothing changed.
pub(crate) fn switch(
    repo: &Repository,
    to: &NewHead<'_>,
    how: Checkout,
) -> Result<PostCheckout, TrunkError> {
    write_gate::hold_for_git(repo, |repo| match switch_as_is(repo, to, how.git) {
        Err(refused)
            if refused.code == Code::DirtyWorkdir
                && how.edits_in_the_way == EditsInTheWay::Autostash =>
        {
            autostash::switch(repo, to, how.git, refused)
        }
        switched => switched,
    })
}

fn switch_as_is(
    repo: &Repository,
    to: &NewHead<'_>,
    users_git: UsersGit,
) -> Result<PostCheckout, TrunkError> {
    let mut git = users_git(repo);
    git.args(["switch", "--quiet"]);
    to.name_to(&mut git);
    let output = output_or(&mut git, Code::CheckoutError)?;

    if output.status.success() {
        Ok(PostCheckout::default())
    } else if to.is_head_of(repo)? {
        // Git runs the hook once everything is checked out.
        Ok(PostCheckout {
            hook_printed: Some(refusal(&output)),
            ..PostCheckout::default()
        })
    } else {
        Err(refused(&output))
    }
}

fn refused(output: &Output) -> TrunkError {
    let message = refusal(output);
    let says = |sign: &str| message.contains(sign);
    let (code, way_out) =
        if says("untracked working tree files would be") || says("would lose untracked files") {
            (
                Code::UntrackedInTheWay,
                " Commit them first, or stage and stash them.",
            )
        } else if says("would be overwritten by checkout") {
            (Code::DirtyWorkdir, "")
        } else {
            return TrunkError::new(Code::CheckoutError, message);
        };

    let files: Vec<_> = message
        .lines()
        .filter_map(|line| line.strip_prefix('\t'))
        .collect();

    TrunkError::new(
        code,
        format!(
            "Checking this out would overwrite your uncommitted changes to {}.{way_out}",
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
