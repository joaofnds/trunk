use crate::repo_path::RepoPath;
use crate::state::RefVisibilityState;
use crate::state::fixture::{activity, author, cache_of, capture_repository};
use crate::state::open_repos::OpenRepo;
use crate::state::rebuild::GraphRebuild;

pub(super) fn history_expands_after_boundary_removal(metadata: &str) {
    let (directory, repo) = capture_repository();
    let path = RepoPath::from(directory.path().to_str().unwrap());
    commit_behind_a_boundary(&repo, metadata);
    let boundary = repo.path().join(metadata);
    let cache = cache_of(git2::Repository::open(directory.path()).unwrap(), &path);
    assert_eq!(cache.snapshot(&path).unwrap().oids().len(), 1);
    std::fs::remove_file(boundary).unwrap();
    cache.invalidate(&path);
    let session = cache.session(&path).unwrap();

    let refreshed = tauri::async_runtime::block_on(
        GraphRebuild::new(activity(), &cache, &RefVisibilityState::default())
            .refresh_worktree_in_session(session, OpenRepo::new(directory.path().to_owned())),
    )
    .unwrap();

    assert_eq!(
        refreshed.oids().len(),
        2,
        "removing a boundary must expose the ancestor"
    );
}

fn commit_behind_a_boundary(repo: &git2::Repository, metadata: &str) {
    let parent = repo.head().unwrap().peel_to_commit().unwrap();
    let author = author(2_000);
    let tree = parent.tree().unwrap();
    let tip = repo
        .commit(Some("HEAD"), &author, &author, "tip", &tree, &[&parent])
        .unwrap();

    let boundary = repo.path().join(metadata);
    std::fs::create_dir_all(boundary.parent().unwrap()).unwrap();
    std::fs::write(boundary, format!("{tip}\n")).unwrap();
}
