use trunk_git::error::Code;

use crate::remote::fixtures::repo::repo_without_a_remote;

#[test]
fn a_push_says_the_repository_has_none() {
    let ctx = repo_without_a_remote();

    let err = ctx.remote().push().unwrap_err();

    assert_eq!(err.code, Code::NoRemote, "{}", err.message);
}

#[test]
fn a_push_of_a_branch_from_its_menu_says_the_repository_has_none() {
    let ctx = repo_without_a_remote();

    let err = ctx.remote().push_branch("main").unwrap_err();

    assert_eq!(err.code, Code::NoRemote, "{}", err.message);
}

#[test]
fn a_pull_says_the_repository_has_none() {
    let ctx = repo_without_a_remote();

    let err = ctx.remote().pull(None).unwrap_err();

    assert_eq!(err.code, Code::NoRemote, "{}", err.message);
}

#[test]
fn a_fetch_says_the_repository_has_none() {
    let ctx = repo_without_a_remote();

    let err = ctx.remote().fetch().unwrap_err();

    assert_eq!(err.code, Code::NoRemote, "{}", err.message);
}

#[test]
fn a_push_git_cannot_choose_a_remote_for_has_no_upstream() {
    let ctx = repo_without_a_remote();
    for name in ["fork", "mirror"] {
        ctx.repo().remote(name, "/nowhere/gone.git").unwrap();
    }

    let err = ctx.remote().push().unwrap_err();

    assert_eq!(err.code, Code::NoUpstream, "{}", err.message);
}
