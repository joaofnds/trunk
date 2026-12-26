use std::path::{Path, PathBuf};

use git2::Repository;
use trunk_git::test_repo::head_commit;

pub(super) fn make_shallow_at_head(workdir: &Path) -> PathBuf {
    let repo = Repository::open(workdir).unwrap();
    let head = head_commit(&repo);
    let shallow = repo.path().join("shallow");
    std::fs::write(&shallow, format!("{head}\n")).unwrap();

    shallow
}
