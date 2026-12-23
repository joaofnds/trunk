use std::process::Output;
use ts_rs::TS;

use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::{Code, TrunkError};

use super::on_repository;
use crate::commands::commit::conclude_with_message;
use crate::state::{OpenRepos, RepoState};
use crate::user_git::{UserGit, refusal};

/// How continuing a cherry-pick or revert ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Conclusion {
    /// The resolved changes were committed.
    Committed,
    /// The resolution left nothing to commit, so the operation ended without a commit.
    Skipped,
    /// The resolution changes something, and committing it needs a message.
    NeedsMessage,
}

/// Continue `sequencer`'s operation. Without a message, a resolution that needs one is
/// reported before the graph is read, since nothing in the repository changes.
pub(super) async fn continue_sequence<R: Runtime>(
    sequencer: Sequencer,
    activity: &crate::activity::Activity,
    app: &AppHandle<R>,
    path: String,
    message: Option<String>,
) -> Result<Conclusion, TrunkError> {
    if message.is_none() {
        let asked = path.clone();
        let asks = on_repository::read(activity, &app.state::<RepoState>(), move |repos| {
            asks_for_message(&asked, repos, sequencer)
        })
        .await?;
        if asks {
            return Ok(Conclusion::NeedsMessage);
        }
    }

    on_repository::change_among_open(activity, app, path, move |repos, path| {
        conclude(path, message.as_deref(), repos, sequencer)
    })
    .await
}

/// Whether continuing without a message would stop to ask for one, which changes
/// nothing in the repository.
fn asks_for_message(
    path: &str,
    state_map: &OpenRepos,
    sequencer: Sequencer,
) -> Result<bool, TrunkError> {
    let path_buf = state_map.path_for(path)?;
    state_map.hold_for_git(path, |_| Ok(!nothing_to_commit(path_buf, sequencer)?))
}

/// Ends a cherry-pick or revert with nothing left to commit by skipping it, and
/// otherwise commits it with `message`, or reports that it needs one.
pub(super) fn conclude(
    path: &str,
    message: Option<&str>,
    state_map: &OpenRepos,
    sequencer: Sequencer,
) -> Result<Conclusion, TrunkError> {
    let path_buf = state_map.path_for(path)?;
    state_map.hold_for_git(path, |_| {
        if nothing_to_commit(path_buf, sequencer)? {
            skip(path_buf, sequencer)?;
            return Ok(Conclusion::Skipped);
        }
        let Some(message) = message else {
            return Ok(Conclusion::NeedsMessage);
        };
        // Committing ends only the commit git stopped on, and leaves the rest of
        // the sequence waiting in git's todo list where nothing shows it.
        let rest_to_apply = in_sequence(path_buf, sequencer)?;
        conclude_with_message(path_buf, message, sequencer.error_code())?;
        if rest_to_apply {
            apply_rest_of_sequence(path_buf, sequencer)?;
        }
        Ok(Conclusion::Committed)
    })
}

/// Whether the operation `sequencer` names is still in progress with nothing left
/// to commit: nothing conflicts and the index holds HEAD's own tree.
pub(super) fn nothing_to_commit(
    path: &std::path::Path,
    sequencer: Sequencer,
) -> Result<bool, TrunkError> {
    let repo = git2::Repository::open(path)?;
    if !sequencer.is_stopped_in(repo.state()) {
        return Ok(false);
    }

    let index = repo.index()?;
    if index.has_conflicts() {
        return Ok(false);
    }

    let head_tree = repo.head()?.peel_to_tree()?;
    let staged = repo.diff_tree_to_index(Some(&head_tree), Some(&index), None)?;
    Ok(staged.deltas().len() == 0)
}

fn in_sequence(path: &std::path::Path, sequencer: Sequencer) -> Result<bool, TrunkError> {
    Ok(git2::Repository::open(path)?.state() == sequencer.sequence_state())
}

/// Moves a stopped pick or revert past its current commit, applying the rest of a
/// sequence started in a terminal.
pub(super) fn skip(path: &std::path::Path, sequencer: Sequencer) -> Result<(), TrunkError> {
    sequence_step(path, sequencer, "--skip")
}

fn apply_rest_of_sequence(path: &std::path::Path, sequencer: Sequencer) -> Result<(), TrunkError> {
    sequence_step(path, sequencer, "--continue")
}

/// A sequence started with `--edit` asks for every later commit's message, and
/// `--no-edit` does not override that, so the editor keeps the message git wrote.
fn sequence_step(
    path: &std::path::Path,
    sequencer: Sequencer,
    step: &str,
) -> Result<(), TrunkError> {
    let output = UserGit::in_dir(path)
        .args([sequencer.operation(), step])
        .env("GIT_EDITOR", "true")
        .output()
        .map_err(|e| TrunkError::new(sequencer.error_code(), e.to_string()))?;
    if output.status.success() {
        return Ok(());
    }
    Err(stopped_error(path, &output, sequencer.error_code()))
}

/// The error for a pick or revert git refused, named by what it left behind:
/// `conflict_state` when the index holds conflicted paths, and `other` with
/// git's own message otherwise. git's text is no guide, since the message for
/// a pick HEAD already has says "possibly due to conflict resolution".
pub(super) fn stopped_error(path: &std::path::Path, output: &Output, other: Code) -> TrunkError {
    let conflicted = git2::Repository::open(path)
        .and_then(|repo| repo.index())
        .is_ok_and(|index| index.has_conflicts());
    let code = if conflicted {
        Code::ConflictState
    } else {
        other
    };
    TrunkError::new(code, refusal(output))
}

/// A pick or revert cannot start over conflicted files, and git's own refusal names
/// them in its plumbing terms, so the refusal is made here in the user's.
pub(super) fn refuse_conflicts(repo: &git2::Repository, action: &str) -> Result<(), TrunkError> {
    if !repo.index()?.has_conflicts() {
        return Ok(());
    }

    Err(TrunkError::new(
        Code::ConflictInProgress,
        format!("Resolve the conflicted files before you {action}."),
    ))
}

/// The git operations that stop on a conflict and are continued one commit at a time.
#[derive(Debug, Clone, Copy)]
pub(super) enum Sequencer {
    CherryPick,
    Revert,
}

impl Sequencer {
    pub(super) const fn state(self) -> git2::RepositoryState {
        match self {
            Self::CherryPick => git2::RepositoryState::CherryPick,
            Self::Revert => git2::RepositoryState::Revert,
        }
    }

    /// The state of a pick or revert of several commits, which git applies one at
    /// a time from its todo list.
    const fn sequence_state(self) -> git2::RepositoryState {
        match self {
            Self::CherryPick => git2::RepositoryState::CherryPickSequence,
            Self::Revert => git2::RepositoryState::RevertSequence,
        }
    }

    fn is_stopped_in(self, state: git2::RepositoryState) -> bool {
        state == self.state() || state == self.sequence_state()
    }

    const fn operation(self) -> &'static str {
        match self {
            Self::CherryPick => "cherry-pick",
            Self::Revert => "revert",
        }
    }

    const fn error_code(self) -> Code {
        match self {
            Self::CherryPick => Code::CherryPickError,
            Self::Revert => Code::RevertError,
        }
    }
}
