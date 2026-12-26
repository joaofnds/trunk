use tauri::Manager;
use tauri::test::{MockRuntime, mock_app};
use trunk_git::error::{Code, TrunkError};

use crate::repo_path::fixture::REPO;
use crate::state::{PublishedGraphs, ReconciledGraph, RepoSession};

pub(super) fn with_an_open_repository() -> (tauri::App<MockRuntime>, RepoSession<'static>) {
    let app = mock_app();
    let cache = PublishedGraphs::new(crate::state::GraphCache::default());
    cache.open_session(&REPO);
    let session = cache.session(&REPO).unwrap();
    app.manage(cache);

    (app, session)
}

pub(super) fn unreadable() -> Result<Option<ReconciledGraph>, TrunkError> {
    Err(TrunkError::new(Code::GitError, "the refs would not read"))
}
