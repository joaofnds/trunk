use crate::common::context::TestContext;
use trunk_git::commit_id::CommitId;
use trunk_git::tree_entry;

impl TestContext {
    pub(crate) fn assert_file_staged(&self, file: &str) {
        let status = trunk_lib::commands::staging::WorkingTreeStatus::read(&self.repo())
            .expect("reading the status failed");
        assert!(
            status.staged.iter().any(|f| f.path == file),
            "expected '{}' to be staged, but staged files are: {:?}",
            file,
            status.staged.iter().map(|f| &f.path).collect::<Vec<_>>()
        );
    }

    pub(crate) fn assert_file_unstaged(&self, file: &str) {
        let status = trunk_lib::commands::staging::WorkingTreeStatus::read(&self.repo())
            .expect("reading the status failed");
        assert!(
            status.unstaged.iter().any(|f| f.path == file),
            "expected '{}' to be unstaged, but unstaged files are: {:?}",
            file,
            status.unstaged.iter().map(|f| &f.path).collect::<Vec<_>>()
        );
    }

    pub(crate) fn assert_status_clean(&self) {
        let status = trunk_lib::commands::staging::WorkingTreeStatus::read(&self.repo())
            .expect("reading the status failed");
        assert!(
            status.staged.is_empty(),
            "expected no staged files, got: {:?}",
            status.staged.iter().map(|f| &f.path).collect::<Vec<_>>()
        );
        assert!(
            status.unstaged.is_empty(),
            "expected no unstaged files, got: {:?}",
            status.unstaged.iter().map(|f| &f.path).collect::<Vec<_>>()
        );
        assert!(
            status.conflicted.is_empty(),
            "expected no conflicted files, got: {:?}",
            status
                .conflicted
                .iter()
                .map(|f| &f.path)
                .collect::<Vec<_>>()
        );
    }

    pub(crate) fn assert_branch_exists(&self, name: &str) {
        let repo = self.repo();
        assert!(
            repo.find_branch(name, git2::BranchType::Local).is_ok(),
            "expected local branch '{name}' to exist"
        );
    }

    pub(crate) fn assert_branch_not_exists(&self, name: &str) {
        let repo = self.repo();
        assert!(
            repo.find_branch(name, git2::BranchType::Local).is_err(),
            "expected local branch '{name}' to NOT exist"
        );
    }

    pub(crate) fn assert_head_at(&self, branch: &str) {
        let repo = self.repo();
        let head = repo.head().expect("no HEAD");
        let shorthand = head.shorthand().unwrap_or("(detached)");
        assert_eq!(
            shorthand, branch,
            "expected HEAD at '{branch}', got '{shorthand}'"
        );
    }

    pub(crate) fn assert_tag_exists(&self, name: &str) {
        let repo = self.repo();
        let refname = format!("refs/tags/{name}");
        assert!(
            repo.find_reference(&refname).is_ok(),
            "expected tag '{name}' to exist"
        );
    }

    pub(crate) fn assert_commit_count(&self, expected: usize) {
        let repo = self.repo();
        let mut revwalk = repo.revwalk().unwrap();
        revwalk.push_head().unwrap();
        let count = revwalk.count();
        assert_eq!(count, expected, "expected {expected} commits, got {count}");
    }

    pub(crate) fn assert_head_message(&self, expected: &str) {
        let repo = self.repo();
        let head = repo.head().unwrap().peel_to_commit().unwrap();
        let msg = head.message().unwrap_or("");
        assert!(
            msg.contains(expected),
            "expected HEAD commit message to contain '{expected}', got '{msg}'"
        );
    }

    pub(crate) fn assert_head_has_file(&self, file: &str) {
        let repo = self.repo();
        let tree = repo.head().unwrap().peel_to_tree().unwrap();
        assert!(
            tree_entry::at(&tree, std::path::Path::new(file))
                .unwrap()
                .is_some(),
            "expected HEAD's tree to hold '{file}'"
        );
    }

    pub(crate) fn assert_file_content(&self, file: &str, expected: &str) {
        let content = std::fs::read_to_string(self.repo_path().join(file))
            .unwrap_or_else(|e| panic!("failed to read '{file}': {e}"));
        assert_eq!(
            content, expected,
            "expected '{file}' content to be '{expected}', got '{content}'"
        );
    }

    /// What the stash entry captured, which `assert_file_content` cannot see: the
    /// worktree after a stash holds what was left behind, not what was taken.
    pub(crate) fn assert_stash_content(&self, oid: CommitId, file: &str, expected: &str) {
        let repo = self.repo();
        let commit = repo
            .find_commit(oid.oid())
            .unwrap_or_else(|e| panic!("no stash commit '{oid}': {e}"));
        let tree = commit.tree().expect("a stash commit has a tree");
        let entry = tree_entry::at(&tree, std::path::Path::new(file))
            .unwrap()
            .unwrap_or_else(|| panic!("'{file}' is not in the stash entry"));
        let blob = entry
            .to_object(&repo)
            .ok()
            .and_then(|object| object.into_blob().ok())
            .unwrap_or_else(|| panic!("'{file}' in the stash entry is not a blob"));
        let content = String::from_utf8_lossy(blob.content());
        assert_eq!(
            content, expected,
            "expected the stash entry's '{file}' to be '{expected}', got '{content}'"
        );
    }

    pub(crate) fn assert_conflict_state(&self) {
        let repo = self.repo();
        assert!(
            repo.find_reference("MERGE_HEAD").is_ok()
                || repo.state() != git2::RepositoryState::Clean,
            "expected repo to be in conflict/merge state, but state is {:?}",
            repo.state()
        );
    }
}
