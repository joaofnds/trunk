mod remote_tags;

use trunk_git::error::Code;
use trunk_git::test_repo::git;
use trunk_lib::remote::Pushed;

use crate::remote::fixtures::remote::{bare_remote, branch_on_remote, has_branch};
use crate::remote::fixtures::repo::{damage_ref, repo_on_main};
use remote_tags::tag_on;

#[test]
fn push_tag_sends_the_tag_to_the_remote() {
    let context = repo_on_main();
    let bare = bare_remote(&context, "origin");
    git(context.repo_path(), &["tag", "v1"]);

    let pushed = context.remote().push_tag("origin", "v1").unwrap();

    assert_eq!(pushed, Pushed::Something);
    assert_eq!(tag_on(&bare, "v1"), context.repo().head().unwrap().target());
}

#[test]
fn push_tag_refuses_to_move_a_tag_the_remote_has_at_another_object() {
    let context = repo_on_main();
    let bare = bare_remote(&context, "origin");
    let elsewhere = {
        let repo = git2::Repository::open(&bare).unwrap();
        let tree = repo.treebuilder(None).unwrap().write().unwrap();
        repo.reference("refs/tags/v1", tree, false, "another clone's v1")
            .unwrap();
        tree
    };
    git(context.repo_path(), &["tag", "v1"]);

    let error = context.remote().push_tag("origin", "v1").unwrap_err();

    assert_eq!(error.code, Code::TagExists, "{}", error.message);
    assert_eq!(tag_on(&bare, "v1"), Some(elsewhere));
}

#[test]
fn delete_remote_tag_removes_the_tag_from_the_remote_and_keeps_it_here() {
    let context = repo_on_main();
    let bare = bare_remote(&context, "origin");
    git(context.repo_path(), &["tag", "v1"]);
    git(context.repo_path(), &["push", "origin", "refs/tags/v1"]);

    context.remote().delete_remote_tag("origin", "v1").unwrap();

    assert_eq!(tag_on(&bare, "v1"), None);
    assert!(context.repo().find_reference("refs/tags/v1").is_ok());
}

#[test]
fn a_tag_change_refuses_a_remote_the_repository_does_not_configure() {
    let context = repo_on_main();
    git(context.repo_path(), &["tag", "v1"]);

    let error = context
        .remote()
        .push_tag("--upload-pack=touch", "v1")
        .unwrap_err();

    assert_eq!(error.code, Code::InvalidRef, "{}", error.message);
}

#[test]
fn delete_remote_tag_refuses_a_name_that_is_not_a_tag_git_accepts() {
    let context = repo_on_main();
    let bare = bare_remote(&context, "origin");
    branch_on_remote(&context, "main");

    let error = context
        .remote()
        .delete_remote_tag("origin", "v1:refs/heads/main")
        .unwrap_err();

    assert_eq!(error.code, Code::InvalidRef, "{}", error.message);
    assert!(has_branch(&bare, "main"));
}

#[test]
fn push_tag_refuses_a_tag_the_repository_does_not_have() {
    let context = repo_on_main();
    let bare = bare_remote(&context, "origin");

    let error = context.remote().push_tag("origin", "v1").unwrap_err();

    assert_eq!(error.code, Code::InvalidRef, "{}", error.message);
    assert_eq!(tag_on(&bare, "v1"), None);
}

#[test]
fn push_tag_says_why_a_tag_cannot_be_read() {
    let context = repo_on_main();
    damage_ref(&context, "refs/tags/v1");

    let error = context.remote().push_tag("origin", "v1").unwrap_err();

    assert_eq!(error.code, Code::GitError, "{}", error.message);
}
