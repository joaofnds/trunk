use std::path::Path;

use super::super::fixture::{HistoryFixture, activity, cache};
use super::*;
use crate::state::{GraphCache, GraphRebuild, RefVisibilityState};
use tauri::Manager;

#[test]
fn graph_commands_preserve_loaded_depth_and_page_the_tail() {
    let fixture = HistoryFixture::with_rows(450);
    let request = |offset, loaded| {
        tauri::async_runtime::block_on(get_commit_graph(
            activity(),
            "/repo".into(),
            offset,
            loaded,
            None,
            None,
            fixture.app.state(),
        ))
        .unwrap()
        .unwrap()
    };

    assert_eq!(request(0, Some(400)).commits.len(), 400);
    assert_eq!(request(0, Some(0)).commits.len(), 200);
    let tail = request(400, None);
    assert_eq!(tail.commits.len(), 50);
    assert_eq!(tail.commits[49].oid, fixture.oids[449]);
    assert_eq!(request(0, Some(500)).commits.len(), 450);
    let root = &fixture.oids[449];
    let results = tauri::async_runtime::block_on(super::super::search::search_commits(
        activity(),
        "/repo".into(),
        root.clone(),
        tail.revision,
        fixture.app.state(),
    ))
    .unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(&results[0].oid, root);
}

fn page_through(
    fixture: &HistoryFixture,
    offset: usize,
    through: &str,
) -> Result<Option<GraphResponse>, String> {
    tauri::async_runtime::block_on(get_commit_graph(
        activity(),
        "/repo".into(),
        offset,
        None,
        Some(through.into()),
        None,
        fixture.app.state(),
    ))
}

#[test]
fn a_page_through_a_deep_commit_runs_a_page_past_it() {
    let fixture = HistoryFixture::with_rows(1000);

    let page = page_through(&fixture, 200, &fixture.oids[700])
        .unwrap()
        .unwrap();

    assert_eq!(page.commits.len(), 700);
    assert_eq!(page.commits[0].oid, fixture.oids[200]);
    assert_eq!(page.commits[699].oid, fixture.oids[899]);
}

#[test]
fn a_page_through_a_commit_near_the_end_stops_at_the_last_row() {
    let fixture = HistoryFixture::with_rows(1000);

    let page = page_through(&fixture, 200, &fixture.oids[950])
        .unwrap()
        .unwrap();

    assert_eq!(page.commits.len(), 800);
    assert_eq!(page.commits[799].oid, fixture.oids[999]);
}

#[test]
fn a_page_through_a_commit_already_loaded_is_one_page() {
    let fixture = HistoryFixture::with_rows(1000);

    let page = page_through(&fixture, 400, &fixture.oids[100])
        .unwrap()
        .unwrap();

    assert_eq!(page.commits.len(), PAGE);
    assert_eq!(page.commits[0].oid, fixture.oids[400]);
}

#[test]
fn a_page_through_a_malformed_oid_is_refused() {
    let fixture = HistoryFixture::with_rows(10);

    let error = page_through(&fixture, 0, "not an oid").unwrap_err();

    assert!(error.contains("invalid_oid"), "{error}");
}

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

/// A repository of two commits whose graph is published.
struct PublishedRepository {
    directory: tempfile::TempDir,
    root: String,
    path: String,
    cache: CommitCache,
    visibility: RefVisibilityState,
    session: u64,
}

impl PublishedRepository {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let mut repo = git2::Repository::init(directory.path()).unwrap();
        let root = commit_twice(&repo);
        let path = directory.path().to_str().unwrap().to_owned();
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

    fn refresh(&self, shown: Option<u64>) -> Option<GraphResponse> {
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

    let refreshed = repository.refresh(None).unwrap();

    assert_eq!(refreshed.commits.len(), 2);
    assert_eq!(refreshed.commits[1].summary, "root");
}

#[test]
fn a_refresh_that_changes_no_row_sends_none_to_a_caller_showing_them() {
    let repository = PublishedRepository::new();
    repository.save_a_file();
    let shown = repository.refresh(None).unwrap();
    repository.save_a_file();

    let refreshed = repository.refresh(Some(shown.revision));

    assert!(refreshed.is_none());
}

#[test]
fn a_refresh_sends_the_rows_to_a_caller_showing_an_older_graph() {
    let repository = PublishedRepository::new();
    let shown = repository.refresh(None).unwrap();
    repository.save_a_file();

    let refreshed = repository.refresh(Some(shown.revision)).unwrap();

    assert!(refreshed.revision > shown.revision);
    assert_eq!(refreshed.commits.len(), 2);
}

#[test]
fn a_maximum_offset_returns_no_graph_rows() {
    let cache = cache();
    let graph = cache.snapshot("/repo").unwrap();
    let page = GraphResponse::cached(
        &graph,
        usize::MAX,
        PAGE,
        GraphVersion {
            revision: 1,
            checked: true,
        },
    );

    assert!(page.commits.is_empty());
}

#[test]
fn a_page_reports_the_publication_it_was_read_from() {
    let cache = cache();
    let graph = cache.snapshot("/repo").unwrap();
    let version = GraphVersion {
        revision: 3,
        checked: false,
    };

    let page = GraphResponse::cached(&graph, 0, PAGE, version);

    assert_eq!(
        (page.revision, page.checked),
        (version.revision, version.checked)
    );
}
