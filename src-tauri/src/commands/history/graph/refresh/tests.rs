use std::path::Path;

use super::*;
use crate::commands::history::fixture::activity;
use crate::commands::history::graph::PAGE;
use crate::repo_path::RepoPath;
use crate::state::GraphCache;

/// Two empty commits, answering the older one's id.
fn commit_twice(repo: &git2::Repository) -> String {
    let tree_oid = repo.treebuilder(None).unwrap().write().unwrap();
    let tree = repo.find_tree(tree_oid).unwrap();
    let at = git2::Time::new(1_000, 0);
    let author = git2::Signature::new("Fixture", "fixture@example.invalid", &at).unwrap();
    let root = repo
        .commit(Some("HEAD"), &author, &author, "root", &tree, &[])
        .unwrap();
    let parent = repo.find_commit(root).unwrap();
    repo.commit(Some("HEAD"), &author, &author, "tip", &tree, &[&parent])
        .unwrap();
    root.to_string()
}

fn delete_object(work_tree: &Path, oid: &str) {
    let object = work_tree
        .join(".git/objects")
        .join(&oid[..2])
        .join(&oid[2..]);
    std::fs::remove_file(object).unwrap();
}

const NOTHING_SHOWN: u64 = 0;

/// A repository of two commits whose graph is published.
struct PublishedRepository {
    directory: tempfile::TempDir,
    root: String,
    path: RepoPath,
    cache: CommitCache,
    visibility: RefVisibilityState,
    session: u64,
}

impl PublishedRepository {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let mut repo = git2::Repository::init(directory.path()).unwrap();
        let root = commit_twice(&repo);
        let path = RepoPath::from(directory.path().to_str().unwrap());
        let cache = CommitCache::new(GraphCache::default());
        let visibility = RefVisibilityState::default();
        tauri::async_runtime::block_on(
            GraphRebuild::new(activity(), &cache, &visibility).rebuild(path.clone(), move || {
                crate::state::read_graph(&mut repo, &trunk_git::graph::CommitMemo::default())
            }),
        )
        .unwrap();
        let session = cache.capture_session(&path).unwrap();

        Self {
            directory,
            root,
            path,
            cache,
            visibility,
            session,
        }
    }

    fn save_a_file(&self) {
        std::fs::write(self.directory.path().join("edited.txt"), "saved").unwrap();
        self.cache.invalidate(&self.path);
    }

    fn refresh(&self, shown: u64) -> Option<GraphResponse> {
        tauri::async_runtime::block_on(refresh_graph_in_session(
            &activity(),
            &self.path,
            Shown {
                rows: PAGE,
                revision: shown,
            },
            OpenRepos::from_iter([(self.path.clone(), self.directory.path().to_owned())]),
            &self.cache,
            &self.visibility,
            self.session,
        ))
        .unwrap()
    }
}

#[test]
fn a_worktree_refresh_reuses_history_without_reading_its_objects() {
    let repository = PublishedRepository::new();
    delete_object(repository.directory.path(), &repository.root);
    repository.save_a_file();

    let refreshed = repository.refresh(NOTHING_SHOWN).unwrap();

    assert_eq!(refreshed.commits.len(), 2);
    assert_eq!(refreshed.commits[1].summary, "root");
}

#[test]
fn a_refresh_that_changes_no_row_sends_none_to_a_caller_showing_them() {
    let repository = PublishedRepository::new();
    repository.save_a_file();
    let shown = repository.refresh(NOTHING_SHOWN).unwrap();
    repository.save_a_file();

    let refreshed = repository.refresh(shown.revision);

    assert!(refreshed.is_none());
}

#[test]
fn a_refresh_sends_the_rows_to_a_caller_showing_an_older_graph() {
    let repository = PublishedRepository::new();
    let shown = repository.refresh(NOTHING_SHOWN).unwrap();
    repository.save_a_file();

    let refreshed = repository.refresh(shown.revision).unwrap();

    assert!(refreshed.revision > shown.revision);
    assert_eq!(refreshed.commits.len(), 2);
}
