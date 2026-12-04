//! Which worktree paths git ignores, so that build output and the like refresh nothing.

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

use git2::{ErrorCode, Index, Repository};

/// Answers whether git ignores a worktree path, keeping the index between batches,
/// because parsing it is what an answer costs. Each batch opens the repository afresh,
/// so the config and the ignore files read as they are now, and libgit2 parses the kept
/// index again only when its file changed.
#[derive(Default)]
pub struct Ignores(Option<KeptIndex>);

struct KeptIndex {
    index: Index,
    ignore_case: bool,
}

/// One batch's answers: the repository and its index as they are on disk now.
pub struct IgnoreView<'a> {
    repo: Repository,
    index: &'a Index,
}

impl Ignores {
    /// `None` when the repository at `workdir`, its configuration or its index will not
    /// read, and then the batch is taken whole.
    pub fn view(&mut self, workdir: &Path) -> Option<IgnoreView<'_>> {
        let repo = Repository::open(workdir).ok()?;
        let ignore_case = match ignore_case(&repo) {
            Ok(ignore_case) => ignore_case,
            Err(error) if error.code() == ErrorCode::NotFound => false,
            Err(_) => return None,
        };
        let reusable = self.0.take().filter(|kept| {
            kept.ignore_case == ignore_case && kept.index.path().is_some_and(Path::exists)
        });
        let mut kept = match reusable {
            Some(kept) => kept,
            None => KeptIndex {
                index: repo.index().ok()?,
                ignore_case,
            },
        };

        kept.index.read(false).ok()?;
        let kept = self.0.insert(kept);
        Some(IgnoreView {
            repo,
            index: &kept.index,
        })
    }
}

/// Whether `repo` is set to compare paths without regard to case, read from a snapshot
/// of its configuration. libgit2 1.9.7 faults reading a live configuration whose file
/// stopped parsing after it loaded; a snapshot returns the parse error.
fn ignore_case(repo: &Repository) -> Result<bool, git2::Error> {
    repo.config()?.snapshot()?.get_bool("core.ignoreCase")
}

impl IgnoreView<'_> {
    /// Whether git ignores `path`, a path under one of `roots`, the forms the worktree's
    /// own path takes.
    pub fn ignores(&self, path: &Path, roots: &[PathBuf]) -> bool {
        let Some(relative) = roots.iter().find_map(|root| path.strip_prefix(root).ok()) else {
            return false;
        };
        if is_never_ignored(relative)
            || self.tracks(relative)
            || self.tracks_something_under(relative)
            || self.is_inside_a_submodule(relative)
        {
            return false;
        }

        self.repo.is_path_ignored(relative).unwrap_or(false)
    }

    /// Whether the index holds `relative`, at any stage, a conflict's included.
    fn tracks(&self, relative: &Path) -> bool {
        (0..=3).any(|stage| self.index.get_path(relative, stage).is_some())
    }

    /// Whether `relative` is a directory the index holds a file under. Any answer but
    /// "nothing found" counts as yes, so a failed look refreshes rather than misses.
    fn tracks_something_under(&self, relative: &Path) -> bool {
        let mut prefix = relative.as_os_str().to_os_string();
        prefix.push("/");

        !matches!(
            self.index.find_prefix(prefix),
            Err(error) if error.code() == ErrorCode::NotFound
        )
    }

    /// Whether a directory above `relative` is a submodule, whose files the index keeps
    /// as one entry.
    fn is_inside_a_submodule(&self, relative: &Path) -> bool {
        const GITLINK: u32 = 0o160_000;

        relative
            .ancestors()
            .skip(1)
            .take_while(|parent| !parent.as_os_str().is_empty())
            .any(|parent| {
                (0..=3).any(|stage| {
                    self.index
                        .get_path(parent, stage)
                        .is_some_and(|entry| entry.mode == GITLINK)
                })
            })
    }
}

