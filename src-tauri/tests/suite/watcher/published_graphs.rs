use std::path::Path;

use tauri::Manager;
use trunk_lib::activity::ActivityState;
use trunk_lib::headless;
use trunk_lib::state::{GraphRebuild, OpenRepo, PublishedGraphs, RefVisibilityState};

use super::watches::named;

pub(super) fn capture_graph(app: &tauri::App<headless::Runtime>, path: &Path) {
    let (cache, visibility) = (
        app.state::<PublishedGraphs>(),
        app.state::<RefVisibilityState>(),
    );
    let repo = OpenRepo::new(path.to_path_buf());
    tauri::async_runtime::block_on(
        GraphRebuild::new(
            ActivityState::default().acquire().unwrap(),
            &cache,
            &visibility,
        )
        .rebuild(named(path), move || repo.read_graph()),
    )
    .unwrap();
}

pub(super) fn graph_was_invalidated(app: &tauri::App<headless::Runtime>, path: &Path) -> bool {
    let (cache, visibility) = (
        app.state::<PublishedGraphs>(),
        app.state::<RefVisibilityState>(),
    );
    tauri::async_runtime::block_on(
        GraphRebuild::new(
            ActivityState::default().acquire().unwrap(),
            &cache,
            &visibility,
        )
        .reconcile_refs(named(path), OpenRepo::new(path.to_path_buf())),
    )
    .unwrap()
    .is_some()
}
