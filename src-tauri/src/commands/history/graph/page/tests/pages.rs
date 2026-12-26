use tauri::Manager;
use trunk_git::commit_id::CommitId;

use crate::commands::history::fixture::{HistoryFixture, activity};
use crate::commands::history::graph::GraphResponse;
use crate::commands::history::graph::page::get_commit_graph;
use crate::repo_path::fixture::REPO;

pub(super) fn page(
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
