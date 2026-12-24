use trunk_git::test_repo::leave_out;

use crate::common::context::TestContext;

/// `file.txt` is in the working tree and `left-out.txt` is not.
fn sparse() -> TestContext {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base")
        .with_file("other.txt", "base")
        .with_file("left-out.txt", "left out")
        .with_commit("base")
        .build();
    leave_out(&ctx.repo(), "left-out.txt");
    ctx
}

#[test]
fn stash_save_does_not_show_the_left_out_file_as_deleted() {
    let ctx = sparse();
    std::fs::write(ctx.repo_path().join("file.txt"), "staged").unwrap();
    ctx.stage_file("file.txt").unwrap();

    ctx.stash_save("wip").unwrap();

    ctx.assert_status_clean();
}

#[test]
fn stash_apply_over_a_staged_file_does_not_show_the_left_out_file_as_deleted() {
    let ctx = sparse();
    std::fs::write(ctx.repo_path().join("file.txt"), "stashed").unwrap();
    ctx.stage_file("file.txt").unwrap();
    ctx.stash_save("wip").unwrap();
    std::fs::write(ctx.repo_path().join("other.txt"), "staged").unwrap();
    ctx.stage_file("other.txt").unwrap();

    ctx.stash_apply(ctx.top_stash_oid()).unwrap();

    let unstaged = ctx.get_status().unwrap().unstaged;
    let paths: Vec<_> = unstaged.into_iter().map(|file| file.path).collect();
    assert_eq!(paths, ["file.txt"]);
}
