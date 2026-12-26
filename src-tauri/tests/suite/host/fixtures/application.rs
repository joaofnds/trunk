use tauri::{App, Manager};
use trunk_lib::headless;
use trunk_lib::headless::Headless;
use trunk_lib::state::{GraphRevision, PublishedGraphs};
use trunk_lib::watcher::WatcherState;

use crate::common::application::ApplicationHarness;
use crate::common::context::TestContext;

pub(crate) fn boot(watcher: WatcherState) -> Headless {
    ApplicationHarness::setup().with_watcher(watcher).boot()
}

pub(crate) fn graph_revision(
    app: &App<headless::Runtime>,
    ctx: &TestContext,
) -> Option<GraphRevision> {
    let cache = app.state::<PublishedGraphs>();
    trunk_lib::repo_changed::RepoChanged::completed(ctx.path().clone(), &cache).graph_revision
}
