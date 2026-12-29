mod pushed_branches;

use trunk_git::error::Code;
use trunk_git::operation::mid_operation::has_unmerged_paths;
use trunk_git::test_repo::git;
use trunk_lib::remote::confirmed_push::FORCE_PUSH_ARGS;

use crate::common::context::TestContext;
use crate::remote::fixtures::remote::{
    bare_remote, commit_on_remote, remote_tip, rewrite_tip, track_upstream,
};
use pushed_branches::on_main_with_a_push_of_every_branch;

#[test]
fn force_push_never_issues_bare_force() {
    assert!(!FORCE_PUSH_ARGS.contains(&"--force"));
}

#[test]
fn force_push_to_a_differently_named_upstream_is_refused_as_from_the_terminal() {
    let context = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_file("main.txt", "main work")
        .with_commit("Main commit")
        .with_remote("origin")
        .build();
    context.set_config(&[
        ("push.default", "upstream"),
        ("branch.main.remote", "origin"),
        ("branch.main.merge", "refs/heads/trunk"),
    ]);
    let remote = context.remote();
    remote.push().unwrap();
    let bare = bare_remote(&context, "origin");
    let trunk_before = remote_tip(&bare, "trunk");
    rewrite_tip(&context, "main", "rewritten main");

    let error = remote.push_force("origin", "trunk").unwrap_err();

    // `--force-if-includes` reads the reflog of the local branch named after the remote
    // one, so git itself refuses this push from the user's terminal too.
    assert_eq!(error.code, Code::PushLeaseRefused);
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
    let context = on_main_with_a_push_of_every_branch();
    let remote = context.remote();
    remote.push().unwrap();
    let bare = bare_remote(&context, "origin");
    let release_before = remote_tip(&bare, "release");
    rewrite_tip(&context, "release", "rewritten release");
    rewrite_tip(&context, "main", "rewritten main");

    remote.push_force("origin", "main").unwrap();

    assert_eq!(
        remote_tip(&bare, "release"),
        release_before,
        "force-pushing main must not move a branch the caller never named"
    );
    assert_eq!(
        remote_tip(&bare, "main"),
        context.repo().head().unwrap().target().unwrap(),
        "force-pushing main must move main"
    );
}

#[test]
fn force_push_refuses_when_the_repo_left_the_confirmed_branch() {
    let context = on_main_with_a_push_of_every_branch();
    let remote = context.remote();
    remote.push().unwrap();
    let bare = bare_remote(&context, "origin");
    let release_before = remote_tip(&bare, "release");
    let main_before = remote_tip(&bare, "main");
    rewrite_tip(&context, "release", "rewritten release");
    git(context.repo_path(), &["checkout", "--quiet", "release"]);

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
    let context = TestContext::builder()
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
    track_upstream(&context, "origin", "main");
    let remote = context.remote();
    remote.push().unwrap();
    let bare = bare_remote(&context, "origin");
    commit_on_remote(&bare, "main", "remote.txt", "ahead", "Remote commit");
    let before = remote_tip(&bare, "main");

    let error = remote.push_force("origin", "main").unwrap_err();

    assert_eq!(error.code, Code::OpInProgressLocal);
    assert_eq!(
        error.message,
        "Finish or abort the merge in progress before force pushing."
    );
    assert_eq!(
        remote_tip(&bare, "main"),
        before,
        "a refused force push must not reach the remote at all"
    );
}

#[test]
fn force_push_names_the_bisect_it_refuses_over() {
    let context = on_main_with_a_push_of_every_branch();
    git(context.repo_path(), &["bisect", "start"]);

    let error = context.remote().push_force("origin", "main").unwrap_err();

    assert_eq!(error.code, Code::OpInProgressLocal);
    assert_eq!(
        error.message,
        "Finish or abort the bisect in progress before force pushing."
    );
}

#[test]
fn force_push_lease_refuses_a_remote_tip_we_never_fetched() {
    let context = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_file("main.txt", "main work")
        .with_commit("Main commit")
        .with_remote("origin")
        .build();
    track_upstream(&context, "origin", "main");
    let remote = context.remote();
    remote.push().unwrap();
    let bare = bare_remote(&context, "origin");
    commit_on_remote(
        &bare,
        "main",
        "upstream.txt",
        "from a colleague",
        "Remote commit",
    );
    let before = remote_tip(&bare, "main");
    rewrite_tip(&context, "main", "rewritten main");

    let error = remote.push_force("origin", "main").unwrap_err();

    assert_eq!(error.code, Code::PushLeaseRefused);
    assert_eq!(
        remote_tip(&bare, "main"),
        before,
        "the lease must keep a rewrite off a remote tip this clone never saw"
    );
}

#[test]
fn force_push_refuses_a_worktree_with_unresolved_conflicts() {
    let context = TestContext::builder()
        .with_file("file.txt", "base")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&context, "origin", "main");
    let remote = context.remote();
    remote.push().unwrap();
    let bare = bare_remote(&context, "origin");
    let before = remote_tip(&bare, "main");
    context.write("file.txt", "stashed content");
    context.stage_file("file.txt").unwrap();
    context.stash_save("wip").unwrap();
    context.write("file.txt", "committed content");
    context.stage_file("file.txt").unwrap();
    context.create_commit("Diverging commit", None).unwrap();
    context.stash_pop(context.top_stash_oid()).unwrap();
    assert!(
        has_unmerged_paths(&context.repo()).unwrap(),
        "setup precondition: the pop leaves conflicted paths behind"
    );
    assert_eq!(
        context.repo().state(),
        git2::RepositoryState::Clean,
        "setup precondition: repo.state() alone cannot see this conflict, which is the gap under test"
    );

    let error = remote.push_force("origin", "main").unwrap_err();

    assert_eq!(error.code, Code::OpInProgressLocal);
    assert_eq!(
        error.message,
        "Resolve the conflicted files before force pushing."
    );
    assert_eq!(
        remote_tip(&bare, "main"),
        before,
        "a refused force push must not reach the remote at all"
    );
}
