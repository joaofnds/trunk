use serde_json::json;
use trunk_lib::watcher::WatcherState;

use crate::common::application::invoke;
use crate::common::context::TestContext;
use crate::host::fixtures::application::boot;

#[test]
fn an_image_that_cannot_be_read_is_answered_as_not_found_with_the_reason() {
    let context = TestContext::builder()
        .with_file("docs/logo.png", "png")
        .with_commit("Add the logo")
        .build();
    let host = boot(WatcherState::disabled());
    invoke(
        host.caller(),
        "open_repo",
        json!({ "path": context.path() }),
    )
    .unwrap();
    let folder = tauri::Url::parse_with_params(
        "trunk-asset://asset/",
        [
            ("repo", context.path().as_str()),
            ("rev", "head"),
            ("path", "docs"),
        ],
    )
    .unwrap();

    let answer = trunk_lib::serve_trunk_asset(host.app().handle(), folder.as_str());

    assert_eq!(answer.status(), 404);
    assert_eq!(String::from_utf8_lossy(answer.body()), "not a file: docs");
}
