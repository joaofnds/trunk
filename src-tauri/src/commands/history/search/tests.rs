use tauri::Manager;

use super::*;
use crate::commands::history::fixture::{HistoryFixture, activity};
use crate::repo_path::fixture::REPO;

#[test]
fn finds_a_commit_below_the_rows_a_page_shows() {
    let fixture = HistoryFixture::with_rows(450);
    let root = fixture.oids[449];
    let revision = fixture
        .app
        .state::<CommitCache>()
        .read_versioned(&REPO, None, |_, version| version.revision)
        .unwrap();

    let results = tauri::async_runtime::block_on(search_commits(
        activity(),
        REPO.clone(),
        root.to_string(),
        revision,
        fixture.app.state(),
    ))
    .unwrap();

    let found: Vec<_> = results.iter().map(|result| result.oid).collect();
    assert_eq!(found, [root]);
}