/// The worktree's root, its ignore files, its git directory, and any path that is not
/// plain names, which always count.
fn is_never_ignored(relative: &Path) -> bool {
    relative.as_os_str().is_empty()
        || relative.file_name() == Some(OsStr::new(".gitignore"))
        || relative.starts_with(".git")
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use git2::{IndexEntry, IndexTime, Oid};
    use tempfile::TempDir;

    use super::Ignores;
    use crate::fixture::{commit_files, fixture};

    /// A repository ignoring `target/` and `*.log`, with `kept.log` tracked anyway.
    fn ignoring_build_output() -> TempDir {
        let (dir, repo) = fixture();
        commit_files(
            &repo,
            &[
                (".gitignore", Some("target/\n*.log\n")),
                ("kept.log", Some("tracked\n")),
            ],
            "first",
        );

        dir
    }

    /// Whether the repository at `dir` ignores `relative`.
    fn ignores(dir: &TempDir, relative: &str) -> bool {
        let root = dir.path().canonicalize().unwrap();
        let mut answers = Ignores::default();
        let view = answers.view(&root).unwrap();

        view.ignores(&root.join(relative), std::slice::from_ref(&root))
    }

    #[test]
    fn a_file_under_an_ignored_directory_is_ignored() {
        let dir = ignoring_build_output();

        assert!(ignores(&dir, "target/debug/app"));
    }

    #[test]
    fn a_file_matching_an_ignored_pattern_is_ignored() {
        let dir = ignoring_build_output();

        assert!(ignores(&dir, "trace.log"));
    }

    #[test]
    fn a_file_no_rule_matches_is_not_ignored() {
        let dir = ignoring_build_output();

        assert!(!ignores(&dir, "src/main.rs"));
    }

    #[test]
    fn a_tracked_file_an_ignore_rule_matches_is_not_ignored() {
        let dir = ignoring_build_output();

        assert!(!ignores(&dir, "kept.log"));
    }

    #[test]
    fn a_directory_holding_a_tracked_file_is_not_ignored() {
        let (dir, repo) = fixture();
        fs::create_dir(dir.path().join("vendor")).unwrap();
        commit_files(
            &repo,
            &[
                (".gitignore", Some("vendor\n")),
                ("vendor/lib.rs", Some("x\n")),
            ],
            "first",
        );

        assert!(!ignores(&dir, "vendor"));
    }

    #[test]
    fn a_path_inside_a_submodule_is_not_ignored() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[(".gitignore", Some("deps/\n"))], "first");
        let mut index = repo.index().unwrap();
        index
            .add(&IndexEntry {
                ctime: IndexTime::new(0, 0),
                mtime: IndexTime::new(0, 0),
                dev: 0,
                ino: 0,
                mode: 0o160_000,
                uid: 0,
                gid: 0,
                file_size: 0,
                id: Oid::from_str("0123456789012345678901234567890123456789").unwrap(),
                flags: 0,
                flags_extended: 0,
                path: b"deps/lib".to_vec(),
            })
            .unwrap();
        index.write().unwrap();

        assert!(!ignores(&dir, "deps/lib/src/a.rs"));
    }

    #[test]
    fn an_ignore_file_its_own_rules_match_is_not_ignored() {
        let (dir, _repo) = fixture();
        fs::write(dir.path().join(".gitignore"), "*\n").unwrap();

        assert!(!ignores(&dir, ".gitignore"));
    }

    #[test]
    fn a_path_outside_the_worktree_is_not_ignored() {
        let dir = ignoring_build_output();
        let root = dir.path().canonicalize().unwrap();
        let mut answers = Ignores::default();
        let view = answers.view(&root).unwrap();

        let ignored = view.ignores(Path::new("/elsewhere/target/x"), &[root]);

        assert!(!ignored);
    }

    #[test]
    fn a_path_under_the_roots_other_form_is_answered() {
        let dir = ignoring_build_output();
        let root = dir.path().canonicalize().unwrap();
        let other_form = PathBuf::from("/other/form/of/the/root");
        let mut answers = Ignores::default();
        let view = answers.view(&root).unwrap();

        let ignored = view.ignores(&other_form.join("target/x"), &[root, other_form.clone()]);

        assert!(ignored);
    }

    #[test]
    fn a_rule_added_after_the_first_batch_holds_in_the_next() {
        let dir = ignoring_build_output();
        let root = dir.path().canonicalize().unwrap();
        let mut answers = Ignores::default();
        drop(answers.view(&root));
        fs::write(root.join(".gitignore"), "target/\n*.log\n*.tmp\n").unwrap();

        let ignored = answers
            .view(&root)
            .unwrap()
            .ignores(&root.join("swap.tmp"), std::slice::from_ref(&root));

        assert!(ignored);
    }

    #[test]
    fn a_file_tracked_after_the_first_batch_is_not_ignored_in_the_next() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[(".gitignore", Some("*.log\n"))], "first");
        let root = dir.path().canonicalize().unwrap();
        let mut answers = Ignores::default();
        drop(answers.view(&root));
        commit_files(&repo, &[("now.log", Some("tracked\n"))], "track it");

        let ignored = answers
            .view(&root)
            .unwrap()
            .ignores(&root.join("now.log"), std::slice::from_ref(&root));

        assert!(!ignored);
    }

    #[test]
    fn nothing_is_ignored_where_no_repository_reads() {
        let dir = TempDir::new().unwrap();

        assert!(Ignores::default().view(dir.path()).is_none());
    }

    #[test]
    fn a_repository_that_never_sets_ignore_case_still_ignores() {
        let dir = ignoring_build_output();
        let repo = git2::Repository::open(dir.path()).unwrap();
        repo.config().unwrap().remove("core.ignoreCase").unwrap();

        assert!(ignores(&dir, "trace.log"));
    }

    #[test]
    fn nothing_is_ignored_where_ignore_case_is_set_to_no_boolean() {
        let (dir, repo) = fixture();
        repo.config()
            .unwrap()
            .set_str("core.ignoreCase", "maybe")
            .unwrap();

        assert!(Ignores::default().view(dir.path()).is_none());
    }

    #[test]
    fn turning_on_ignore_case_after_the_first_batch_holds_in_the_next() {
        let (dir, repo) = fixture();
        repo.config()
            .unwrap()
            .set_bool("core.ignoreCase", false)
            .unwrap();
        fs::create_dir(dir.path().join("Target")).unwrap();
        commit_files(
            &repo,
            &[
                (".gitignore", Some("target/\n")),
                ("Target/kept.txt", Some("tracked\n")),
            ],
            "first",
        );
        let root = dir.path().canonicalize().unwrap();
        let mut answers = Ignores::default();
        drop(answers.view(&root));
        repo.config()
            .unwrap()
            .set_bool("core.ignoreCase", true)
            .unwrap();

        let ignored = answers
            .view(&root)
            .unwrap()
            .ignores(&root.join("target/kept.txt"), std::slice::from_ref(&root));

        assert!(!ignored);
    }
}
