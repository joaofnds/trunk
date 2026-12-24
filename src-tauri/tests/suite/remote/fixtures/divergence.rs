use crate::common::context::TestContext;
use crate::remote::fixtures::remote::{bare_remote, commit_on_remote, track_upstream};
use crate::remote::fixtures::repo::{set_config, write};

/// `file.txt` and `notes.txt` committed and pushed, with `rebase.autostash` set as
/// given, so `notes.txt` is a tracked file a test can dirty.
pub(crate) fn pushed(autostash: &str) -> TestContext {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base")
        .with_file("notes.txt", "notes")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&ctx, "origin", "main");
    set_config(&ctx, &[("rebase.autostash", autostash)]);
    ctx.remote().push().unwrap();
    ctx
}

pub(crate) fn upstream_changes_file_txt(ctx: &TestContext) {
    commit_on_remote(
        &bare_remote(ctx, "origin"),
        "main",
        "file.txt",
        "remote content",
        "Remote commit",
    );
}

/// A local commit on `file.txt` and an upstream commit on the same file, so a pull
/// stops on a conflict.
pub(crate) fn diverged_on_file_txt(autostash: &str) -> TestContext {
    let ctx = pushed(autostash);
    upstream_changes_file_txt(&ctx);
    write(&ctx, "file.txt", "local content");
    ctx.stage_file("file.txt").unwrap();
    ctx.create_commit("Local commit", None).unwrap();
    ctx
}
