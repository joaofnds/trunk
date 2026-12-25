use tauri::Manager;

use super::*;
use crate::commands::history::fixture::{HistoryFixture, activity};
use crate::commands::history::graph::PAGE;
use crate::repo_path::fixture::REPO;

/// The top of a history of `rows` commits, for a caller holding `loaded` of them.
fn prefix(rows: usize, loaded: usize) -> GraphResponse {
    let fixture = HistoryFixture::with_rows(rows);

    tauri::async_runtime::block_on(get_graph_prefix(
        activity(),
        REPO.clone(),
        loaded,
        fixture.app.state(),
    ))
    .unwrap()
}

#[test]
fn is_as_deep_as_the_rows_that_were_loaded() {
    assert_eq!(prefix(450, 400).commits.len(), 400);
}

#[test]
fn is_at_least_one_page() {
    assert_eq!(prefix(450, 0).commits.len(), PAGE);
}

#[test]
fn deeper_than_the_history_stops_at_the_last_row() {
    assert_eq!(prefix(450, 500).commits.len(), 450);
}

#[test]
fn one_short_of_the_whole_history_has_more_rows_below() {
    assert!(prefix(2 * PAGE, 2 * PAGE - 1).has_more);
}

#[test]
fn of_a_history_that_ends_with_a_whole_page_has_none_below() {
    assert!(!prefix(2 * PAGE, 2 * PAGE).has_more);
}
