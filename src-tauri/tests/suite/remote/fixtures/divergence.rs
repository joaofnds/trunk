use crate::common::context::TestContext;
use crate::remote::fixtures::remote::{bare_remote, commit_on_remote, track_upstream};

pub(crate) fn pushed(autostash: &str) -> TestContext {
    let context = TestContext::builder()
        .with_file("file.txt", "base")
        .with_file("notes.txt", "notes")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&context, "origin", "main");
    context.set_config(&[("rebase.autostash", autostash)]);
    context.remote().push().unwrap();

    context
}

pub(crate) fn upstream_changes_file_txt(context: &TestContext) {
    commit_on_remote(
        &bare_remote(context, "origin"),
        "main",
        "file.txt",
        "remote content",
        "Remote commit",
    );
}

pub(crate) fn diverged_on_file_txt(autostash: &str) -> TestContext {
    let context = pushed(autostash);
    upstream_changes_file_txt(&context);
    context.write("file.txt", "local content");
    context.stage_file("file.txt").unwrap();
    context.create_commit("Local commit", None).unwrap();

    context
}
