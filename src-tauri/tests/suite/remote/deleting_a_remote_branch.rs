use trunk_git::error::Code;
use trunk_git::test_repo::git;

use crate::common::context::TestContext;
use crate::remote::fixtures::remote::{bare_remote, branch_on_remote, has_branch};
use crate::remote::fixtures::repo::repo_on_main;

fn refs_in_graph(remote: &crate::remote_driver::RemoteDriver<'_>) -> Vec<String> {
    remote
        .cached_graph()
        .expect("the operation refreshes the cached graph")
        .layout()
        .commits
        .iter()
        .flat_map(|commit| commit.refs.iter().map(|label| label.name.clone()))
        .collect()
}

#[test]
fn delete_remote_branch_removes_the_branch_from_its_remote_and_the_graph() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");
    branch_on_remote(&ctx, "feature");
    let remote = ctx.remote();

    remote.delete_remote_branch("origin/feature").unwrap();

    assert!(!has_branch(&bare, "feature"));
    let refs = refs_in_graph(&remote);
    assert!(
        refs.contains(&"refs/heads/main".to_string())
            && !refs.contains(&"refs/remotes/origin/feature".to_string()),
        "the refreshed graph keeps main and drops origin/feature; got {refs:?}"
    );
}

#[test]
fn delete_remote_branch_removes_a_branch_of_a_remote_whose_name_has_a_slash() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("team/fork")
        .build();
    let bare = bare_remote(&ctx, "team/fork");
    git(
        ctx.repo_path(),
        &["push", "team/fork", "HEAD:refs/heads/feature"],
    );

    let remote = ctx.remote();

    remote.delete_remote_branch("team/fork/feature").unwrap();

    assert!(!has_branch(&bare, "feature"));
    assert!(
        !refs_in_graph(&remote).contains(&"refs/remotes/team/fork/feature".to_string()),
        "the refreshed graph drops team/fork/feature"
    );
}

#[test]
fn delete_remote_branch_removes_a_branch_a_refspec_writes_under_remotes() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");
    git(
        ctx.repo_path(),
        &[
            "config",
            "remote.origin.fetch",
            "+refs/heads/*:remotes/origin/*",
        ],
    );
    branch_on_remote(&ctx, "feature");

    ctx.remote().delete_remote_branch("origin/feature").unwrap();

    assert!(!has_branch(&bare, "feature"));
}

#[test]
fn delete_remote_branch_removes_a_branch_its_remote_no_longer_fetches() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");
    branch_on_remote(&ctx, "feature");
    git(
        ctx.repo_path(),
        &["remote", "set-branches", "origin", "main"],
    );

    ctx.remote().delete_remote_branch("origin/feature").unwrap();

    assert!(!has_branch(&bare, "feature"));
}

#[test]
fn delete_remote_branch_removes_the_branch_a_renaming_refspec_reads() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");
    branch_on_remote(&ctx, "team/feature");
    branch_on_remote(&ctx, "feature");
    git(
        ctx.repo_path(),
        &[
            "config",
            "remote.origin.fetch",
            "+refs/heads/team/*:refs/remotes/origin/*",
        ],
    );

    ctx.remote().delete_remote_branch("origin/feature").unwrap();

    assert!(!has_branch(&bare, "team/feature"));
    assert!(has_branch(&bare, "feature"));
}

#[test]
fn delete_remote_branch_refuses_a_branch_of_no_configured_remote() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");
    branch_on_remote(&ctx, "feature");

    let err = ctx
        .remote()
        .delete_remote_branch("elsewhere/feature")
        .unwrap_err();

    assert_eq!(err.code, Code::InvalidRef);
    assert!(has_branch(&bare, "feature"));
}
