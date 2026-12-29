use crate::common::context::TestContext;
use crate::remote::fixtures::divergence::{pushed, upstream_changes_file_txt};
use crate::remote::fixtures::remote::{bare_remote, commit_on_remote, track_upstream};

pub(super) fn diverged_apart() -> TestContext {
    let ctx = pushed("false");
    upstream_changes_file_txt(&ctx);
    ctx.write("notes.txt", "local notes");
    ctx.stage_file("notes.txt").unwrap();
    ctx.create_commit("Local commit", None).unwrap();

    ctx
}

pub(super) fn dirty_where_upstream_changed_another_line() -> TestContext {
    let ctx = TestContext::builder()
        .with_file("file.txt", "one\ntwo\nthree\n")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&ctx, "origin", "main");
    ctx.remote().push().unwrap();
    commit_on_remote(
        &bare_remote(&ctx, "origin"),
        "main",
        "file.txt",
        "ONE\ntwo\nthree\n",
        "Remote commit",
    );
    ctx.write("file.txt", "one\ntwo\nTHREE\n");

    ctx
}
