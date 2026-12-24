use std::path::PathBuf;

/// What git keeps on disk of a rebase that stopped. Its two backends keep the same facts
/// in files of different names.
pub(super) struct RebaseFiles {
    directory: PathBuf,
    step: &'static str,
    last_step: &'static str,
    message: &'static str,
}

impl RebaseFiles {
    pub(super) fn of(repo: &git2::Repository) -> Self {
        let merge_backend = repo.path().join("rebase-merge");
        if merge_backend.exists() {
            return Self {
                directory: merge_backend,
                step: "msgnum",
                last_step: "end",
                message: "message",
            };
        }

        Self {
            directory: repo.path().join("rebase-apply"),
            step: "next",
            last_step: "last",
            message: "final-commit",
        }
    }

    /// The branch being rebased, which git writes as `detached HEAD` when there is none.
    pub(super) fn branch(&self) -> Option<String> {
        let name = self.read("head-name")?;

        Some(name.strip_prefix("refs/heads/").unwrap_or(&name).to_owned())
    }

    pub(super) fn onto(&self) -> Option<String> {
        self.read("onto")
    }

    /// The commit it stopped at and how many there are, as in `2/5`.
    pub(super) fn progress(&self) -> Option<String> {
        self.read(self.step)
            .zip(self.read(self.last_step))
            .map(|(step, last)| format!("{step}/{last}"))
    }

    /// The message the commit it stopped at will take.
    pub(super) fn message(&self) -> Option<String> {
        self.read(self.message)
    }

    /// Gives the commit it stopped at another message. A stop that commits nothing has
    /// none to give.
    ///
    /// # Errors
    ///
    /// Returns the system's error when the message will not write.
    pub(super) fn set_message(&self, message: &str) -> std::io::Result<()> {
        let file = self.directory.join(self.message);
        if file.exists() {
            std::fs::write(file, message)?;
        }

        Ok(())
    }

    fn read(&self, file: &str) -> Option<String> {
        let text = std::fs::read_to_string(self.directory.join(file)).ok()?;

        Some(text.trim().to_owned())
    }
}
