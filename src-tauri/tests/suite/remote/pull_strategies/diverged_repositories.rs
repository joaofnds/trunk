use crate::common::context::TestContext;
use crate::remote::fixtures::divergence::{pushed, upstream_changes_file_txt};
use crate::remote::fixtures::remote::{bare_remote, commit_on_remote, track_upstream};

pub(super) fn diverged_apart() -> TestContext {
    let context = pushed("false");
    upstream_changes_file_txt(&context);
    context.write("notes.txt", "local notes");
    context.stage_file("notes.txt").unwrap();
    context.create_commit("Local commit", None).unwrap();

    context
}

pub(super) fn dirty_where_upstream_changed_another_line() -> TestContext {
    let context = TestContext::builder()
        .with_file("file.txt", "one\ntwo\nthree\n")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&context, "origin", "main");
    context.remote().push().unwrap();
    commit_on_remote(
        &bare_remote(&context, "origin"),
        "main",
        "file.txt",
        "ONE\ntwo\nthree\n",
        "Remote commit",
    );
    context.write("file.txt", "one\ntwo\nTHREE\n");

    context
}
