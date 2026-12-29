use std::fmt::Write as _;

use trunk_git::status::{Change, ChangedFile};

use crate::common::context::TestContext;

pub(super) fn renamed_with_one_edit() -> TestContext {
    let original = twenty_values();
    let edited = original.replace(
        "export const value7 = 7;",
        "export const value7 = 7 + offset;",
    );

    TestContext::builder()
        .with_file("util.ts", &original)
        .with_commit("add util.ts")
        .with_removed_file("util.ts")
        .with_file("math-util.ts", &edited)
        .with_commit("ts: rename a file and edit one line")
        .build()
}

pub(super) fn renamed_without_an_edit() -> TestContext {
    let content = twenty_values();

    TestContext::builder()
        .with_file("util.ts", &content)
        .with_commit("add util.ts")
        .with_removed_file("util.ts")
        .with_file("renamed.ts", &content)
        .with_commit("rename with no edit")
        .build()
}

pub(super) fn twenty_values() -> String {
    (1..=20).fold(String::new(), |mut out, number| {
        let _ = writeln!(out, "export const value{number} = {number};");
        out
    })
}

pub(super) fn moved_to(path: &str) -> ChangedFile {
    ChangedFile {
        path: path.into(),
        old_path: Some("util.ts".into()),
        change: Change::Renamed,
    }
}
