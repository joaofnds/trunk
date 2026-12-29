use trunk_git::tree_entry;

pub(super) fn tree_contains(repo: &git2::Repository, oid: git2::Oid, path: &str) -> bool {
    let commit = repo.find_commit(oid).unwrap();
    let tree = commit.tree().unwrap();

    tree_entry::at(&tree, std::path::Path::new(path))
        .unwrap()
        .is_some()
}

pub(super) fn blob_at(repo: &git2::Repository, commit_oid: git2::Oid, path: &str) -> Vec<u8> {
    let tree = repo.find_commit(commit_oid).unwrap().tree().unwrap();
    let entry = tree_entry::at(&tree, std::path::Path::new(path))
        .unwrap()
        .unwrap();

    repo.find_blob(entry.id()).unwrap().content().to_vec()
}
