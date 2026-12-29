use trunk_git::error::Code;

use crate::remote::fixtures::repo::repo_without_a_remote;

#[test]
fn a_push_says_the_repository_has_none() {
    let context = repo_without_a_remote();

    let error = context.remote().push().unwrap_err();

    assert_eq!(error.code, Code::NoRemote, "{}", error.message);
}

#[test]
fn a_push_of_a_branch_from_its_menu_says_the_repository_has_none() {
    let context = repo_without_a_remote();

    let error = context.remote().push_branch("main").unwrap_err();

    assert_eq!(error.code, Code::NoRemote, "{}", error.message);
}

#[test]
fn a_pull_says_the_repository_has_none() {
    let context = repo_without_a_remote();

    let error = context.remote().pull(None).unwrap_err();

    assert_eq!(error.code, Code::NoRemote, "{}", error.message);
}

#[test]
fn a_fetch_says_the_repository_has_none() {
    let context = repo_without_a_remote();

    let error = context.remote().fetch().unwrap_err();

    assert_eq!(error.code, Code::NoRemote, "{}", error.message);
}

#[test]
fn a_push_git_cannot_choose_a_remote_for_has_no_upstream() {
    let context = repo_without_a_remote();
    for name in ["fork", "mirror"] {
        context.repo().remote(name, "/nowhere/gone.git").unwrap();
    }

    let error = context.remote().push().unwrap_err();

    assert_eq!(error.code, Code::NoUpstream, "{}", error.message);
}
