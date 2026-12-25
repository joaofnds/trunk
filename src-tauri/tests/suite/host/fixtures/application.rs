use tauri::{App, Manager};
use trunk_lib::headless;
use trunk_lib::headless::Headless;
use trunk_lib::state::CommitCache;
use trunk_lib::watcher::WatcherState;

use crate::common::application::ApplicationHarness;
use crate::common::context::TestContext;

pub(crate) fn boot(watcher: WatcherState) -> Headless {
    ApplicationHarness::setup(env!("CARGO_BIN_EXE_trunk"))
        .with_watcher(watcher)
        .boot()
}

pub(crate) fn graph_revision(app: &App<headless::Runtime>, ctx: &TestContext) -> Option<u64> {
    let cache = app.state::<CommitCache>();
    trunk_lib::watcher::RepoChanged::completed(ctx.path().clone(), &cache).graph_revision
}
