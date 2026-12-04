//! Which worktree paths git ignores, so that build output and the like refresh nothing.

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

use git2::{ErrorCode, Index, Repository};

use crate::roots::root_forms;

/// Answers whether git ignores a path of one worktree.
///
/// It keeps the index between batches, because parsing it is what an answer costs. Each
/// batch opens the repository afresh, so the config and the ignore files read as they are
/// now, and libgit2 parses the kept index again only when its file changed, the case
/// setting it was parsed under changed, or its file is gone.
pub struct Ignores {
    worktree: PathBuf,
    forms: Vec<PathBuf>,
    kept: Option<KeptIndex>,
}

struct KeptIndex {
    index: Index,
    ignore_case: bool,
}

/// One batch's answers: the repository and its index as they are on disk now.
pub struct IgnoreView<'a> {
    repo: Repository,
    index: &'a Index,
    forms: &'a [PathBuf],
}

impl Ignores {
    /// Answers for the worktree at `worktree`, about paths under any form of it a reported
    /// event may carry.
    #[must_use]
    pub fn of(worktree: &Path) -> Self {
        Self {
            worktree: worktree.to_owned(),
            forms: root_forms(worktree),
            kept: None,
        }
    }

    /// This batch's answers.
    ///
    /// # Errors
    ///
    /// Returns libgit2's error when the repository, its configuration or its index will
    /// not read. No answer is known then, so a caller takes the batch whole.
    pub fn view(&mut self) -> Result<IgnoreView<'_>, git2::Error> {
        let repo = Repository::open(&self.worktree)?;
        let ignore_case = match ignore_case(&repo) {
            Ok(ignore_case) => ignore_case,
            Err(error) if error.code() == ErrorCode::NotFound => false,
            Err(error) => return Err(error),
        };
        let reusable = self.kept.take().filter(|kept| {
            kept.ignore_case == ignore_case && kept.index.path().is_some_and(Path::exists)
        });
        let mut kept = match reusable {
            Some(kept) => kept,
            None => KeptIndex {
                index: repo.index()?,
                ignore_case,
            },
        };

        kept.index.read(false)?;
        let kept = self.kept.insert(kept);
        Ok(IgnoreView {
            repo,
            index: &kept.index,
            forms: &self.forms,
        })
    }
}

/// Whether `repo` is set to compare paths without regard to case.
fn ignore_case(repo: &Repository) -> Result<bool, git2::Error> {
    repo.config()?.get_bool("core.ignoreCase")
}

