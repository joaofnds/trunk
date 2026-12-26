use std::process::Output;

use git2::{Commit, Repository};
use serde::Serialize;
use ts_rs::TS;

use crate::error::{Code, TrunkError};
use crate::git_process::{UsersGit, output_or, refusal, run};
use crate::operation::commit;
use crate::operation::conflict_stop::{ConflictStop, Outcome, StoppedOperation};
use crate::operation::heads;
use crate::operation::in_progress::{OperationKind, applies_several_commits};
use crate::{status, write_gate};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Conclusion {
    Committed,
    Skipped,
    NeedsMessage,
    /// The commit it was at is done with, and the next one of the sequence conflicts.
    Stopped(ConflictStop),
}

#[derive(Debug, Clone, Copy)]
pub enum Sequencer {
    CherryPick,
    Revert,
}

impl Sequencer {
    /// # Errors
    ///
    /// Returns the operation's own code when the operation has already ended, and the git
    /// error when the index or HEAD will not read.
    pub fn needs_message(self, repo: &Repository) -> Result<bool, TrunkError> {
        write_gate::hold_for_git(repo, |repo| {
            self.refuse_when_ended(repo)?;

            Ok(!self.has_nothing_to_commit(repo)?)
        })
    }

    /// # Errors
    ///
    /// Returns the operation's own code when the operation has already ended, or, carrying
    /// git's own message, when `users_git` will not run or the commit fails.
    pub fn conclude(
        self,
        repo: &Repository,
        message: Option<&str>,
        users_git: UsersGit,
    ) -> Result<Conclusion, TrunkError> {
        write_gate::hold_for_git(repo, |repo| {
            self.refuse_when_ended(repo)?;
            if self.has_nothing_to_commit(repo)? {
                return Ok(match self.skip(repo, users_git)? {
                    Outcome::Landed => Conclusion::Skipped,
                    Outcome::Stopped(stop) => Conclusion::Stopped(stop),
                });
            }

            let Some(message) = message else {
                return Ok(Conclusion::NeedsMessage);
            };

            // Committing ends only the commit git stopped on, and leaves the rest of
            // the sequence waiting in git's todo list where nothing shows it.
            let rest_to_apply = applies_several_commits(repo);
            commit::conclude(repo, message, self.error_code(), users_git)?;
            if rest_to_apply
                && let Outcome::Stopped(stop) = self.step(repo, "--continue", users_git)?
            {
                return Ok(Conclusion::Stopped(stop));
            }

            Ok(Conclusion::Committed)
        })
    }

    /// # Errors
    ///
    /// Returns the operation's own code carrying git's own message when `users_git` will not
    /// run or the abort fails.
    pub fn abort(self, repo: &Repository, users_git: UsersGit) -> Result<(), TrunkError> {
        write_gate::hold_for_git(repo, |repo| {
            run(
                users_git(repo).args([self.operation(), "--abort"]),
                self.error_code(),
            )
        })
    }

    /// Committing now would put whatever is staged under this operation's message.
    fn refuse_when_ended(self, repo: &Repository) -> Result<(), TrunkError> {
        if self.is_in_progress(repo) {
            return Ok(());
        }

        Err(TrunkError::new(
            self.error_code(),
            format!(
                "The {} has already ended, so nothing was committed.",
                self.operation()
            ),
        ))
    }

    fn is_in_progress(self, repo: &Repository) -> bool {
        OperationKind::under_way(repo) == Some(self.kind())
    }

    pub(super) fn has_nothing_to_commit(self, repo: &Repository) -> Result<bool, TrunkError> {
        if !self.is_in_progress(repo) {
            return Ok(false);
        }

        let index = index_git_left(repo)?;
        if index.has_conflicts() {
            return Ok(false);
        }

        Ok(!status::has_staged_changes(repo, &index)?)
    }

    pub(super) fn skip(
        self,
        repo: &Repository,
        users_git: UsersGit,
    ) -> Result<Outcome, TrunkError> {
        self.step(repo, "--skip", users_git)
    }

    /// A sequence started with `--edit` asks for every later commit's message, and
    /// `--no-edit` does not override that, so the editor keeps the message git wrote.
    fn step(
        self,
        repo: &Repository,
        step: &str,
        users_git: UsersGit,
    ) -> Result<Outcome, TrunkError> {
        let output = output_or(
            users_git(repo)
                .args([self.operation(), step])
                .env("GIT_EDITOR", "true"),
            self.error_code(),
        )?;
        if output.status.success() {
            return Ok(Outcome::Landed);
        }

        self.stopped(repo, &output).map(Outcome::Stopped)
    }

    /// The stop git left where it did not succeed, or git's refusal where it left none. The
    /// index tells the two apart, since git's text says "possibly due to conflict
    /// resolution" of a pick HEAD already has.
    pub(super) fn stopped(
        self,
        repo: &Repository,
        output: &Output,
    ) -> Result<ConflictStop, TrunkError> {
        let conflicted = index_git_left(repo).is_ok_and(|index| index.has_conflicts());
        if conflicted && let Some(commit) = self.head(repo)? {
            return Ok(ConflictStop {
                operation: self.stopped_operation(),
                commit: commit.id().into(),
            });
        }

        Err(TrunkError::new(self.error_code(), refusal(output)))
    }

    /// The commit it is at, which git records from the start of the operation to its end.
    fn head(self, repo: &Repository) -> Result<Option<Commit<'_>>, TrunkError> {
        match self {
            Self::CherryPick => heads::cherry_pick_head(repo),
            Self::Revert => heads::revert_head(repo),
        }
    }

    const fn stopped_operation(self) -> StoppedOperation {
        match self {
            Self::CherryPick => StoppedOperation::CherryPick,
            Self::Revert => StoppedOperation::Revert,
        }
    }

    const fn kind(self) -> OperationKind {
        match self {
            Self::CherryPick => OperationKind::CherryPick,
            Self::Revert => OperationKind::Revert,
        }
    }

    const fn operation(self) -> &'static str {
        match self {
            Self::CherryPick => "cherry-pick",
            Self::Revert => "revert",
        }
    }

    pub(super) const fn error_code(self) -> Code {
        match self {
            Self::CherryPick => Code::CherryPickError,
            Self::Revert => Code::RevertError,
        }
    }

    /// A pick or revert cannot start over conflicted files, and git's own refusal names
    /// them in its plumbing terms, so the refusal is made here in the user's.
    pub(super) fn refuse_conflicts(self, repo: &Repository) -> Result<(), TrunkError> {
        if !index_git_left(repo)?.has_conflicts() {
            return Ok(());
        }

        Err(TrunkError::new(
            Code::ConflictInProgress,
            format!(
                "Resolve the conflicted files before you {}.",
                self.operation()
            ),
        ))
    }
}

/// The index as it is on disk now. A repository keeps the one it read first, and git
/// writes its own while it runs.
fn index_git_left(repo: &Repository) -> Result<git2::Index, TrunkError> {
    let mut index = repo.index()?;
    index.read(true)?;

    Ok(index)
}

#[cfg(all(test, unix))]
mod tests;
