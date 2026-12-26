use git2::FileMode;

use crate::test_repo::{TestRepository, by, commit_tree};

/// `main`, the branch HEAD is on, records a submodule at `module`, where `vendored` has
/// files.
pub(crate) fn submodule_with_files_in_its_place_on_vendored() -> TestRepository {
    let repository = TestRepository::builder()
        .with_file("file.txt", "base")
        .with_commit("base")
        .with_branch("vendored")
        .checkout("vendored")
        .with_file("module/inner.txt", "vendored")
        .with_commit("vendored")
        .checkout("main")
        .build();
    repository.commit_submodule("module");

    repository
}

/// `main`, the branch HEAD is on, has files in `module`, where `linked` records a submodule.
pub(crate) fn files_with_a_submodule_in_their_place_on_linked() -> TestRepository {
    let repository = TestRepository::builder()
        .with_file("module/inner.txt", "vendored")
        .with_commit("base")
        .build();
    let main = repository.id_of("main").oid();
    let repo = repository.repo();
    let mut tree = repo.treebuilder(None).unwrap();
    tree.insert("module", main, FileMode::Commit.into())
        .unwrap();
    let tree = tree.write().unwrap();
    let linked = commit_tree(&repo, tree, &[main], &by("Mia", 100), "linked");
    repo.reference("refs/heads/linked", linked, false, "commit")
        .unwrap();

    repository
}
