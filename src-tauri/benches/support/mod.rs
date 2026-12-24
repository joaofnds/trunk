#![allow(
    clippy::mod_module_files,
    reason = "cargo runs benches/support.rs as a benchmark of its own, and a benchmark that is a folder names this file by path, where the lint is silent"
)]

use criterion::Criterion;
use std::path::PathBuf;
use std::sync::OnceLock;

static ROOT: OnceLock<PathBuf> = OnceLock::new();

/// Runs `benches` with one folder around every repository they make, and removes
/// it after them, since a repository kept in a static is never dropped.
pub(crate) fn run(benches: fn()) {
    let root = tempfile::tempdir().unwrap();
    ROOT.set(root.path().to_owned()).unwrap();

    benches();

    Criterion::default().configure_from_args().final_summary();
}

pub(crate) fn init_repo_on_main() -> (tempfile::TempDir, git2::Repository) {
    let root = ROOT.get().expect("run made the folder before any bench");
    let dir = tempfile::tempdir_in(root).unwrap();
    let mut options = git2::RepositoryInitOptions::new();
    options.initial_head("main");
    let repo = git2::Repository::init_opts(dir.path(), &options).unwrap();
    (dir, repo)
}
