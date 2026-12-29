use git2::Repository;
use tempfile::TempDir;

use crate::test_repo::RepositoryBuilder;
use crate::tracked_files::TrackedFile;

pub(super) fn repo_tracking(files: &[(&str, &str)]) -> (TempDir, Repository) {
    let mut builder = RepositoryBuilder::new();
    for (path, content) in files {
        builder.with_file(path, content);
    }
    let dir: TempDir = builder.with_commit("initial").build();
    let repo = Repository::open(dir.path()).unwrap();

    (dir, repo)
}

pub(super) fn paths(files: &[TrackedFile]) -> Vec<&str> {
    files.iter().map(|f| f.path.text.as_str()).collect()
}
