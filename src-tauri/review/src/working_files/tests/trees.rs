use crate::repository_manifest::repository_manifest;
use crate::snapshot::index_holds;
use crate::test_context::TestContext;
use crate::working_files;

pub(super) fn write_tree(repo: &git2::Repository, entries: &[(&str, git2::Oid, i32)]) -> git2::Oid {
    let mut tree = repo.treebuilder(None).unwrap();
    for (name, oid, mode) in entries {
        tree.insert(name, *oid, *mode).unwrap();
    }

    tree.write().unwrap()
}

pub(super) fn captured_tree(context: &TestContext) -> git2::Oid {
    let repo = context.repo();
    let written = working_files::write_tree(&repo).unwrap();
    let before = repository_manifest(context.repo_path());

    let in_memory = working_files::in_memory(context.repo_path()).unwrap();

    assert_eq!(repository_manifest(context.repo_path()), before);
    assert!(index_holds(&repo, &in_memory, &repo.find_tree(written).unwrap(), None).unwrap());

    written
}
