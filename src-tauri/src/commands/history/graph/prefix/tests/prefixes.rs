use tauri::Manager;

use crate::commands::history::fixture::{HistoryFixture, activity};
use crate::commands::history::graph::GraphResponse;
use crate::commands::history::graph::prefix::get_graph_prefix;
use crate::repo_path::fixture::REPO;

pub(super) fn prefix(rows: usize, loaded: usize) -> GraphResponse {
    let fixture = HistoryFixture::with_rows(rows);

    tauri::async_runtime::block_on(get_graph_prefix(
        activity(),
        REPO.clone(),
        loaded,
        fixture.app.state(),
    ))
    .unwrap()
}
