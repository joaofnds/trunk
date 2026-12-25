use super::*;
use crate::test_repo::fixture;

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
