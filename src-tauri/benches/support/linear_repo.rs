use std::path::PathBuf;

use tempfile::TempDir;

use crate::support;

/// A repository that lasts as long as this value.
pub(crate) struct BenchRepo {
    _dir: TempDir,
    pub(crate) path: PathBuf,
}

impl BenchRepo {
    pub(crate) fn holding(dir: TempDir) -> Self {
        Self {
            path: dir.path().to_path_buf(),
            _dir: dir,
        }
    }
}

/// Create a linear repo with `n` commits on a single `refs/heads/main` branch.
///
/// Uses git2's in-memory blob + treebuilder API to avoid filesystem I/O.
/// Each commit gets its own single-file tree (not cumulative) to keep creation fast.
pub(crate) fn make_linear_repo(n: usize) -> BenchRepo {
    let (dir, repo) = support::init_repo_on_main();
    let sig = git2::Signature::now("Bench", "bench@test.com").unwrap();

    let mut parent_oid: Option<git2::Oid> = None;

    for i in 0..n {
        let blob_oid = repo.blob(format!("content-{i}").as_bytes()).unwrap();

        let mut tb = repo.treebuilder(None).unwrap();
        tb.insert(format!("file{i}.txt"), blob_oid, 0o100_644)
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
                &sig,
                &sig,
                &format!("Commit {i}"),
                &tree,
                &parent_refs,
            )
            .unwrap();
        parent_oid = Some(oid);
    }

    BenchRepo::holding(dir)
}
