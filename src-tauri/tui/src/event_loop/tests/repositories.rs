use tempfile::TempDir;
use trunk_git::test_repo::fixture;

use crate::app::App;
use crate::fixture::commit_files;
use crate::loader;

pub(super) fn opened() -> (TempDir, App, loader::Repo) {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a.txt", Some("a\n"))], "first");
    let (app, shown) = loader::open(dir.path()).unwrap();

    (dir, app, shown)
}
