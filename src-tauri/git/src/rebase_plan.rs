//! What Trunk plans for a rebase before it starts one: the todo, and the messages of the
//! commits the user reworded or squashed.

mod message_editor;
mod sequence_editor;

use std::path::{Path, PathBuf};

pub(crate) use message_editor::{KEYED_REBASE_SETTINGS, KeyedRebaseEditor};

use crate::commit_id::CommitId;
use crate::error::TrunkError;
use crate::git_file::read_trimmed;

pub(crate) struct RebasePlan {
    pub todo: String,
    pub messages: Vec<(CommitId, String)>,
}

impl RebasePlan {
    /// Writes the plan and the script that hands it to git, and returns the command git runs
    /// as its sequence editor. Both stay in `folder` until git has run it.
    ///
    /// # Errors
    ///
    /// Returns `io_error` when a file will not write.
    pub(crate) fn write(&self, folder: &Path) -> Result<String, TrunkError> {
        std::fs::write(folder.join("todo"), &self.todo)?;
        PlannedMessages::beside(folder).create(&self.messages)?;

        sequence_editor::write(folder)
    }
}

/// The folder that holds the planned messages, each in a file named for its commit. The
/// sequence editor copies it from beside the plan into the rebase's own folder, and git
/// removes it with the rest of the rebase, however that ends.
pub(crate) struct PlannedMessages(PathBuf);

impl PlannedMessages {
    const FOLDER: &str = "trunk-messages";

    pub(crate) fn beside(folder: &Path) -> Self {
        Self(folder.join(Self::FOLDER))
    }

    fn create(&self, messages: &[(CommitId, String)]) -> Result<(), TrunkError> {
        std::fs::create_dir(&self.0)?;
        for (commit, message) in messages {
            std::fs::write(self.file(*commit), message)?;
        }

        Ok(())
    }

    pub(crate) fn read(&self, commit: CommitId) -> Result<Option<String>, TrunkError> {
        let planned = read_trimmed(&self.file(commit))?;

        Ok(planned.map(|message| String::from_utf8_lossy(&message).into_owned()))
    }

    pub(crate) fn replace(&self, commit: CommitId, message: &str) -> Result<(), TrunkError> {
        std::fs::create_dir_all(&self.0)?;
        std::fs::write(self.file(commit), message)?;

        Ok(())
    }

    fn file(&self, commit: CommitId) -> PathBuf {
        self.0.join(commit.to_string())
    }
}

/// Writes a script git will run, with the name of the folder of planned messages put in.
fn write_script(path: &Path, body: &str) -> Result<(), TrunkError> {
    std::fs::write(
        path,
        body.replace("@PLANNED_MESSAGES@", PlannedMessages::FOLDER),
    )?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    }

    Ok(())
}
