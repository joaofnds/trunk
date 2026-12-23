use trunk_git::error::Code;

use crate::commit_actions::fixtures::history::build_two_commit_ctx;

// --- checkout_commit tests ---

#[test]
fn checkout_commit_detaches_head() {
    let (ctx, first_oid, _second_oid) = build_two_commit_ctx();

    let result = ctx.checkout_commit(&first_oid);
    assert!(
        result.is_ok(),
        "checkout_commit should succeed on clean workdir"
    );

    let repo = ctx.repo();
    assert!(repo.head_detached().unwrap(), "HEAD should be detached");
    assert_eq!(
        repo.head().unwrap().target().unwrap().to_string(),
        first_oid,
        "HEAD should point to the first commit"
    );
}

#[test]
fn checkout_commit_carries_a_change_the_commit_does_not_touch() {
    let (ctx, first_oid, _second_oid) = build_two_commit_ctx();
    std::fs::write(ctx.repo_path().join("file.txt"), "staged edit").unwrap();
    ctx.stage_file("file.txt").unwrap();
    std::fs::write(ctx.repo_path().join("file.txt"), "unstaged edit").unwrap();

    ctx.checkout_commit(&first_oid).unwrap();

    assert_eq!(
        ctx.repo().head().unwrap().target().unwrap().to_string(),
        first_oid
    );
    assert_eq!(ctx.staged_content("file.txt"), "staged edit");
    assert_eq!(
        std::fs::read_to_string(ctx.repo_path().join("file.txt")).unwrap(),
        "unstaged edit"
    );
}

/// The first commit has no second.txt, so checking it out would delete the user's edit.
#[test]
fn checkout_commit_refuses_a_change_it_would_overwrite() {
    let (ctx, first_oid, second_oid) = build_two_commit_ctx();
    std::fs::write(ctx.repo_path().join("second.txt"), "edited").unwrap();

    let err = ctx.checkout_commit(&first_oid).unwrap_err();

    assert_eq!(err.code, Code::DirtyWorkdir);
    assert_eq!(
        ctx.repo().head().unwrap().target().unwrap().to_string(),
        second_oid
    );
    assert_eq!(
        std::fs::read_to_string(ctx.repo_path().join("second.txt")).unwrap(),
        "edited"
    );
}
