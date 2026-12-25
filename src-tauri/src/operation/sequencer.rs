use std::process::Output;

use git2::{Repository, RepositoryState};
use serde::Serialize;
use trunk_git::error::{Code, TrunkError};
use trunk_git::write_gate;
use ts_rs::TS;

use super::commit;
use crate::user_git::{UserGit, refusal};

/// How continuing a cherry-pick or revert ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Conclusion {
    /// The resolved changes were committed.
    Committed,
    /// The resolution left nothing to commit, so the operation ended without a commit.
    Skipped,
    /// The resolution changes something, and committing it needs a message.
    NeedsMessage,
}

/// The git operations that stop on a conflict and are continued one commit at a time.
#[derive(Debug, Clone, Copy)]
pub enum Sequencer {
    CherryPick,
    Revert,
}

impl Sequencer {
    /// Whether continuing without a message would stop to ask for one, which changes
    /// nothing in the repository.
    pub(crate) fn needs_message(self, repo: &Repository) -> Result<bool, TrunkError> {
        write_gate::hold_for_git(repo, |repo| {
            self.refuse_when_ended(repo)?;

            Ok(!self.has_nothing_to_commit(repo)?)
        })
    }

    /// Ends the operation with nothing left to commit by skipping it, and otherwise commits
    /// it with `message`, or leaves it in progress as `NeedsMessage` when there is none. An
    /// operation on several commits started in a terminal then applies the rest.
    ///
    /// # Errors
    ///
    /// Returns `conflict_state` when the rest of a sequence stops on a conflict, and the
    /// operation's own code when the operation has already ended, or, carrying git's own
    /// message, when `git` will not run or the commit fails.
    pub fn conclude(
        self,
        repo: &Repository,
        message: Option<&str>,
    ) -> Result<Conclusion, TrunkError> {
        write_gate::hold_for_git(repo, |repo| {
            self.refuse_when_ended(repo)?;
            if self.has_nothing_to_commit(repo)? {
                self.skip(repo)?;
                return Ok(Conclusion::Skipped);
            }
            let Some(message) = message else {
                return Ok(Conclusion::NeedsMessage);
            };

            // Committing ends only the commit git stopped on, and leaves the rest of
            // the sequence waiting in git's todo list where nothing shows it.
            let rest_to_apply = repo.state() == self.sequence_state();
            commit::conclude(repo, message, self.error_code())?;
            if rest_to_apply {
                self.step(repo, "--continue")?;
            }

            Ok(Conclusion::Committed)
        })
    }

    /// Abandons the operation and puts back the tree it started from.
    ///
    /// # Errors
    ///
    /// Returns the operation's own code carrying git's own message when `git` will not run
    /// or the abort fails.
    pub fn abort(self, repo: &Repository) -> Result<(), TrunkError> {
        write_gate::hold_for_git(repo, |repo| {
            UserGit::in_repository(repo)
                .args([self.operation(), "--abort"])
                .run(self.error_code())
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
        [self.state(), self.sequence_state()].contains(&repo.state())
    }

    /// Whether the operation is still in progress with nothing left to commit: nothing
    /// conflicts and the index holds HEAD's own tree.
    pub(super) fn has_nothing_to_commit(self, repo: &Repository) -> Result<bool, TrunkError> {
        if !self.is_in_progress(repo) {
            return Ok(false);
        }

        let index = index_git_left(repo)?;
        if index.has_conflicts() {
            return Ok(false);
        }

        let head_tree = repo.head()?.peel_to_tree()?;
        let staged = repo.diff_tree_to_index(Some(&head_tree), Some(&index), None)?;

        Ok(staged.deltas().len() == 0)
    }

    /// Moves the stopped operation past its current commit, applying the rest of a
    /// sequence started in a terminal.
    pub(super) fn skip(self, repo: &Repository) -> Result<(), TrunkError> {
        self.step(repo, "--skip")
    }

    /// A sequence started with `--edit` asks for every later commit's message, and
    /// `--no-edit` does not override that, so the editor keeps the message git wrote.
    fn step(self, repo: &Repository, step: &str) -> Result<(), TrunkError> {
        let output = UserGit::in_repository(repo)
            .args([self.operation(), step])
            .env("GIT_EDITOR", "true")
            .output()
            .map_err(|e| TrunkError::new(self.error_code(), e.to_string()))?;
        if output.status.success() {
            return Ok(());
        }

        Err(self.stopped(repo, &output))
    }

    /// The error for an operation git refused, named by what it left behind:
    /// `conflict_state` when the index holds conflicted paths, and the operation's own code
    /// with git's own message otherwise. git's text is no guide, since the message for
    /// a pick HEAD already has says "possibly due to conflict resolution".
    pub(super) fn stopped(self, repo: &Repository, output: &Output) -> TrunkError {
        let conflicted = index_git_left(repo).is_ok_and(|index| index.has_conflicts());
        let code = if conflicted {
            Code::ConflictState
        } else {
            self.error_code()
        };

        TrunkError::new(code, refusal(output))
    }

    const fn state(self) -> RepositoryState {
        match self {
            Self::CherryPick => RepositoryState::CherryPick,
            Self::Revert => RepositoryState::Revert,
        }
    }

    /// The state of a pick or revert of several commits, which git applies one at
    /// a time from its todo list.
    const fn sequence_state(self) -> RepositoryState {
        match self {
            Self::CherryPick => RepositoryState::CherryPickSequence,
            Self::Revert => RepositoryState::RevertSequence,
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
