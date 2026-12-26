use std::path::{Path, PathBuf};

use serde::Serialize;
use ts_rs::TS;

use crate::commit_id::CommitId;
use crate::error::TrunkError;
use crate::git_file::read_trimmed;
use crate::operation::message_comments::{without_conflict_list, without_squash_headings};
use crate::operation::rebase_plan::PlannedMessages;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Backend {
    Merge,
    Apply,
}

#[derive(Debug, PartialEq, Eq, Serialize, Clone, Copy, TS)]
pub struct RebaseProgress {
    pub step: u32,
    pub of: u32,
}

/// The files of one rebase. An apply-backend directory is also what `git am` leaves.
#[derive(Debug)]
pub(crate) struct RebaseFiles {
    directory: PathBuf,
    backend: Backend,
}

impl RebaseFiles {
    #[must_use]
    pub(crate) fn of(git_dir: &Path) -> Option<Self> {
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
    pub(crate) fn head_name(&self) -> Result<Option<Vec<u8>>, TrunkError> {
        self.recorded("head-name")
    }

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

    /// # Errors
    ///
    /// Returns `io_error` when the file will not read, and `invalid_oid` when it names no
    /// commit.
    pub(crate) fn onto(&self) -> Result<Option<CommitId>, TrunkError> {
        self.text("onto")?.map(|onto| onto.parse()).transpose()
    }

    /// # Errors
    ///
    /// Returns `io_error` when a file will not read.
    pub(crate) fn progress(&self) -> Result<Option<RebaseProgress>, TrunkError> {
        let (step, last) = match self.backend {
            Backend::Merge => ("msgnum", "end"),
            Backend::Apply => ("next", "last"),
        };

        Ok(self
            .number(step)?
            .zip(self.number(last)?)
            .map(|(step, of)| RebaseProgress { step, of }))
    }

    /// The message the commit it stopped at will take, or none at a stop that commits
    /// nothing. It is the one planned for the commit where there is one, and otherwise
    /// git's, without the comments git put in it.
    ///
    /// # Errors
    ///
    /// Returns `io_error` when a file will not read.
    pub(crate) fn message(&self) -> Result<Option<String>, TrunkError> {
        let step = self.last_step()?;
        if let Some(commit) = step.as_ref().and_then(Step::commit)
            && let Some(message) = self.planned_messages().read(commit)?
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
    pub(crate) fn set_message(&self, message: &str) -> Result<(), TrunkError> {
        if let Some(commit) = self.last_step()?.as_ref().and_then(Step::commit) {
            return self.planned_messages().replace(commit, message);
        }

        std::fs::write(self.directory.join(self.message_file()), message)?;

        Ok(())
    }

    /// The commit whose changes did not combine cleanly, as git abbreviated it. The merge
    /// backend leaves it out when it could not start on the commit, as when an untracked
    /// file is in the way, and the apply backend never records it.
    ///
    /// # Errors
    ///
    /// Returns `io_error` when the file will not read.
    pub(crate) fn stopped_at(&self) -> Result<Option<String>, TrunkError> {
        self.text("stopped-sha")
    }

    /// Whether it applies patches, which record in `REBASE_HEAD` alone where they stopped.
    pub(crate) fn applies_patches(&self) -> bool {
        self.backend == Backend::Apply
    }

    #[must_use]
    pub(crate) fn refused_its_todo(&self) -> bool {
        self.backend == Backend::Merge && !self.directory.join("done").exists()
    }

    /// Whether git was killed before it wrote down where an abort goes back to, which leaves
    /// a rebase that git's own abort, continue and skip all refuse to read.
    #[must_use]
    pub(crate) fn never_began(&self) -> bool {
        self.backend == Backend::Merge && !self.directory.join("orig-head").exists()
    }

    /// The commit that holds the uncommitted changes git set aside.
    ///
    /// # Errors
    ///
    /// Returns `io_error` when the file will not read, and `invalid_oid` when it names no
    /// commit.
    pub(crate) fn autostash(&self) -> Result<Option<CommitId>, TrunkError> {
        self.text("autostash")?.map(|held| held.parse()).transpose()
    }

    /// # Errors
    ///
    /// Returns `io_error` when the file will not go.
    pub(crate) fn forget_autostash(&self) -> Result<(), TrunkError> {
        Ok(std::fs::remove_file(self.directory.join("autostash"))?)
    }

    /// The step it stopped at. Git copies each one into `done` as it takes it.
    fn last_step(&self) -> Result<Option<Step>, TrunkError> {
        let done = self.text("done")?;

        Ok(done.and_then(|done| done.lines().next_back().map(|line| Step(line.to_owned()))))
    }

    fn planned_messages(&self) -> PlannedMessages {
        PlannedMessages::beside(&self.directory)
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

    /// None as well where git has made the file and not yet written the number in it.
    fn number(&self, file: &str) -> Result<Option<u32>, TrunkError> {
        Ok(self.text(file)?.and_then(|text| text.parse().ok()))
    }

    fn text(&self, file: &str) -> Result<Option<String>, TrunkError> {
        let recorded = self.recorded(file)?;

        Ok(recorded.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()))
    }
}

struct Step(String);

impl Step {
    fn commit(&self) -> Option<CommitId> {
        self.0.split_whitespace().nth(1)?.parse().ok()
    }

    fn folds_into_the_one_before(&self) -> bool {
        let command = self.0.split_whitespace().next();

        matches!(command, Some("squash" | "s" | "fixup" | "f"))
    }
}

#[cfg(test)]
mod tests;
