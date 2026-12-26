mod refusals;

use serde_json::json;

use refusals::refusal;

#[test]
fn a_remote_command_reports_not_open_for_an_unregistered_repo() {
    let refused = refusal("git_fetch", json!({ "path": "/not/a/registered/repo" }));

    assert_eq!(refused, "not_open");
}

#[test]
fn a_command_reports_not_open_for_an_unregistered_repo() {
    let refused = refusal(
        "refresh_commit_graph",
        json!({ "path": "/not/a/registered/repo", "loaded": 0, "shownRevision": 0 }),
    );

    assert_eq!(refused, "not_open");
}
