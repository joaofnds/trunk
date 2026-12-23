use serde::Deserialize;
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::repository::head_if_still;
use trunk_git::write_gate;
use ts_rs::TS;

use crate::user_git::UserGit;

/// A commit message as the forms send it.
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

/// Commit the index through `git commit`, so the repository's hooks run and
/// the commit is signed as its config asks. git concludes a cherry-pick or
/// revert in progress itself.
///
/// # Errors
///
/// Returns `commit_error` carrying git's own output when `git` will not run or refuses
/// the commit, a hook's refusal included.
pub fn create(repo: &git2::Repository, message: &NewMessage) -> Result<(), TrunkError> {
    write_gate::hold_for_git(repo, |repo| run_commit(repo, &["-m", &message.text()]))
}

/// The message an amend leaves on the commit.
pub enum AmendMessage {
    /// The commit's own message, byte for byte, as `git commit --amend --no-edit`.
    Keep,
    Replace(NewMessage),
}

/// Replace HEAD's commit through `git commit --amend`, with the current index.
///
/// `expected_head` is the commit the user chose to amend, HEAD when they did. The original
/// author stays, as in the terminal.
///
/// # Errors
///
/// Returns `amend_stale` when HEAD is no longer `expected_head`, the git error when HEAD
/// will not read, and `commit_error` carrying git's own output when `git` will not run
/// or refuses the amend, a hook's refusal included.
pub fn amend(
    repo: &git2::Repository,
    expected_head: CommitId,
    message: &AmendMessage,
) -> Result<(), TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        // An amend queued behind a pull or another commit would otherwise
        // replace the commit that landed meanwhile, under this message.
        if head_if_still(repo, expected_head)?.is_none() {
            return Err(TrunkError::new(
                Code::AmendStale,
                "HEAD is no longer the commit this amend was opened on, so nothing was amended",
            ));
        }

        match message {
            AmendMessage::Keep => run_commit(repo, &["--amend", "--no-edit"]),
            AmendMessage::Replace(message) => run_commit(repo, &["--amend", "-m", &message.text()]),
        }
    })
}

/// Concludes a merge, cherry-pick or revert by committing the staged result.
///
/// `--cleanup=strip` drops git's `# Conflicts:` block from `message`, and `git commit`
/// clears the operation's `*_HEAD` file.
///
/// # Errors
///
/// Returns `code` with the reason git would not start, or with its refusal.
pub(crate) fn conclude(
    repo: &git2::Repository,
    message: &str,
    code: Code,
) -> Result<(), TrunkError> {
    UserGit::in_repository(repo)
        .args(["commit", "-m", message, "--cleanup=strip"])
        .run(code)
}

fn run_commit(repo: &git2::Repository, flags: &[&str]) -> Result<(), TrunkError> {
    UserGit::in_repository(repo)
        .arg("commit")
        .args(flags)
        .run(Code::CommitError)
}
