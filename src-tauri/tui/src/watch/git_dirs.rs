//! Which paths inside the git directories change what the app shows.

use std::io;
use std::path::{Path, PathBuf};

use git2::Repository;

/// What a changed path is to the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathKind {
    /// Git's own record keeping, which changes nothing the app shows.
    Bookkeeping,
    /// The worktree's index, which changes the staged and unstaged files alone.
    Index,
    /// Anything that can change what the app shows.
    Content,
}

/// The repository's private git directory, and the common one a linked worktree shares
/// with the repository it was added to. They are the same for a repository's main
/// worktree.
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
    pub fn private(&self) -> &Path {
        &self.private
    }

    /// The directory holding the objects and refs every worktree shares.
    pub fn common(&self) -> &Path {
        &self.common
    }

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
            return PathKind::Content;
        };

        if is_bookkeeping(relative) {
            PathKind::Bookkeeping
        } else if relative == Path::new("index") {
            PathKind::Index
        } else {
            PathKind::Content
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

/// Git's record keeping under a git directory. The stash is the exception among the
/// logs, since its entries are the stash's log.
fn is_bookkeeping(relative: &Path) -> bool {
    const STASH: [&str; 2] = ["refs/stash", "logs/refs/stash"];
    const BOOKKEEPING: [&str; 5] = ["FETCH_HEAD", "ORIG_HEAD", "objects", "logs", "worktrees"];

    if STASH.iter().any(|stash| relative == Path::new(stash)) {
        return false;
    }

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
    use crate::fixture::{commit_files, fixture};

    /// What `relative`, under the main worktree's git directory, is to the app.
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
        head_is_content: "HEAD" is Content,
        the_index_is_the_index: "index" is Index,
        a_branch_is_content: "refs/heads/main" is Content,
        a_remote_branch_is_content: "refs/remotes/origin/main" is Content,
        packed_refs_are_content: "packed-refs" is Content,
        the_config_is_content: "config" is Content,
        a_merge_in_progress_is_content: "MERGE_HEAD" is Content,
        the_stash_is_content: "refs/stash" is Content,
        the_stash_log_is_content: "logs/refs/stash" is Content,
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

    #[test]
    fn a_file_in_the_worktree_is_content() {
        let (dir, repo) = fixture();
        let dirs = GitDirs::of(&repo).unwrap();

        let kind = dirs.classify(&dir.path().canonicalize().unwrap().join("Cargo.lock"));

        assert_eq!(kind, PathKind::Content);
    }

    /// A worktree added beside a repository with one commit, and the repository.
    fn linked_worktree() -> (TempDir, TempDir, git2::Repository) {
        let (main, repo) = fixture();
        commit_files(&repo, &[("a.txt", Some("a\n"))], "first");
        let beside = TempDir::new().unwrap();
        let path = beside.path().join("linked");
        let worktree = repo.worktree("linked", &path, None).unwrap();
        let linked = git2::Repository::open_from_worktree(&worktree).unwrap();

        (main, beside, linked)
    }

    /// What `relative`, under the common git directory a linked worktree shares, is to
    /// that worktree.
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
        use super::{PathKind, kind_in_common_dir_of_a_linked_worktree};

        in_the_common_dir_of_a_linked_worktree! {
            the_main_worktrees_head_is_bookkeeping: "HEAD" is Bookkeeping,
            the_main_worktrees_index_is_bookkeeping: "index" is Bookkeeping,
            the_main_worktrees_merge_is_bookkeeping: "MERGE_HEAD" is Bookkeeping,
            the_main_worktrees_rebase_is_bookkeeping: "rebase-merge/done" is Bookkeeping,
            the_main_worktrees_sequencer_is_bookkeeping: "sequencer/todo" is Bookkeeping,
            the_main_worktrees_bisect_refs_are_bookkeeping: "refs/bisect/bad" is Bookkeeping,
            a_shared_branch_is_content: "refs/heads/main" is Content,
            the_shared_packed_refs_are_content: "packed-refs" is Content,
        }

        #[test]
        fn its_own_head_is_content() {
            let (_main, _beside, linked) = super::linked_worktree();
            let dirs = super::GitDirs::of(&linked).unwrap();

            let kind = dirs.classify(&linked.path().canonicalize().unwrap().join("HEAD"));

            assert_eq!(kind, PathKind::Content);
        }

        #[test]
        fn its_own_index_is_the_index() {
            let (_main, _beside, linked) = super::linked_worktree();
            let dirs = super::GitDirs::of(&linked).unwrap();

            let kind = dirs.classify(&linked.path().canonicalize().unwrap().join("index"));

            assert_eq!(kind, PathKind::Index);
        }
    }
}
