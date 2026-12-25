use crate::common::context::TestContext;

/// As `git stash -u`, which the app never runs.
pub(crate) fn stash_with_untracked_files(ctx: &TestContext) {
    let signature = git2::Signature::now("Test User", "test@example.com").unwrap();

    ctx.repo()
        .stash_save(&signature, "wip", Some(git2::StashFlags::INCLUDE_UNTRACKED))
        .unwrap();
}

/// The stash changes `file.txt` and holds `new.txt`, which was untracked.
pub(crate) fn ctx_with_an_untracked_file_stashed() -> TestContext {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base")
        .with_commit("Initial commit")
        .build();
    std::fs::write(ctx.repo_path().join("file.txt"), "stashed").unwrap();
    std::fs::write(ctx.repo_path().join("new.txt"), "stashed untracked").unwrap();
    stash_with_untracked_files(&ctx);

    ctx
}

pub(crate) fn commit(ctx: &TestContext, path: &str, content: &str) {
    std::fs::write(ctx.repo_path().join(path), content).unwrap();
    ctx.stage_file(path).unwrap();
    ctx.create_commit("Since the stash", None).unwrap();
}
