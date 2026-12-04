//! What a path under a repository's git directories is to a view of the repository.

use std::io;
use std::path::{Path, PathBuf};

use git2::Repository;

/// What a changed path is to a view of the worktree it was watched for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathKind {
    /// Git's own record keeping, which changes nothing a view shows.
    Bookkeeping,
    /// The refs every worktree shares: the branches, the tags and the remote branches.
    Refs,
    /// The worktree's index, which changes which files are staged and nothing else.
    Index,
    /// The worktree's git state: HEAD, the config, an operation in progress, and the
    /// stash. The stash counts here rather than among the refs because it must show
    /// while a remote operation that holds the refs back is blocked, such as a fetch
    /// waiting on authentication.
    GitState,
    /// The worktree's files, outside both git directories.
    Worktree,
}

/// The repository's private git directory, and the common one a linked worktree shares
/// with the repository it was added to. They are the same for a repository's main
/// worktree.
#[derive(Clone, Debug)]
pub struct GitDirs {
    private: PathBuf,
    common: PathBuf,
}

impl GitDirs {
    /// `repo`'s git directories, by the paths they resolve to.
    ///
    /// # Errors
    ///
    /// Returns the system's error when either directory no longer resolves.
    pub fn of(repo: &Repository) -> io::Result<Self> {
        Ok(Self {
            private: repo.path().canonicalize()?,
            common: repo.commondir().canonicalize()?,
        })
    }

    /// The directory holding this worktree's HEAD and index.
    #[must_use]
    pub fn private(&self) -> &Path {
        &self.private
    }

    /// The directory holding the objects and refs every worktree shares.
    #[must_use]
    pub fn common(&self) -> &Path {
        &self.common
    }

    /// What `path`, a path the file system reported, is to a view of this worktree.
    #[must_use]
    pub fn classify(&self, path: &Path) -> PathKind {
        if self.private != self.common
            && !path.starts_with(&self.private)
            && let Ok(relative) = path.strip_prefix(&self.common)
            && is_the_main_worktrees_own(relative)
        {
            return PathKind::Bookkeeping;
        }

        let Ok(relative) = path
            .strip_prefix(&self.private)
            .or_else(|_| path.strip_prefix(&self.common))
        else {
            return PathKind::Worktree;
        };

        if is_the_stash(relative) {
            PathKind::GitState
        } else if is_bookkeeping(relative) {
            PathKind::Bookkeeping
        } else if relative.starts_with("refs") || relative == Path::new("packed-refs") {
            PathKind::Refs
        } else if relative == Path::new("index") {
            PathKind::Index
        } else {
            PathKind::GitState
        }
    }
}

/// Files under the common git directory that describe the main worktree alone, which a
/// linked worktree keeps its own copies of in its private directory.
fn is_the_main_worktrees_own(relative: &Path) -> bool {
    const FILES: [&str; 13] = [
        "HEAD",
        "index",
        "MERGE_HEAD",
        "MERGE_MSG",
        "MERGE_MODE",
        "AUTO_MERGE",
        "COMMIT_EDITMSG",
        "REBASE_HEAD",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "BISECT_LOG",
        "BISECT_START",
        "SQUASH_MSG",
    ];
    const DIRECTORIES: [&str; 6] = [
        "rebase-merge",
        "rebase-apply",
        "sequencer",
        "refs/bisect",
        "refs/worktree",
        "refs/rewritten",
    ];

    FILES.iter().any(|file| relative == Path::new(file))
        || DIRECTORIES
            .iter()
            .any(|directory| relative.starts_with(directory))
}

/// The stash's ref and its log, whose entries are the stash.
fn is_the_stash(relative: &Path) -> bool {
    relative == Path::new("refs/stash") || relative == Path::new("logs/refs/stash")
}

