use trunk_git::error::Code;
use trunk_git::remote_name::RemoteName;
use trunk_git::test_repo::add_to_config;
use trunk_lib::remote::PushTarget;

use crate::common::context::TestContext;
use crate::remote::fixtures::names::{branch_named, remote_named};
use crate::remote::fixtures::remote::track_upstream;
use crate::remote::fixtures::repo::{move_working_tree_out, repo_on_main, set_config};

#[test]
fn the_configured_remotes_are_named_whole() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("origin")
        .with_remote("team/fork")
        .build();

    let mut remotes = RemoteName::configured(&ctx.repo()).unwrap();
    remotes.sort_by_key(ToString::to_string);

    assert_eq!(remotes, [remote_named("origin"), remote_named("team/fork")]);
}

#[test]
fn push_target_prefers_the_branch_push_remote() {
    let ctx = repo_on_main();
    set_config(
        &ctx,
        &[
            ("branch.main.pushRemote", "mirror"),
            ("remote.pushDefault", "fallback"),
            ("branch.main.remote", "origin"),
        ],
    );

    let target = PushTarget::read(&ctx.repo()).unwrap();

    assert_eq!(target.remote, Some(remote_named("mirror")));
    assert_eq!(target.branch, Some(branch_named("main")));
}

#[test]
fn push_target_falls_back_to_the_push_default() {
    let ctx = repo_on_main();
    set_config(
        &ctx,
        &[
            ("remote.pushDefault", "mirror"),
            ("branch.main.remote", "origin"),
        ],
    );

    let target = PushTarget::read(&ctx.repo()).unwrap();

    assert_eq!(target.remote, Some(remote_named("mirror")));
}

#[test]
fn push_target_falls_back_to_the_branch_remote() {
    let ctx = repo_on_main();
    set_config(&ctx, &[("branch.main.remote", "upstream")]);

    let target = PushTarget::read(&ctx.repo()).unwrap();

    assert_eq!(target.remote, Some(remote_named("upstream")));
}

#[test]
fn push_target_falls_back_to_origin() {
    let ctx = repo_on_main();

    let target = PushTarget::read(&ctx.repo()).unwrap();

    assert_eq!(target.remote, Some(remote_named("origin")));
}

#[test]
fn push_target_reads_the_repository_whose_working_tree_is_elsewhere() {
    let ctx = repo_on_main();
    set_config(&ctx, &[("branch.main.pushRemote", "mirror")]);
    move_working_tree_out(&ctx, &["file.txt"]);

    let target = PushTarget::read(&ctx.repo()).unwrap();

    assert_eq!(target.remote, Some(remote_named("mirror")));
}

#[test]
fn push_target_reports_a_config_git_cannot_read_rather_than_no_remote() {
    let ctx = repo_on_main();
    let repo = ctx.repo();
    add_to_config(&repo, "[branch \"main\"\n\tremote = origin\n");

    let err = PushTarget::read(&repo).unwrap_err();

    assert_eq!(err.code, Code::GitError);
    assert!(err.message.contains("config"), "{}", err.message);
}

#[test]
fn push_target_reports_a_head_that_cannot_be_read_rather_than_no_branch() {
    let ctx = repo_on_main();
    let repo = ctx.repo();
    std::fs::write(repo.path().join("HEAD"), "ref: refs/heads/a..b\n").unwrap();

    let err = PushTarget::read(&repo).unwrap_err();

    assert_ne!(err.code, Code::GitUnbornBranch, "{}", err.message);
}

#[test]
fn push_target_names_no_branch_on_one_with_no_commit() {
    let ctx = repo_on_main();
    let repo = ctx.repo();
    repo.set_head("refs/heads/empty").unwrap();

    let target = PushTarget::read(&repo).unwrap();

    assert_eq!(target.branch, None);
}

#[test]
fn push_target_has_no_remote_when_none_is_named_origin() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("upstream")
        .build();

    let target = PushTarget::read(&ctx.repo()).unwrap();

    assert_eq!(
        target.remote, None,
        "a sole non-origin remote is not a target"
    );
    assert_eq!(target.branch, Some(branch_named("main")));
}

#[test]
fn push_target_names_the_upstream_branch_when_push_default_is_upstream() {
    let ctx = repo_on_main();
    set_config(
        &ctx,
        &[
            ("push.default", "upstream"),
            ("branch.main.remote", "origin"),
            ("branch.main.merge", "refs/heads/trunk"),
        ],
    );

    let target = PushTarget::read(&ctx.repo()).unwrap();

    assert_eq!(target.remote, Some(remote_named("origin")));
    assert_eq!(target.branch, Some(branch_named("trunk")));
}

#[test]
fn push_target_keeps_the_branch_name_when_pushing_to_a_remote_other_than_the_upstream() {
    let ctx = repo_on_main();
    set_config(
        &ctx,
        &[
            ("push.default", "upstream"),
            ("branch.main.pushRemote", "mirror"),
            ("branch.main.remote", "origin"),
            ("branch.main.merge", "refs/heads/trunk"),
        ],
    );

    let target = PushTarget::read(&ctx.repo()).unwrap();

    assert_eq!(target.remote, Some(remote_named("mirror")));
    assert_eq!(target.branch, Some(branch_named("main")));
}

#[test]
fn push_target_keeps_the_branch_name_under_the_default_push_mode() {
    let ctx = repo_on_main();
    set_config(
        &ctx,
        &[
            ("branch.main.remote", "origin"),
            ("branch.main.merge", "refs/heads/trunk"),
        ],
    );

    let target = PushTarget::read(&ctx.repo()).unwrap();

    assert_eq!(target.branch, Some(branch_named("main")));
}

#[test]
fn push_target_has_no_branch_on_a_detached_head() {
    let ctx = repo_on_main();
    let repo = ctx.repo();
    let head = repo.head().unwrap().target().unwrap();
    repo.set_head_detached(head).unwrap();

    let target = PushTarget::read(&repo).unwrap();

    assert_eq!(target.branch, None);
}

#[test]
fn push_target_follows_settings_git_includes_only_where_a_remote_is_configured() {
    let ctx = repo_on_main();
    track_upstream(&ctx, "origin", "main");
    set_config(&ctx, &[("branch.main.merge", "refs/heads/trunk")]);
    let git_dir = ctx.repo_path().join(".git");
    std::fs::write(git_dir.join("extra.cfg"), "[push]\n\tdefault = upstream\n").unwrap();
    add_to_config(
        &ctx.repo(),
        "[includeIf \"hasconfig:remote.*.url:**\"]\n\tpath = extra.cfg\n",
    );

    let target = PushTarget::read(&ctx.repo()).unwrap();

    assert_eq!(target.remote, Some(remote_named("origin")));
    assert_eq!(target.branch, Some(branch_named("trunk")));
}
