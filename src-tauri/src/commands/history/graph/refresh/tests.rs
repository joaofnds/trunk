use super::*;
use crate::commands::history::fixture::activity;
use crate::commands::history::graph::PAGE;
use crate::repo_path::RepoPath;
use crate::state::GraphCache;
use trunk_git::test_repo::{by, commit_files_as, delete_loose_object, head_commit};

fn commit_twice(repo: &git2::Repository) -> git2::Oid {
    commit_files_as(repo, &[], &by("Mia", 1_000), "root");
    let root = head_commit(repo);
    commit_files_as(repo, &[], &by("Mia", 1_000), "tip");

    root
}

const NOTHING_SHOWN: GraphRevision = GraphRevision::numbered(0);

struct PublishedRepository {
    directory: tempfile::TempDir,
    root: git2::Oid,
    path: RepoPath,
    cache: PublishedGraphs,
    visibility: RefVisibilityState,
}

impl PublishedRepository {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let mut repo = git2::Repository::init(directory.path()).unwrap();
        let root = commit_twice(&repo);
        let path = RepoPath::from(directory.path().to_str().unwrap());
        let cache = PublishedGraphs::new(GraphCache::default());
        let visibility = RefVisibilityState::default();
        tauri::async_runtime::block_on(
            GraphRebuild::new(activity(), &cache, &visibility).rebuild(path.clone(), move || {
                crate::state::read_graph(&mut repo, &trunk_git::graph::CommitMemo::default())
            }),
        )
        .unwrap();

        Self {
            directory,
            root,
            path,
            cache,
            visibility,
        }
    }

    fn open(&self) -> git2::Repository {
        git2::Repository::open(self.directory.path()).unwrap()
    }

    fn save_a_file(&self) {
        std::fs::write(self.directory.path().join("edited.txt"), "saved").unwrap();
        self.cache.invalidate(&self.path);
    }

    fn refresh(&self, shown: GraphRevision) -> Option<GraphResponse> {
        tauri::async_runtime::block_on(refresh_graph_in_session(
            &activity(),
            self.cache.session(&self.path).unwrap(),
            Shown {
                rows: PAGE,
                revision: shown,
            },
            OpenRepos::from_iter([(self.path.clone(), self.directory.path().to_owned())]),
            &self.cache,
            &self.visibility,
        ))
        .unwrap()
    }
}

#[test]
fn a_worktree_refresh_reuses_history_without_reading_its_objects() {
    let repository = PublishedRepository::new();
    delete_loose_object(&repository.open(), repository.root);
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
