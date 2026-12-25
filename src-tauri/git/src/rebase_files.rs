//! What git keeps on disk of a rebase it has not finished.

use std::path::{Path, PathBuf};

use crate::commit_id::CommitId;
use crate::error::TrunkError;
use crate::git_file::read_trimmed;
use crate::message_comments::{without_conflict_list, without_squash_headings};

/// The folder a rebase Trunk starts keeps in git's own, holding the messages written before
/// it began, each in a file named for its commit. Git removes it with the rest of the
/// rebase, however that ends.
pub const PLANNED_MESSAGES: &str = "trunk-messages";

/// Git's two ways to rebase, which record the same facts in files of different names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Backend {
    Merge,
    Apply,
}

/// The files of one rebase. An apply-backend directory is also what `git am` leaves.
#[derive(Debug)]
pub struct RebaseFiles {
    directory: PathBuf,
    backend: Backend,
}

impl RebaseFiles {
    /// Those `git_dir` holds, or none when it holds no rebase.
    #[must_use]
    pub fn of(git_dir: &Path) -> Option<Self> {
        [
            (Backend::Merge, "rebase-merge"),
            (Backend::Apply, "rebase-apply"),
        ]
        .into_iter()
        .map(|(backend, name)| Self {
            directory: git_dir.join(name),
            backend,
        })
        .find(|files| files.directory.is_dir())
    }

    /// The full name of the ref being rebased, or `detached HEAD` when there is none.
    ///
    /// # Errors
    ///
    /// Returns `io_error` when the file will not read.
    pub fn head_name(&self) -> Result<Option<Vec<u8>>, TrunkError> {
        self.recorded("head-name")
    }

    /// The full names of the refs `--update-refs` moves when the rebase finishes.
    pub(crate) fn refs_to_move(&self) -> Result<Vec<Vec<u8>>, TrunkError> {
        let Some(update_refs) = self.recorded("update-refs")? else {
            return Ok(Vec::new());
        };

        // Each ref takes three lines: its name, then its oid before and after the rebase.
        let names = update_refs
            .split(|byte| *byte == b'\n')
            .step_by(3)
            .map(|name| name.trim_ascii().to_vec())
            .collect();

        Ok(names)
    }

    /// The commit it replays onto.
    ///
    /// # Errors
    ///
    /// Returns `io_error` when the file will not read, and `invalid_oid` when it names no
    /// commit.
    pub fn onto(&self) -> Result<Option<CommitId>, TrunkError> {
        self.text("onto")?.map(|onto| onto.parse()).transpose()
    }

    /// The commit it stopped at and how many there are, as in `2/5`.
    ///
    /// # Errors
    ///
    /// Returns `io_error` when a file will not read.
    pub fn progress(&self) -> Result<Option<String>, TrunkError> {
        let (step, last) = match self.backend {
            Backend::Merge => ("msgnum", "end"),
            Backend::Apply => ("next", "last"),
        };

        Ok(self
            .text(step)?
            .zip(self.text(last)?)
            .map(|(step, last)| format!("{step}/{last}")))
    }

    /// The message the commit it stopped at will take, or none at a stop that commits
    /// nothing. It is the one planned for the commit where there is one, and otherwise
    /// git's, without the comments git put in it.
    ///
    /// # Errors
    ///
    /// Returns `io_error` when a file will not read.
    pub fn message(&self) -> Result<Option<String>, TrunkError> {
        let step = self.last_step()?;
        if let Some(planned) = step.as_ref().and_then(Step::planned_message)
            && let Some(message) = self.text(&planned)?
        {
            return Ok(Some(message));
        }

        let Some(prepared) = self.text(self.message_file())? else {
            return Ok(None);
        };
        if step.is_some_and(|step| step.folds_into_the_one_before()) {
            return Ok(Some(without_squash_headings(&prepared)));
        }

        Ok(Some(without_conflict_list(&prepared).to_owned()))
    }

    /// Plans another message for the commit it stopped at. A rebase that applies patches
    /// has no plan, so there it takes the place of git's.
    ///
    /// # Errors
    ///
    /// Returns `io_error` when a file will not be read or written.
    pub fn set_message(&self, message: &str) -> Result<(), TrunkError> {
        let planned = self.last_step()?.and_then(|step| step.planned_message());
        let file = match &planned {
            Some(planned) => {
                std::fs::create_dir_all(self.directory.join(PLANNED_MESSAGES))?;
                planned
            }
            None => self.message_file(),
        };
        std::fs::write(self.directory.join(file), message)?;

        Ok(())
    }

    /// The commit whose changes did not combine cleanly, as git abbreviated it. The merge
    /// backend leaves it out when it could not start on the commit, as when an untracked
    /// file is in the way, and the apply backend never records it.
    ///
    /// # Errors
    ///
    /// Returns `io_error` when the file will not read.
    pub fn stopped_at(&self) -> Result<Option<String>, TrunkError> {
        self.text("stopped-sha")
    }

    /// Whether it applies patches, which record in `REBASE_HEAD` alone where they stopped.
    pub(crate) fn applies_patches(&self) -> bool {
        self.backend == Backend::Apply
    }

    /// Whether git refused its todo before it ran any of it. Only the merge backend runs
    /// one.
    #[must_use]
    pub fn refused_its_todo(&self) -> bool {
        self.backend == Backend::Merge && !self.directory.join("done").exists()
    }

    /// The step it stopped at. Git copies each one into `done` as it takes it.
    fn last_step(&self) -> Result<Option<Step>, TrunkError> {
        let done = self.text("done")?;

        Ok(done.and_then(|done| done.lines().next_back().map(|line| Step(line.to_owned()))))
    }

    const fn message_file(&self) -> &'static str {
        match self.backend {
            Backend::Merge => "message",
            Backend::Apply => "final-commit",
        }
    }

    fn recorded(&self, file: &str) -> Result<Option<Vec<u8>>, TrunkError> {
        read_trimmed(&self.directory.join(file))
    }

    fn text(&self, file: &str) -> Result<Option<String>, TrunkError> {
        let recorded = self.recorded(file)?;

        Ok(recorded.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()))
    }
}

/// One line of the todo, as in `squash <commit> # <subject>`.
struct Step(String);

impl Step {
    /// Where a message planned for its commit would be.
    fn planned_message(&self) -> Option<String> {
        let commit: CommitId = self.0.split_whitespace().nth(1)?.parse().ok()?;

        Some(format!("{PLANNED_MESSAGES}/{commit}"))
    }

    fn folds_into_the_one_before(&self) -> bool {
        let command = self.0.split_whitespace().next();

        matches!(command, Some("squash" | "s" | "fixup" | "f"))
    }
}

#[cfg(test)]
mod tests;
