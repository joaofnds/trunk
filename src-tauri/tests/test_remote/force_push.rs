use trunk_git::error::Code;
use trunk_git::mid_operation::has_unmerged_paths;
use trunk_lib::remote::confirmed_push::FORCE_PUSH_ARGS;

use crate::common::context::TestContext;
use crate::fixtures::remote::{
    bare_remote, commit_on_remote, remote_tip, rewrite_tip, track_upstream,
};
use crate::fixtures::repo::{checkout_branch, set_config};

// --- FORCE_PUSH_ARGS tests ---

#[test]
fn force_push_never_issues_bare_force() {
    // Criterion 11: Trunk never issues a bare `--force`.
    assert!(!FORCE_PUSH_ARGS.contains(&"--force"));
}

#[test]
fn force_push_to_a_differently_named_upstream_is_refused_as_from_the_terminal() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_file("main.txt", "main work")
        .with_commit("Main commit")
        .with_remote("origin")
        .build();
    set_config(
        &ctx,
        &[
            ("push.default", "upstream"),
            ("branch.main.remote", "origin"),
            ("branch.main.merge", "refs/heads/trunk"),
        ],
    );
    let remote = ctx.remote();
    remote.push().unwrap();
    let bare = bare_remote(&ctx, "origin");
    let trunk_before = remote_tip(&bare, "trunk");
    rewrite_tip(&ctx, "main", "rewritten main");

    let err = remote.push_force("origin", "trunk").unwrap_err();

    // `--force-if-includes` reads the reflog of the local branch named after the remote
    // one, so git itself refuses this push from the user's terminal too.
    assert_eq!(err.code, Code::PushLeaseRefused);
    assert_eq!(remote_tip(&bare, "trunk"), trunk_before);
    assert!(
        git2::Repository::open(&bare)
            .unwrap()
            .find_reference("refs/heads/main")
            .is_err(),
        "the force push must not create a branch named after the local one"
    );
}

#[test]
fn force_push_targets_only_the_current_branch() {
    let ctx = TestContext::builder()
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
    track_upstream(&ctx, "origin", "main");
    // Exactly the fan-out trigger finding 1 reproduces: git derives the ref set from
    // config, not from the branch the confirmation named.
    ctx.repo()
        .config()
        .unwrap()
        .set_str("remote.origin.push", "refs/heads/*:refs/heads/*")
        .unwrap();
    let remote = ctx.remote();
    remote.push().unwrap();
    let bare = bare_remote(&ctx, "origin");
    let release_before = remote_tip(&bare, "release");
    rewrite_tip(&ctx, "release", "rewritten release");
    rewrite_tip(&ctx, "main", "rewritten main");

    remote.push_force("origin", "main").unwrap();

    assert_eq!(
        remote_tip(&bare, "release"),
        release_before,
        "force-pushing main must not move a branch the caller never named"
    );
    assert_eq!(
        remote_tip(&bare, "main"),
        ctx.repo().head().unwrap().target().unwrap(),
        "force-pushing main must move main"
    );
}

#[test]
fn force_push_refuses_when_the_repo_left_the_confirmed_branch() {
    let ctx = TestContext::builder()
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
    track_upstream(&ctx, "origin", "main");
    ctx.repo()
        .config()
        .unwrap()
        .set_str("remote.origin.push", "refs/heads/*:refs/heads/*")
        .unwrap();
    let remote = ctx.remote();
    remote.push().unwrap();
    let bare = bare_remote(&ctx, "origin");
    let release_before = remote_tip(&bare, "release");
    let main_before = remote_tip(&bare, "main");
    rewrite_tip(&ctx, "release", "rewritten release");
    checkout_branch(&ctx, "release");

    let result = remote.push_force("origin", "main");

    assert_eq!(
        remote_tip(&bare, "release"),
        release_before,
        "a force push confirmed for main must not rewrite the branch checked out since"
    );
    assert_eq!(
        remote_tip(&bare, "main"),
        main_before,
        "a force push confirmed for main must not put another branch's commits on it"
    );
    assert_eq!(result.unwrap_err().code, Code::PushTargetChanged);
}

#[test]
fn force_push_refuses_mid_merge() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .with_remote("origin")
        .with_conflict("feature")
        .build();
    track_upstream(&ctx, "origin", "main");
    let remote = ctx.remote();
    remote.push().unwrap();
    let bare = bare_remote(&ctx, "origin");
    commit_on_remote(&bare, "main", "remote.txt", "ahead", "Remote commit");
    let before = remote_tip(&bare, "main");

    let err = remote.push_force("origin", "main").unwrap_err();

    assert_eq!(err.code, Code::OpInProgressLocal);
    assert_eq!(
        remote_tip(&bare, "main"),
        before,
        "a refused force push must not reach the remote at all"
    );
}

#[test]
fn force_push_lease_refuses_a_remote_tip_we_never_fetched() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_file("main.txt", "main work")
        .with_commit("Main commit")
        .with_remote("origin")
        .build();
    track_upstream(&ctx, "origin", "main");
    let remote = ctx.remote();
    remote.push().unwrap();
    let bare = bare_remote(&ctx, "origin");
    commit_on_remote(
        &bare,
        "main",
        "upstream.txt",
        "from a colleague",
        "Remote commit",
    );
    let before = remote_tip(&bare, "main");
    rewrite_tip(&ctx, "main", "rewritten main");

    let err = remote.push_force("origin", "main").unwrap_err();

    assert_eq!(err.code, Code::PushLeaseRefused);
    assert_eq!(
        remote_tip(&bare, "main"),
        before,
        "the lease must keep a rewrite off a remote tip this clone never saw"
    );
}

#[test]
fn force_push_refuses_a_worktree_with_unresolved_conflicts() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&ctx, "origin", "main");
    let remote = ctx.remote();
    remote.push().unwrap();
    let bare = bare_remote(&ctx, "origin");
    let before = remote_tip(&bare, "main");
    std::fs::write(ctx.repo_path().join("file.txt"), "stashed content").unwrap();
    ctx.stage_file("file.txt").unwrap();
    ctx.stash_save("wip").unwrap();
    std::fs::write(ctx.repo_path().join("file.txt"), "committed content").unwrap();
    ctx.stage_file("file.txt").unwrap();
    ctx.create_commit("Diverging commit", None).unwrap();
    ctx.stash_pop(ctx.top_stash_oid()).unwrap_err();
    assert!(
        has_unmerged_paths(&ctx.repo()).unwrap(),
        "setup precondition: the pop leaves conflicted paths behind"
    );
    assert_eq!(
        ctx.repo().state(),
        git2::RepositoryState::Clean,
        "setup precondition: repo.state() alone cannot see this conflict, which is the gap under test"
    );

    let err = remote.push_force("origin", "main").unwrap_err();

    assert_eq!(err.code, Code::OpInProgressLocal);
    assert_eq!(
        remote_tip(&bare, "main"),
        before,
        "a refused force push must not reach the remote at all"
    );
}
