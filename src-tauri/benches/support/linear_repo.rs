use tempfile::TempDir;

use crate::support;

pub(crate) fn make_linear_repo(commits: usize) -> TempDir {
    let (dir, repo) = support::init_repo_on_main();
    let signature = git2::Signature::now("Bench", "bench@test.com").unwrap();

    let mut parent_oid: Option<git2::Oid> = None;

    for index in 0..commits {
        let blob_oid = repo.blob(format!("content-{index}").as_bytes()).unwrap();

        let mut tb = repo.treebuilder(None).unwrap();
        tb.insert(format!("file{index}.txt"), blob_oid, 0o100_644)
            .unwrap();
        let tree_oid = tb.write().unwrap();
        let tree = repo.find_tree(tree_oid).unwrap();

        let parents: Vec<git2::Commit> = parent_oid
            .map(|oid| repo.find_commit(oid).unwrap())
            .into_iter()
            .collect();
        let parent_refs: Vec<&git2::Commit> = parents.iter().collect();

        let oid = repo
            .commit(
                Some("refs/heads/main"),
                &signature,
                &signature,
                &format!("Commit {index}"),
                &tree,
                &parent_refs,
            )
            .unwrap();
        parent_oid = Some(oid);
    }

    dir
}
