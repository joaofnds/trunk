use git2::{Repository, Signature};
use tempfile::TempDir;

use crate::state::OpenRepos;

// Temp-repo harness (mirrors operation_state.rs tests / review/src/doc.rs).
// Real git2 + tempfile, no mocks (classical TDD). The code-under-test shells
// out to `git`, so the repo config must carry a committer identity.

pub(super) fn make_repo() -> (TempDir, Repository) {
    let dir = TempDir::new().unwrap();
    let repo = Repository::init(dir.path()).unwrap();
    {
        let mut config = repo.config().unwrap();
        config.set_str("user.name", "Test").unwrap();
        config.set_str("user.email", "test@example.com").unwrap();
    }
    (dir, repo)
}

pub(super) fn sig() -> Signature<'static> {
    Signature::new("Test", "test@example.com", &git2::Time::new(0, 0)).unwrap()
}

pub(super) fn path_str(dir: &TempDir) -> String {
    dir.path().to_str().unwrap().to_string()
}

pub(super) fn state_map_for(dir: &TempDir) -> OpenRepos {
    OpenRepos::from_iter([(path_str(dir), dir.path().to_path_buf())])
}

/// Commit `file`=`content` onto `parents`, carrying the first parent's tree
/// forward so existing files persist (faithful linear history). Returns OID.
pub(super) fn commit_file(
    repo: &Repository,
    message: &str,
    parents: &[git2::Oid],
    file: &str,
    content: &[u8],
) -> git2::Oid {
    let blob_oid = repo.blob(content).unwrap();
    let base_tree = parents
        .first()
        .map(|oid| repo.find_commit(*oid).unwrap().tree().unwrap());
    let mut builder = repo.treebuilder(base_tree.as_ref()).unwrap();
    builder
        .insert(file, blob_oid, git2::FileMode::Blob.into())
        .unwrap();
    let tree = repo.find_tree(builder.write().unwrap()).unwrap();
    let parent_commits: Vec<_> = parents
        .iter()
        .map(|oid| repo.find_commit(*oid).unwrap())
        .collect();
    let parent_refs: Vec<&git2::Commit> = parent_commits.iter().collect();
    let s = sig();
    repo.commit(Some("HEAD"), &s, &s, message, &tree, &parent_refs)
        .unwrap()
}
