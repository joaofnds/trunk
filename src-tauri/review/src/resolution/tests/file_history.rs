use std::fs;
use std::ops::RangeInclusive;
use std::path::Path;

use git2::Repository;
use tempfile::TempDir;
use trunk_git::commit_id::CommitId;
use trunk_git::test_repo::{commit_files, delete_loose_object, head_commit};
use trunk_git::tree_entry;

use crate::anchor::{FileLines, Side};
use crate::reviewdb::ids::ThreadId;
use crate::target::Target;
use crate::test_review::{diff_lines, lines_of};

use super::super::{OrphanReason, resolve_all};

pub(super) const FILE: &str = "src/foo.rs";

/// Three commits, of which the second adds a [`FILE`] of three lines and the third deletes it.
pub(super) struct FileHistory {
    dir: TempDir,
    pub(super) root: CommitId,
    pub(super) adding: CommitId,
    pub(super) deleting: CommitId,
}

impl FileHistory {
    pub(super) fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let repo = Repository::init(dir.path()).unwrap();
        fs::create_dir(dir.path().join("src")).unwrap();
        let commit = |files: &[(&str, Option<&str>)]| {
            commit_files(&repo, files);
            CommitId::from(head_commit(&repo))
        };

        Self {
            root: commit(&[]),
            adding: commit(&[(FILE, Some("line one\nline two\nline three\n"))]),
            deleting: commit(&[(FILE, None)]),
            dir,
        }
    }

    pub(super) fn repo(&self) -> Repository {
        Repository::open(self.dir.path()).unwrap()
    }

    pub(super) fn on_lines(&self, lines: RangeInclusive<u32>) -> Target {
        diff_lines(self.adding, lines_of(FILE, lines))
    }

    pub(super) fn why_orphaned(&self, target: Target) -> Option<OrphanReason> {
        let comment = (ThreadId::from("t1"), target);
        let [resolution] = resolve_all([comment], &self.repo()).try_into().unwrap();

        resolution.orphan_reason
    }

    /// Prunes the file or the folder at `path`, which its commit still names.
    pub(super) fn lose(&self, path: &str) {
        let repo = self.repo();
        let tree = repo.find_commit(self.adding.oid()).unwrap().tree().unwrap();
        let entry = tree_entry::at(&tree, Path::new(path)).unwrap().unwrap();
        delete_loose_object(&repo, entry.id());
    }
}

pub(super) fn on_the_old_side_in(commit: CommitId) -> Target {
    let lines = FileLines {
        side: Side::Old,
        ..lines_of(FILE, 1..=1)
    };

    diff_lines(commit, lines)
}
