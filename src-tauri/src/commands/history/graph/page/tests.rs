use tauri::Manager;
use trunk_git::types::GraphCommit;

use super::*;
use crate::commands::history::fixture::{HistoryFixture, activity};

/// The rows a page starting at `offset` holds, or those of the `loaded` prefix.
fn rows(fixture: &HistoryFixture, offset: usize, loaded: Option<usize>) -> Vec<GraphCommit> {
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
    .commits
}

#[test]
fn a_restored_prefix_is_as_deep_as_the_rows_that_were_loaded() {
    let fixture = HistoryFixture::with_rows(450);

    assert_eq!(rows(&fixture, 0, Some(400)).len(), 400);
}

#[test]
fn a_restored_prefix_is_at_least_one_page() {
    let fixture = HistoryFixture::with_rows(450);

    assert_eq!(rows(&fixture, 0, Some(0)).len(), PAGE);
}

#[test]
fn a_restored_prefix_deeper_than_the_history_stops_at_the_last_row() {
    let fixture = HistoryFixture::with_rows(450);

    assert_eq!(rows(&fixture, 0, Some(500)).len(), 450);
}

#[test]
fn a_page_near_the_end_holds_the_rows_that_are_left() {
    let fixture = HistoryFixture::with_rows(450);

    let tail = rows(&fixture, 400, None);

    assert_eq!(tail.len(), 50);
    assert_eq!(tail[49].oid, fixture.oids[449]);
}

/// Whether rows follow the first `loaded` of a history two pages long.
fn more_follow(loaded: usize) -> bool {
    let fixture = HistoryFixture::with_rows(2 * PAGE);

    tauri::async_runtime::block_on(get_commit_graph(
        activity(),
        "/repo".into(),
        0,
        Some(loaded),
        None,
        None,
        fixture.app.state(),
    ))
    .unwrap()
    .unwrap()
    .has_more
}

#[test]
fn rows_follow_a_prefix_one_short_of_the_whole_history() {
    assert!(more_follow(2 * PAGE - 1));
}

#[test]
fn nothing_follows_a_history_that_ends_with_a_whole_page() {
    assert!(!more_follow(2 * PAGE));
}

fn page_through(
    fixture: &HistoryFixture,
    offset: usize,
    through: &str,
) -> Result<Option<GraphResponse>, TrunkError> {
    tauri::async_runtime::block_on(get_commit_graph(
        activity(),
        "/repo".into(),
        offset,
        None,
        Some(through.parse().unwrap()),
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
