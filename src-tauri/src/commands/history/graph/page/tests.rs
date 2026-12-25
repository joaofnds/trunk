use tauri::Manager;

use super::*;
use crate::commands::history::fixture::{HistoryFixture, activity};
use crate::repo_path::fixture::REPO;

#[test]
fn a_page_near_the_end_holds_the_rows_that_are_left() {
    let fixture = HistoryFixture::with_rows(450);

    let tail = page(&fixture, 400, None).unwrap();

    assert_eq!(tail.commits.len(), 50);
    assert_eq!(tail.commits[49].oid, fixture.oids[449]);
}

#[test]
fn a_page_through_a_deep_commit_runs_a_page_past_it() {
    let fixture = HistoryFixture::with_rows(1000);

    let page = page(&fixture, 200, Some(fixture.oids[700])).unwrap();

    assert_eq!(page.commits.len(), 700);
    assert_eq!(page.commits[0].oid, fixture.oids[200]);
    assert_eq!(page.commits[699].oid, fixture.oids[899]);
}

#[test]
fn a_page_through_a_commit_near_the_end_stops_at_the_last_row() {
    let fixture = HistoryFixture::with_rows(1000);

    let page = page(&fixture, 200, Some(fixture.oids[950])).unwrap();

    assert_eq!(page.commits.len(), 800);
    assert_eq!(page.commits[799].oid, fixture.oids[999]);
}

#[test]
fn a_page_through_a_commit_already_loaded_is_one_page() {
    let fixture = HistoryFixture::with_rows(1000);

    let page = page(&fixture, 400, Some(fixture.oids[100])).unwrap();

    assert_eq!(page.commits.len(), PAGE);
    assert_eq!(page.commits[0].oid, fixture.oids[400]);
}

/// The page at `offset`, extended to `through` where one is given.
fn page(
    fixture: &HistoryFixture,
    offset: usize,
    through: Option<CommitId>,
) -> Option<GraphResponse> {
    tauri::async_runtime::block_on(get_commit_graph(
        activity(),
        REPO.clone(),
        offset,
        through,
        None,
        fixture.app.state(),
    ))
    .unwrap()
}
