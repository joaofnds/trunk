use std::fs;
use std::path::Path;

use git2::Repository;
use tempfile::TempDir;
use trunk_git::test_repo::{commit_files, fixture};

use crate::ignores::Ignores;

pub(super) fn ignoring_build_output() -> TempDir {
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

pub(super) fn answers_for(dir: &TempDir) -> Ignores {
    Ignores::of(&dir.path().canonicalize().unwrap())
}

pub(super) fn ignored_by(answers: &mut Ignores, relative: &str) -> bool {
    answers
        .view()
        .is_ok_and(|mut view| view.ignores(Path::new(relative)))
}

pub(super) fn ignores(dir: &TempDir, relative: &str) -> bool {
    ignored_by(&mut answers_for(dir), relative)
}

/// Answers for `dir` that have read it once, so a later answer comes from what the
/// first one kept.
pub(super) fn watching(dir: &TempDir) -> Ignores {
    let mut answers = answers_for(dir);
    ignored_by(&mut answers, "target/x");

    answers
}

pub(super) fn set_config(dir: &TempDir, name: &str, value: &str) {
    let repo = Repository::open(dir.path()).unwrap();
    repo.config().unwrap().set_str(name, value).unwrap();
}

pub(super) fn track(dir: &TempDir, relative: &str) {
    let repo = Repository::open(dir.path()).unwrap();
    fs::create_dir_all(dir.path().join(relative).parent().unwrap()).unwrap();
    fs::write(dir.path().join(relative), "output\n").unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new(relative)).unwrap();
    index.write().unwrap();
}