/// Git's record keeping under a git directory, another worktree's private files among it.
fn is_bookkeeping(relative: &Path) -> bool {
    const BOOKKEEPING: [&str; 5] = ["FETCH_HEAD", "ORIG_HEAD", "objects", "logs", "worktrees"];

    BOOKKEEPING.iter().any(|kept| relative.starts_with(kept))
        || relative
            .extension()
            .is_some_and(|extension| extension == "lock")
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use tempfile::TempDir;

    use super::{GitDirs, PathKind};
    use trunk_git::test_repo::{commit_files, fixture};

    /// What `relative`, under the main worktree's git directory, is to a view of it.
    fn kind_in_git_dir(relative: &str) -> PathKind {
        let (_dir, repo) = fixture();
        let dirs = GitDirs::of(&repo).unwrap();

        dirs.classify(&repo.path().canonicalize().unwrap().join(relative))
    }

    macro_rules! in_the_git_dir {
        ($($name:ident: $relative:literal is $kind:ident,)*) => {
            $(
                #[test]
                fn $name() {
                    assert_eq!(kind_in_git_dir($relative), PathKind::$kind);
                }
            )*
        };
    }

    in_the_git_dir! {
        head_is_git_state: "HEAD" is GitState,
        the_config_is_git_state: "config" is GitState,
        a_merge_in_progress_is_git_state: "MERGE_HEAD" is GitState,
        a_rebase_in_progress_is_git_state: "rebase-merge/done" is GitState,
        the_stash_is_git_state: "refs/stash" is GitState,
        the_stash_log_is_git_state: "logs/refs/stash" is GitState,
        the_index_is_the_index: "index" is Index,
        a_branch_is_a_ref: "refs/heads/main" is Refs,
        a_remote_branch_is_a_ref: "refs/remotes/origin/main" is Refs,
        packed_refs_are_refs: "packed-refs" is Refs,
        an_object_is_bookkeeping: "objects/ab/cdef" is Bookkeeping,
        the_objects_directory_is_bookkeeping: "objects" is Bookkeeping,
        a_ref_log_is_bookkeeping: "logs/HEAD" is Bookkeeping,
        the_logs_directory_is_bookkeeping: "logs" is Bookkeeping,
        fetch_head_is_bookkeeping: "FETCH_HEAD" is Bookkeeping,
        orig_head_is_bookkeeping: "ORIG_HEAD" is Bookkeeping,
        the_index_lock_is_bookkeeping: "index.lock" is Bookkeeping,
        a_ref_lock_is_bookkeeping: "refs/heads/main.lock" is Bookkeeping,
        another_worktrees_files_are_bookkeeping: "worktrees/other/HEAD" is Bookkeeping,
        the_worktrees_directory_is_bookkeeping: "worktrees" is Bookkeeping,
    }

    #[test]
    fn a_file_in_the_worktree_is_the_worktree() {
        let (dir, repo) = fixture();
        let dirs = GitDirs::of(&repo).unwrap();

        let kind = dirs.classify(&dir.path().canonicalize().unwrap().join("Cargo.lock"));

        assert_eq!(kind, PathKind::Worktree);
    }

    #[test]
    fn git_directories_gone_since_the_repository_opened_say_why_they_will_not_resolve() {
        let (dir, repo) = fixture();
        std::fs::rename(dir.path().join(".git"), dir.path().join("moved.git")).unwrap();

        let dirs = GitDirs::of(&repo);

        assert!(
            matches!(&dirs, Err(error) if error.kind() == std::io::ErrorKind::NotFound),
            "{:?}",
            dirs.err()
        );
    }

    /// A worktree added beside a repository with one commit, and the repository.
    fn linked_worktree() -> (TempDir, TempDir, git2::Repository) {
        let (main, repo) = fixture();
        commit_files(&repo, &[("a.txt", Some("a\n"))]);
        let beside = TempDir::new().unwrap();
        let path = beside.path().join("linked");
        let worktree = repo.worktree("linked", &path, None).unwrap();
        let linked = git2::Repository::open_from_worktree(&worktree).unwrap();

        (main, beside, linked)
    }

    /// What `relative`, under the common git directory a linked worktree shares, is to
    /// a view of that worktree.
    fn kind_in_common_dir_of_a_linked_worktree(relative: &str) -> PathKind {
        let (_main, _beside, linked) = linked_worktree();
        let dirs = GitDirs::of(&linked).unwrap();

        dirs.classify(
            &linked
                .commondir()
                .canonicalize()
                .unwrap()
                .join(Path::new(relative)),
        )
    }

    macro_rules! in_the_common_dir_of_a_linked_worktree {
        ($($name:ident: $relative:literal is $kind:ident,)*) => {
            $(
                #[test]
                fn $name() {
                    assert_eq!(kind_in_common_dir_of_a_linked_worktree($relative), PathKind::$kind);
                }
            )*
        };
    }

    mod from_a_linked_worktree {
        use super::{GitDirs, PathKind, kind_in_common_dir_of_a_linked_worktree, linked_worktree};

        in_the_common_dir_of_a_linked_worktree! {
            the_main_worktrees_head_is_bookkeeping: "HEAD" is Bookkeeping,
            the_main_worktrees_index_is_bookkeeping: "index" is Bookkeeping,
            the_main_worktrees_merge_is_bookkeeping: "MERGE_HEAD" is Bookkeeping,
            the_main_worktrees_commit_message_is_bookkeeping: "COMMIT_EDITMSG" is Bookkeeping,
            the_main_worktrees_rebase_is_bookkeeping: "rebase-merge/done" is Bookkeeping,
            the_main_worktrees_sequencer_is_bookkeeping: "sequencer/todo" is Bookkeeping,
            the_main_worktrees_bisect_refs_are_bookkeeping: "refs/bisect/bad" is Bookkeeping,
            the_main_worktrees_bisect_ref_directory_is_bookkeeping: "refs/bisect" is Bookkeeping,
            the_main_worktrees_own_refs_are_bookkeeping: "refs/worktree/mark" is Bookkeeping,
            the_main_worktrees_rebase_labels_are_bookkeeping: "refs/rewritten/onto" is Bookkeeping,
            the_shared_config_is_git_state: "config" is GitState,
            the_shared_stash_is_git_state: "refs/stash" is GitState,
            a_shared_branch_is_a_ref: "refs/heads/main" is Refs,
            the_shared_packed_refs_are_refs: "packed-refs" is Refs,
        }

        #[test]
        fn its_own_head_is_git_state() {
            let (_main, _beside, linked) = linked_worktree();
            let dirs = GitDirs::of(&linked).unwrap();

            let kind = dirs.classify(&linked.path().canonicalize().unwrap().join("HEAD"));

            assert_eq!(kind, PathKind::GitState);
        }

        #[test]
        fn its_own_index_is_the_index() {
            let (_main, _beside, linked) = linked_worktree();
            let dirs = GitDirs::of(&linked).unwrap();

            let kind = dirs.classify(&linked.path().canonicalize().unwrap().join("index"));

            assert_eq!(kind, PathKind::Index);
        }
    }
}
