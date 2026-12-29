use crate::common::context::TestContext;
use crate::remote::fixtures::remote::track_upstream;

pub(super) fn on_main_with_a_push_of_every_branch() -> TestContext {
    let context = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("release")
        .checkout("release")
        .with_file("release.txt", "release work")
        .with_commit("Release commit")
        .checkout("main")
        .with_file("main.txt", "main work")
        .with_commit("Main commit")
        .with_remote("origin")
        .build();
    track_upstream(&context, "origin", "main");
    context.set_config(&[("remote.origin.push", "refs/heads/*:refs/heads/*")]);

    context
}
