use super::*;
use crate::operation::conflict_stop::Outcome;
use crate::stash;
use crate::test_repo::{add_to_config, by, commit_files, fixture, stage};

/// What the check makes of a remote with `refspecs`, or nothing when it leaves it out.
fn checked(refspecs: &[&str]) -> Option<bool> {
    let (dir, repo) = fixture();
    let mut config = repo.config().unwrap();
    config.set_str("remote.origin.url", "elsewhere").unwrap();
    for refspec in refspecs {
        config
            .set_multivar("remote.origin.fetch", "^none yet$", refspec)
            .unwrap();
    }

    let mut remotes = preflight(dir.path()).unwrap().remotes;
    remotes.pop().map(|remote| remote.writes_only_copies)
}

#[test]
fn a_remote_whose_name_is_not_text_leaves_the_others_to_fetch() {
    let (_dir, repo) = fixture();
    add_to_config(&repo, "[remote \"origin\"]\n\turl = elsewhere\n");
    add_to_config(&repo, b"[remote \"caf\xe9\"]\n\turl = elsewhere\n");

    let remotes = applicable_remotes(&repo).unwrap();

    assert_eq!(remotes, [RemoteName("origin".to_owned())]);
}

#[test]
fn a_remote_the_user_leaves_out_of_every_fetch_is_not_checked() {
    let (_dir, repo) = fixture();
    add_to_config(&repo, "[remote \"origin\"]\n\turl = elsewhere\n");
    add_to_config(
        &repo,
        "[remote \"archive\"]\n\turl = elsewhere\n\tskipFetchAll = true\n",
    );

    let remotes = applicable_remotes(&repo).unwrap();

    assert_eq!(remotes, [RemoteName("origin".to_owned())]);
}

macro_rules! checks {
    ($($name:ident: $refspecs:expr => $checked:expr,)*) => {$(
        #[test]
        fn $name() {
            assert_eq!(checked(&$refspecs), $checked);
        }
    )*};
}

checks! {
    remote_branches_are_copies: ["+refs/heads/*:refs/remotes/origin/*"] => Some(true),
    a_ref_no_side_is_named_for_is_not_written: ["refs/heads/main"] => Some(true),
    a_ref_left_out_is_not_written: ["+refs/heads/*:refs/remotes/origin/*", "^refs/heads/wip/*"] => Some(true),
    notes_beside_remote_branches_may_be_the_users: ["+refs/heads/*:refs/remotes/origin/*", "+refs/notes/*:refs/notes/*"] => Some(false),
    tags_may_be_the_users: ["+refs/tags/*:refs/tags/*"] => Some(false),
    every_branch_is_left_alone: ["+refs/heads/*:refs/heads/*"] => None,
    one_branch_is_left_alone: ["refs/heads/main:refs/heads/main"] => None,
    a_branch_named_without_its_folder_is_left_alone: ["main:main"] => None,
    a_mirror_is_left_alone: ["+refs/*:refs/*"] => None,
    a_branch_beside_remote_branches_is_left_alone: ["+refs/heads/*:refs/remotes/origin/*", "refs/heads/main:refs/heads/main"] => None,
}

#[test]
fn a_stash_whose_conflicts_are_unresolved_is_an_unfinished_operation() {
    let (dir, mut repo) = fixture();
    commit_files(&repo, &[("a.txt", Some("base\n"))]);
    stage(&repo, &[("a.txt", "stashed\n")]);
    let stashed = repo.stash_save(&by("Ann", 100), "", None).unwrap();
    commit_files(&repo, &[("a.txt", Some("committed\n"))]);
    let popped = stash::pop(&mut repo, stashed.into()).unwrap();
    assert_ne!(popped, Outcome::Landed);

    assert!(!preflight(dir.path()).unwrap().clean);
}
