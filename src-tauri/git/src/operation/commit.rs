use git2::Repository;
use serde::Deserialize;
use ts_rs::TS;

use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use crate::git_process::{UsersGit, run};
use crate::head;
use crate::write_gate;

#[derive(Deserialize, TS)]
pub struct NewMessage {
    pub subject: String,
    pub body: Option<String>,
}

impl NewMessage {
    fn text(&self) -> String {
        match &self.body {
            Some(body) if !body.trim().is_empty() => format!("{}\n\n{body}", self.subject),
            _ => self.subject.clone(),
        }
    }
}

/// # Errors
///
/// Returns `commit_error` carrying git's own output when `users_git` will not run or
/// refuses the commit, a hook's refusal included.
pub fn create(
    repo: &Repository,
    message: &NewMessage,
    users_git: UsersGit,
) -> Result<(), TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        run_commit(repo, &["-m", &message.text()], users_git)
    })
}

pub enum AmendMessage {
    Keep,
    Replace(NewMessage),
}

/// # Errors
///
/// Returns `amend_stale` when HEAD is no longer `expected_head`, the git error when HEAD
/// will not read, and `commit_error` carrying git's own output when `users_git` will not
/// run or refuses the amend, a hook's refusal included.
pub fn amend(
    repo: &Repository,
    expected_head: CommitId,
    message: &AmendMessage,
    users_git: UsersGit,
) -> Result<(), TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        // An amend queued behind a pull or another commit would otherwise
        // replace the commit that landed meanwhile, under this message.
        if head::commit_if_still(repo, expected_head)?.is_none() {
            return Err(TrunkError::new(
                Code::AmendStale,
                "HEAD is no longer the commit this amend was opened on, so nothing was amended",
            ));
        }

        match message {
            AmendMessage::Keep => run_commit(repo, &["--amend", "--no-edit"], users_git),
            AmendMessage::Replace(message) => {
                run_commit(repo, &["--amend", "-m", &message.text()], users_git)
            }
        }
    })
}

/// Concludes a merge, cherry-pick or revert by committing the staged result. `git commit`
/// clears the operation's `*_HEAD` file.
///
/// # Errors
///
/// Returns `code` carrying git's own output when `users_git` will not run or refuses the
/// commit, a hook's refusal included.
pub(crate) fn conclude(
    repo: &Repository,
    message: &str,
    code: Code,
    users_git: UsersGit,
) -> Result<(), TrunkError> {
    run(users_git(repo).args(["commit", "-m", message]), code)
}

fn run_commit(repo: &Repository, flags: &[&str], users_git: UsersGit) -> Result<(), TrunkError> {
    run(users_git(repo).arg("commit").args(flags), Code::CommitError)
}

#[cfg(all(test, unix))]
mod tests;
