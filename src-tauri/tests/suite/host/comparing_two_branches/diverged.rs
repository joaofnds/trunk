use serde_json::json;
use trunk_lib::headless::Headless;
use trunk_lib::watcher::WatcherState;

use crate::common::application::invoke;
use crate::common::context::TestContext;
use crate::host::fixtures::application::boot;

pub(super) struct Diverged {
    pub(super) context: TestContext,
    pub(super) host: Headless,
    pub(super) main: String,
    pub(super) feature: String,
}

pub(super) fn diverged() -> Diverged {
    let context = TestContext::builder()
        .with_file("a.txt", "one\n")
        .with_commit_at("root", 1_700_000_000)
        .with_branch("feature")
        .checkout("feature")
        .with_file("f.txt", "feat\n")
        .with_commit_at("feature adds f.txt", 1_700_086_400)
        .checkout("main")
        .with_file("a.txt", "two\n")
        .with_commit_at("main edits a.txt", 1_700_172_800)
        .build();
    let main = context.resolve_ref("main").unwrap();
    let feature = context.resolve_ref("feature").unwrap();
    let host = boot(WatcherState::disabled());
    invoke(
        host.caller(),
        "open_repo",
        json!({ "path": context.path() }),
    )
    .unwrap();

    Diverged {
        context,
        host,
        main,
        feature,
    }
}
