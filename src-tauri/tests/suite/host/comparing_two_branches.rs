use serde_json::json;
use trunk_lib::headless::Headless;
use trunk_lib::watcher::WatcherState;

use crate::common::application::invoke;
use crate::common::context::TestContext;
use crate::host::fixtures::application::boot;

/// Two branches that each changed a file of their own, open in the app.
struct Diverged {
    ctx: TestContext,
    host: Headless,
    main: String,
    feature: String,
}

fn diverged() -> Diverged {
    let ctx = TestContext::builder()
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
    let main = ctx.resolve_ref("main").unwrap();
    let feature = ctx.resolve_ref("feature").unwrap();
    let host = boot(WatcherState::disabled());
    invoke(host.caller(), "open_repo", json!({ "path": ctx.path() })).unwrap();
    Diverged {
        ctx,
        host,
        main,
        feature,
    }
}

#[test]
fn lists_the_files_either_branch_changed() {
    let Diverged {
        ctx,
        host,
        main,
        feature,
    } = diverged();

    let files = invoke(
        host.caller(),
        "list_compare_files",
        json!({ "path": ctx.path(), "baseOid": main, "targetOid": feature }),
    )
    .unwrap();

    let paths: Vec<_> = files
        .as_array()
        .unwrap()
        .iter()
        .map(|file| &file["path"])
        .collect();
    assert_eq!(paths, ["a.txt", "f.txt"]);
}

#[test]
fn diffs_a_file_from_the_base_to_the_target() {
    let Diverged {
        ctx,
        host,
        main,
        feature,
    } = diverged();

    let diff = invoke(
        host.caller(),
        "diff_compare_file",
        json!({
            "path": ctx.path(),
            "baseOid": main,
            "targetOid": feature,
            "filePath": "a.txt",
            "options": { "contextLines": 3, "ignoreWhitespace": false, "showFullFile": false },
        }),
    )
    .unwrap();

    let lines: Vec<_> = diff[0]["hunks"][0]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| (&line["origin"], &line["content"]))
        .collect();
    assert_eq!(
        lines,
        [
            (&json!("Delete"), &json!("two\n")),
            (&json!("Add"), &json!("one\n")),
        ]
    );
}
