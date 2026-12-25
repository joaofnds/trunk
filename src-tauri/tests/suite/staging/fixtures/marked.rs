use trunk_git::test_repo::mark_intent_to_add;

use crate::common::context::TestContext;

/// `new.txt`, which git knows by name alone.
pub(crate) fn marked_intent_to_add(contents: &str) -> TestContext {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello\n")
        .with_commit("Initial commit")
        .build();
    std::fs::write(ctx.repo_path().join("new.txt"), contents).unwrap();
    mark_intent_to_add(&ctx.repo(), "new.txt");

    ctx
}
