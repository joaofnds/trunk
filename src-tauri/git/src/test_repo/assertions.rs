use std::fs;
use std::path::Path;

use super::TestRepository;
use crate::commit_id::CommitId;
#[cfg(test)]
use crate::error::{Code, TrunkError};
use crate::refs;
use crate::status::{self, ChangedFile, WorkingTree};
use crate::tree_entry;

impl TestRepository {
    /// # Panics
    ///
    /// When `file` is not staged.
    #[track_caller]
    pub fn assert_file_staged(&self, file: &str) {
        let staged = self.working_tree().staged;

        assert!(names(&staged, file), "'{file}' is not among {staged:?}");
    }

    /// # Panics
    ///
    /// When `file` has no unstaged change.
    #[track_caller]
    pub fn assert_file_unstaged(&self, file: &str) {
        let unstaged = self.working_tree().unstaged;

        assert!(names(&unstaged, file), "'{file}' is not among {unstaged:?}");
    }

    /// # Panics
    ///
    /// When a file is staged, unstaged or conflicted.
    #[track_caller]
    pub fn assert_status_clean(&self) {
        assert_eq!(self.working_tree(), WorkingTree::default());
    }

    fn working_tree(&self) -> WorkingTree {
        status::working_tree(&self.repo()).unwrap()
    }

    /// # Panics
    ///
    /// When there is no local branch `name`.
    #[track_caller]
    pub fn assert_branch_exists(&self, name: &str) {
        assert!(self.has(&format!("refs/heads/{name}")), "no branch {name}");
    }

    /// # Panics
    ///
    /// When there is a local branch `name`.
    #[track_caller]
    pub fn assert_branch_not_exists(&self, name: &str) {
        assert!(
            !self.has(&format!("refs/heads/{name}")),
            "there is a branch {name}"
        );
    }

    /// # Panics
    ///
    /// When there is no tag `name`.
    #[track_caller]
    pub fn assert_tag_exists(&self, name: &str) {
        assert!(self.has(&format!("refs/tags/{name}")), "no tag {name}");
    }

    fn has(&self, name: &str) -> bool {
        refs::exists(&self.repo(), name).unwrap()
    }

    /// # Panics
    ///
    /// When HEAD is not the branch `branch`.
    #[track_caller]
    pub fn assert_head_at(&self, branch: &str) {
        let repo = self.repo();

        assert_eq!(repo.head().unwrap().shorthand().unwrap(), branch);
    }

    /// # Panics
    ///
    /// When HEAD does not reach `expected` commits.
    #[track_caller]
    pub fn assert_commit_count(&self, expected: usize) {
        let repo = self.repo();
        let mut reached = repo.revwalk().unwrap();
        reached.push_head().unwrap();

        assert_eq!(reached.count(), expected);
    }

    /// # Panics
    ///
    /// When the message of HEAD's commit does not contain `expected`.
    #[track_caller]
    pub fn assert_head_message(&self, expected: &str) {
        let repo = self.repo();
        let head = repo.head().unwrap().peel_to_commit().unwrap();
        let message = head.message().unwrap();

        assert!(message.contains(expected), "HEAD's message is {message:?}");
    }

    /// # Panics
    ///
    /// When HEAD's commit does not hold `file`.
    #[track_caller]
    pub fn assert_head_has_file(&self, file: &str) {
        let repo = self.repo();
        let tree = repo.head().unwrap().peel_to_tree().unwrap();

        assert!(
            tree_entry::at(&tree, Path::new(file)).unwrap().is_some(),
            "HEAD holds no '{file}'"
        );
    }

    /// # Panics
    ///
    /// When `file` does not hold `expected`.
    #[track_caller]
    pub fn assert_file_content(&self, file: &str, expected: &str) {
        let content = fs::read_to_string(self.repo_path().join(file))
            .unwrap_or_else(|e| panic!("reading '{file}': {e}"));

        assert_eq!(content, expected, "in '{file}'");
    }

    /// # Panics
    ///
    /// When the stash entry `oid` does not hold `expected` in `file`.
    #[track_caller]
    pub fn assert_stash_content(&self, oid: CommitId, file: &str, expected: &str) {
        let repo = self.repo();
        let tree = repo.find_commit(oid.oid()).unwrap().tree().unwrap();
        let entry = tree_entry::at(&tree, Path::new(file))
            .unwrap()
            .unwrap_or_else(|| panic!("the stash entry holds no '{file}'"));
        let blob = entry.to_object(&repo).unwrap().peel_to_blob().unwrap();

        assert_eq!(
            String::from_utf8_lossy(blob.content()),
            expected,
            "in '{file}'"
        );
    }
}

fn names(files: &[ChangedFile], file: &str) -> bool {
    files.iter().any(|changed| changed.path == file.into())
}

#[cfg(test)]
pub(crate) fn code<T>(result: Result<T, TrunkError>) -> Result<(), Code> {
    result.map(drop).map_err(|error| error.code)
}
