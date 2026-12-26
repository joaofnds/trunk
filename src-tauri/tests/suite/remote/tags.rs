use std::path::Path;

use trunk_git::error::Code;
use trunk_git::test_repo::git;

use crate::remote::fixtures::remote::{bare_remote, branch_on_remote, has_branch};
use crate::remote::fixtures::repo::{damage_ref, repo_on_main};

fn tag_on(bare: &Path, tag: &str) -> Option<git2::Oid> {
    git2::Repository::open(bare)
        .unwrap()
        .find_reference(&format!("refs/tags/{tag}"))
        .ok()
        .and_then(|reference| reference.target())
}

#[test]
fn push_tag_sends_the_tag_to_the_remote() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");
    git(ctx.repo_path(), &["tag", "v1"]);

    ctx.remote().push_tag("origin", "v1").unwrap();

    assert_eq!(tag_on(&bare, "v1"), ctx.repo().head().unwrap().target());
}

#[test]
fn push_tag_refuses_to_move_a_tag_the_remote_has_at_another_object() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");
    let elsewhere = {
        let repo = git2::Repository::open(&bare).unwrap();
        let tree = repo.treebuilder(None).unwrap().write().unwrap();
        repo.reference("refs/tags/v1", tree, false, "another clone's v1")
            .unwrap();
        tree
    };
    git(ctx.repo_path(), &["tag", "v1"]);

    let err = ctx.remote().push_tag("origin", "v1").unwrap_err();

    assert_eq!(err.code, Code::TagExists, "{}", err.message);
    assert_eq!(tag_on(&bare, "v1"), Some(elsewhere));
}

#[test]
fn delete_remote_tag_removes_the_tag_from_the_remote_and_keeps_it_here() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");
    git(ctx.repo_path(), &["tag", "v1"]);
    git(ctx.repo_path(), &["push", "origin", "refs/tags/v1"]);

    ctx.remote().delete_remote_tag("origin", "v1").unwrap();

    assert_eq!(tag_on(&bare, "v1"), None);
    assert!(ctx.repo().find_reference("refs/tags/v1").is_ok());
}

#[test]
fn a_tag_change_refuses_a_remote_the_repository_does_not_configure() {
    let ctx = repo_on_main();
    git(ctx.repo_path(), &["tag", "v1"]);

    let err = ctx
        .remote()
        .push_tag("--upload-pack=touch", "v1")
        .unwrap_err();

    assert_eq!(err.code, Code::InvalidRef, "{}", err.message);
}

#[test]
fn delete_remote_tag_refuses_a_name_that_is_not_a_tag_git_accepts() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");
    branch_on_remote(&ctx, "main");

    let err = ctx
        .remote()
        .delete_remote_tag("origin", "v1:refs/heads/main")
        .unwrap_err();

    assert_eq!(err.code, Code::InvalidRef, "{}", err.message);
    assert!(has_branch(&bare, "main"));
}

#[test]
fn push_tag_refuses_a_tag_the_repository_does_not_have() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");

    let err = ctx.remote().push_tag("origin", "v1").unwrap_err();

    assert_eq!(err.code, Code::InvalidRef, "{}", err.message);
    assert_eq!(tag_on(&bare, "v1"), None);
}

#[test]
fn push_tag_says_why_a_tag_cannot_be_read() {
    let ctx = repo_on_main();
    damage_ref(&ctx, "refs/tags/v1");

    let err = ctx.remote().push_tag("origin", "v1").unwrap_err();

    assert_eq!(err.code, Code::GitError, "{}", err.message);
}
