use std::fmt::Write as _;

use crate::common::context::TestContext;

/// A rename staged in the index, with one line of the file also changed. The
/// staged view pairs the two sides into a single renamed entry carrying one
/// hunk, so every staging gesture must act on that same pairing: a diff rebuilt
/// without rename detection sees a whole-file add instead, and its hunk 0 is the
/// entire file rather than the line the user clicked.
pub(crate) fn staged_rename_with_one_edit() -> TestContext {
    staged_rename_with_one_edit_beside("util.ts", "math-util.ts", &[])
}

/// The same staged rename between the two named paths, with each file in `beside`
/// committed next to the renamed one and left untouched.
pub(crate) fn staged_rename_with_one_edit_beside(
    old_path: &str,
    new_path: &str,
    beside: &[&str],
) -> TestContext {
    let original = (1..=20).fold(String::new(), |mut out, n| {
        let _ = writeln!(out, "export const value{n} = {n};");
        out
    });
    let edited = original.replace(
        "export const value7 = 7;",
        "export const value7 = 7 + offset;",
    );

    let mut builder = TestContext::builder();
    builder.with_file(old_path, &original);
    for path in beside {
        builder.with_file(path, "beside\n");
    }
    let ctx = builder
        .with_commit("add the files")
        .with_removed_file(old_path)
        .with_file(new_path, &edited)
        .build();

    let repo = ctx.repo();
    let mut index = repo.index().unwrap();
    index.remove_path(std::path::Path::new(old_path)).unwrap();
    index.add_path(std::path::Path::new(new_path)).unwrap();
    index.write().unwrap();

    ctx
}
