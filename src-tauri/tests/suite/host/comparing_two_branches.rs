mod diverged;

use serde_json::json;

use crate::common::application::invoke;
use diverged::{Diverged, diverged};

#[test]
fn lists_the_files_either_branch_changed() {
    let Diverged {
        context,
        host,
        main,
        feature,
    } = diverged();

    let files = invoke(
        host.caller(),
        "list_compare_files",
        json!({ "path": context.path(), "baseOid": main, "targetOid": feature }),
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
        context,
        host,
        main,
        feature,
    } = diverged();

    let diff = invoke(
        host.caller(),
        "diff_compare_file",
        json!({
            "path": context.path(),
            "baseOid": main,
            "targetOid": feature,
            "filePath": "a.txt",
            "options": { "contextLines": 3, "ignoreWhitespace": false, "showFullFile": false },
        }),
    )
    .unwrap();

    let lines: Vec<_> = diff["hunks"][0]["lines"]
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
