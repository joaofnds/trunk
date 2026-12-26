use std::fs;
use std::path::{Path, PathBuf};

use super::histories::one_commit;
use super::{Session, TestRepository, git};
use crate::branch::DeletedBranch;
use crate::error::TrunkError;
use crate::worktree::{BranchHold, RemovalRisk, WorktreeRemoval};

/// `main` checked out in the repository's own folder, and `held`, at the same commit,
/// checked out in the linked worktree `wt`.
pub(crate) struct HeldBranch {
    pub(crate) session: Session,
    pub(crate) worktree: PathBuf,
}

impl HeldBranch {
    pub(crate) fn new() -> Self {
        Self::over(one_commit())
    }

    pub(crate) fn over(repository: TestRepository) -> Self {
        git(repository.repo_path(), &["branch", "held"]);
        let worktree = repository.add_linked_worktree("wt", "held");

        Self {
            session: Session::over(repository),
            worktree,
        }
    }

    pub(crate) fn assess(&self) -> Result<BranchHold, TrunkError> {
        self.session.assess("held")
    }

    pub(crate) fn delete(&self) -> Result<DeletedBranch, TrunkError> {
        self.session.delete("held")
    }

    /// Deletes the branch with its worktree, as the button of an offer does.
    pub(crate) fn accept_the_offer(&self) -> Result<DeletedBranch, TrunkError> {
        self.session.delete_with("held", &self.removal(false))
    }

    /// Deletes the branch with its worktree, whatever work a warning said it may hold.
    pub(crate) fn go_ahead(&self) -> Result<DeletedBranch, TrunkError> {
        self.session.delete_with("held", &self.removal(true))
    }

    pub(crate) fn removal(&self, go_ahead: bool) -> WorktreeRemoval {
        WorktreeRemoval {
            name: "wt".into(),
            path: self.path(),
            go_ahead,
        }
    }

    pub(crate) fn path(&self) -> String {
        self.worktree.display().to_string()
    }

    pub(crate) fn offered(&self) -> BranchHold {
        BranchHold::Offer {
            name: "wt".into(),
            path: self.path(),
        }
    }

    pub(crate) fn warned_of(&self, reasons: Vec<RemovalRisk>) -> BranchHold {
        BranchHold::Warn {
            name: "wt".into(),
            path: self.path(),
            reasons,
        }
    }

    pub(crate) fn write(&self, file: &str, contents: &str) {
        fs::write(self.worktree.join(file), contents).unwrap();
    }

    /// The file `name` of what the repository keeps of the worktree.
    pub(crate) fn record(&self, name: &str) -> PathBuf {
        self.session.repository.worktree_records("wt").join(name)
    }

    /// Moves the worktree's folder away, as unmounting the drive it is on does.
    pub(crate) fn take_the_folder_away(&self) {
        let elsewhere = self.session.repository.worktrees_dir().join("elsewhere");
        fs::rename(&self.worktree, elsewhere).unwrap();
    }

    /// Every file of the worktree and of what the repository keeps of it.
    pub(crate) fn contents(&self) -> Vec<(PathBuf, Vec<u8>)> {
        let mut contents = Vec::new();
        collect(&self.worktree, &mut contents);
        collect(&self.record(""), &mut contents);
        contents.sort();

        contents
    }

    #[track_caller]
    pub(crate) fn assert_gone(&self) {
        let repository = &self.session.repository;

        repository.assert_branch_not_exists("held");
        assert_eq!(repository.linked_worktrees(), Vec::<String>::new());
        assert!(!self.worktree.exists());
    }
}

fn collect(dir: &Path, contents: &mut Vec<(PathBuf, Vec<u8>)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        contents.push((dir.to_owned(), b"<unreadable>".to_vec()));
        return;
    };

    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            contents.push((path.clone(), Vec::new()));
            collect(&path, contents);
        } else {
            let bytes = fs::read(&path).unwrap_or_else(|_| b"<unreadable>".to_vec());
            contents.push((path, bytes));
        }
    }
}