impl IgnoreView<'_> {
    /// Whether git ignores `path`. A path outside the worktree is not ignored.
    #[must_use]
    pub fn ignores(&self, path: &Path) -> bool {
        let Some(relative) = self
            .forms
            .iter()
            .find_map(|form| path.strip_prefix(form).ok())
        else {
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
    use std::path::Path;

    use git2::{ErrorClass, Oid, Repository};
    use tempfile::TempDir;

    use super::Ignores;
    use trunk_git::repository::index_entry;
    use trunk_git::test_repo::{commit_files, fixture};

    /// A repository ignoring `target/` and `*.log`, with `kept.log` tracked anyway.
    fn ignoring_build_output() -> TempDir {
        let (dir, repo) = fixture();
        commit_files(
            &repo,
            &[
                (".gitignore", Some("target/\n*.log\n")),
                ("kept.log", Some("tracked\n")),
            ],
        );

        dir
    }

    /// Answers for the worktree at `dir`, by its canonical path.
    fn answers_for(dir: &TempDir) -> Ignores {
        Ignores::of(&dir.path().canonicalize().unwrap())
    }

    /// Whether `answers` say the repository at `dir` ignores `relative`.
    fn ignored_by(answers: &mut Ignores, dir: &TempDir, relative: &str) -> bool {
        let path = dir.path().canonicalize().unwrap().join(relative);

        answers.view().is_ok_and(|view| view.ignores(&path))
    }

    /// Whether the repository at `dir`, read afresh, ignores `relative`.
    fn ignores(dir: &TempDir, relative: &str) -> bool {
        ignored_by(&mut answers_for(dir), dir, relative)
    }

    /// Answers for `dir` that have read it once, so a later answer comes from what the
    /// first one kept.
    fn watching(dir: &TempDir) -> Ignores {
        let mut answers = answers_for(dir);
        ignored_by(&mut answers, dir, "target/x");

        answers
    }

    fn set_config(dir: &TempDir, name: &str, value: &str) {
        let repo = Repository::open(dir.path()).unwrap();
        repo.config().unwrap().set_str(name, value).unwrap();
    }

    fn track(dir: &TempDir, relative: &str) {
        let repo = Repository::open(dir.path()).unwrap();
        fs::create_dir_all(dir.path().join(relative).parent().unwrap()).unwrap();
        fs::write(dir.path().join(relative), "output\n").unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(Path::new(relative)).unwrap();
        index.write().unwrap();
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
        );

        assert!(!ignores(&dir, "vendor"));
    }

    #[test]
    fn a_path_inside_a_submodule_is_not_ignored() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[(".gitignore", Some("deps/\n"))]);
        let mut index = repo.index().unwrap();
        index
            .add(&index_entry(
                b"deps/lib",
                Oid::from_str("0123456789012345678901234567890123456789").unwrap(),
                0o160_000,
            ))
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
    fn a_path_in_the_git_directory_is_not_ignored() {
        let dir = ignoring_build_output();

        assert!(!ignores(&dir, ".git/index"));
    }

    #[test]
    fn a_path_climbing_out_of_an_ignored_directory_is_not_ignored() {
        let dir = ignoring_build_output();

        assert!(!ignores(&dir, "target/../src/main.rs"));
    }

    #[test]
    fn a_path_outside_the_worktree_is_not_ignored() {
        let dir = ignoring_build_output();
        let mut answers = answers_for(&dir);
        let view = answers.view().unwrap();

        let ignored = view.ignores(Path::new("/elsewhere/target/x"));

        assert!(!ignored);
    }

    #[test]
    fn a_path_under_the_canonical_form_of_a_root_reached_through_a_symlink_is_answered() {
        let dir = ignoring_build_output();
        let beside = TempDir::new().unwrap();
        let link = beside.path().join("link");
        std::os::unix::fs::symlink(dir.path(), &link).unwrap();
        let mut answers = Ignores::of(&link);
        let view = answers.view().unwrap();

        let ignored = view.ignores(&dir.path().canonicalize().unwrap().join("target/x"));

        assert!(ignored);
    }

    #[test]
    fn a_rule_added_after_the_first_batch_holds_in_the_next() {
        let dir = ignoring_build_output();
        let mut answers = watching(&dir);

        fs::write(dir.path().join(".gitignore"), "target/\n*.log\n*.tmp\n").unwrap();

        assert!(ignored_by(&mut answers, &dir, "swap.tmp"));
    }

    #[test]
    fn a_rule_removed_after_the_first_batch_no_longer_holds_in_the_next() {
        let dir = ignoring_build_output();
        let mut answers = watching(&dir);

        fs::write(dir.path().join(".gitignore"), "*.log\n").unwrap();

        assert!(!ignored_by(&mut answers, &dir, "target/x"));
    }

    #[test]
    fn a_file_tracked_after_the_first_batch_is_not_ignored_in_the_next() {
        let dir = ignoring_build_output();
        let mut answers = watching(&dir);

        track(&dir, "target/kept");

        assert!(!ignored_by(&mut answers, &dir, "target/kept"));
    }

    #[test]
    fn a_tracked_file_is_ignored_again_once_the_index_file_is_gone() {
        let dir = ignoring_build_output();
        track(&dir, "target/kept");
        let mut answers = watching(&dir);

        fs::remove_file(dir.path().join(".git/index")).unwrap();

        assert!(ignored_by(&mut answers, &dir, "target/kept"));
    }

    #[test]
    fn an_excludes_file_named_after_the_first_batch_holds_in_the_next() {
        let dir = ignoring_build_output();
        let excludes = TempDir::new().unwrap();
        let file = |name: &str| excludes.path().join(name).to_string_lossy().into_owned();
        fs::write(excludes.path().join("ignoring"), "notes/\n").unwrap();
        fs::write(excludes.path().join("empty"), "").unwrap();
        set_config(&dir, "core.excludesFile", &file("ignoring"));
        let mut answers = watching(&dir);
        assert!(ignored_by(&mut answers, &dir, "notes/scratch.txt"));

        set_config(&dir, "core.excludesFile", &file("empty"));

        assert!(!ignored_by(&mut answers, &dir, "notes/scratch.txt"));
    }

    #[test]
    fn turning_on_ignore_case_after_the_first_batch_holds_in_the_next() {
        let dir = ignoring_build_output();
        set_config(&dir, "core.ignoreCase", "false");
        track(&dir, "target/kept");
        let mut answers = watching(&dir);
        assert!(ignored_by(&mut answers, &dir, "target/KEPT"));

        set_config(&dir, "core.ignoreCase", "true");

        assert!(!ignored_by(&mut answers, &dir, "target/KEPT"));
    }

    #[test]
    fn a_repository_that_never_sets_ignore_case_still_ignores() {
        let dir = ignoring_build_output();
        fs::write(dir.path().join(".git/config"), "[core]\n\tbare = false\n").unwrap();

        assert!(ignores(&dir, "trace.log"));
    }

    #[test]
    fn reports_the_configuration_error_where_ignore_case_is_set_to_no_boolean() {
        let dir = ignoring_build_output();
        set_config(&dir, "core.ignoreCase", "maybe");

        let error = answers_for(&dir).view().err().map(|error| error.class());

        assert_eq!(error, Some(ErrorClass::Config));
    }

    #[test]
    fn reports_the_configuration_error_batch_after_batch_while_it_will_not_parse() {
        let dir = ignoring_build_output();
        let mut answers = watching(&dir);
        fs::write(dir.path().join(".git/config"), "[core\n").unwrap();
        drop(answers.view());

        let error = answers.view().err().map(|error| error.class());

        assert_eq!(error, Some(ErrorClass::Config));
    }

    #[test]
    fn reports_the_index_error_while_the_index_will_not_read() {
        let dir = ignoring_build_output();
        let mut answers = watching(&dir);

        fs::write(
            dir.path().join(".git/index"),
            "an index file longer than its checksum that no parser accepts",
        )
        .unwrap();

        let error = answers.view().err().map(|error| error.class());

        assert_eq!(error, Some(ErrorClass::Index));
    }

    #[test]
    fn reports_the_repository_error_where_no_repository_reads() {
        let dir = TempDir::new().unwrap();

        let error = answers_for(&dir).view().err().map(|error| error.class());

        assert_eq!(error, Some(ErrorClass::Repository));
    }
}
