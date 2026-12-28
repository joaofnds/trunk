mod edits;

use edits::{CONFLICTING, FITTED, FITTING, STASHED, named, stashes};

use crate::branch::{check_out, create};
use crate::checkout::commit;
use crate::error::Code;
use crate::operation::mid_operation::has_unmerged_paths;
use crate::stash::save_staged;
use crate::test_repo::checkouts::STASHING_EDITS;
#[cfg(unix)]
use crate::test_repo::checkouts::{FAILING_ONCE_STASHED, NEVER_PUT_BACK, REFUSED_ONCE_STASHED};
use crate::test_repo::histories::{feature_changing_the_last_line_of_a, with_a_moved_submodule};
#[cfg(unix)]
use crate::test_repo::told_of_the_failed_hook;
use crate::test_repo::{ChangedPaths, branch, stage, stage_path};

#[test]
fn an_edit_in_the_way_comes_along() {
    let repository = feature_changing_the_last_line_of_a();
    repository.write("a", FITTING);

    check_out(&repository.repo(), &branch("feature"), STASHING_EDITS).unwrap();

    repository.assert_head_at("feature");
    repository.assert_file_content("a", FITTED);
    assert_eq!(
        repository.changed_paths(),
        ChangedPaths {
            staged: named(&[]),
            unstaged: named(&["a"])
        }
    );
    assert_eq!(stashes(&repository), [""; 0]);
}

#[test]
fn staged_edits_stay_staged() {
    let repository = feature_changing_the_last_line_of_a();
    stage(&repository.repo(), &[("a", FITTING), ("c", "edit")]);

    check_out(&repository.repo(), &branch("feature"), STASHING_EDITS).unwrap();

    assert_eq!(repository.staged_content("a"), FITTED);
    assert_eq!(
        repository.changed_paths(),
        ChangedPaths {
            staged: named(&["a", "c"]),
            unstaged: named(&[])
        }
    );
}

#[test]
fn a_file_edited_since_it_was_staged_keeps_both_edits() {
    let repository = feature_changing_the_last_line_of_a();
    stage(&repository.repo(), &[("a", FITTING)]);
    repository.write("a", FITTING.replace('2', "later edit"));

    check_out(&repository.repo(), &branch("feature"), STASHING_EDITS).unwrap();

    assert_eq!(repository.staged_content("a"), FITTED);
    repository.assert_file_content("a", &FITTED.replace('2', "later edit"));
}

#[test]
fn an_edit_comes_along_to_a_commit() {
    let repository = feature_changing_the_last_line_of_a();
    let feature = repository.id_of("feature");
    repository.write("a", FITTING);

    commit(&repository.repo(), feature, STASHING_EDITS).unwrap();

    assert_eq!(repository.id_of("HEAD"), feature);
    repository.assert_file_content("a", FITTED);
}

#[test]
fn an_edit_comes_along_to_a_new_branch() {
    let repository = feature_changing_the_last_line_of_a();
    let feature = repository.id_of("feature");
    repository.write("a", FITTING);

    create(&repository.repo(), "topic", Some(feature), STASHING_EDITS).unwrap();

    repository.assert_head_at("topic");
    repository.assert_file_content("a", FITTED);
}

#[test]
fn a_file_git_does_not_track_stays_out_of_the_stash() {
    let repository = feature_changing_the_last_line_of_a();
    repository.write("a", FITTING);
    repository.write("new", "untracked");

    let refused = check_out(&repository.repo(), &branch("feature"), STASHING_EDITS).unwrap_err();

    assert_eq!(refused.code, Code::UntrackedInTheWay);
    repository.assert_head_at("main");
    repository.assert_file_content("new", "untracked");
    assert_eq!(
        repository.changed_paths(),
        ChangedPaths {
            staged: named(&[]),
            unstaged: named(&["a", "new"])
        }
    );
}

#[test]
fn a_submodule_git_cannot_stash_is_refused() {
    let repository = with_a_moved_submodule("module");
    stage_path(&repository.repo(), "module");

    let refused = check_out(&repository.repo(), &branch("before"), STASHING_EDITS).unwrap_err();

    assert_eq!(refused.code, Code::DirtyWorkdir);
    assert_eq!(
        refused.message,
        "Checking this out would overwrite your uncommitted changes to module. \
         Git stash leaves them out, so commit them first."
    );
    repository.assert_head_at("main");
    repository.assert_file_staged("module");
}

#[test]
fn an_older_stash_stays_when_git_finds_nothing_to_stash() {
    let repository = with_a_moved_submodule("module");
    stage(&repository.repo(), &[("file.txt", "older edit")]);
    save_staged(&repository.repo(), "Older").unwrap();
    stage_path(&repository.repo(), "module");

    let refused = check_out(&repository.repo(), &branch("before"), STASHING_EDITS).unwrap_err();

    assert_eq!(refused.code, Code::DirtyWorkdir);
    repository.assert_file_content("file.txt", "base");
    assert_eq!(stashes(&repository), ["On main: Older"]);
}

mod when_the_edits_conflict {
    use super::*;

    #[test]
    fn the_branch_is_checked_out_and_the_stash_is_kept() {
        let repository = feature_changing_the_last_line_of_a();
        repository.write("a", CONFLICTING);

        let told = check_out(&repository.repo(), &branch("feature"), STASHING_EDITS).unwrap_err();

        assert_eq!(told.code, Code::AutostashConflict);
        assert_eq!(
            told.message,
            "Checked out, but putting your changes back conflicted. Resolve the conflicts \
             before continuing. Your changes are also saved in the stash."
        );
        repository.assert_head_at("feature");
        assert!(has_unmerged_paths(&repository.repo()).unwrap());
        assert_eq!(stashes(&repository), [STASHED]);
    }

    #[test]
    fn a_staged_one_conflicts_in_the_file_too() {
        let repository = feature_changing_the_last_line_of_a();
        stage(&repository.repo(), &[("a", CONFLICTING)]);

        let told = check_out(&repository.repo(), &branch("feature"), STASHING_EDITS).unwrap_err();

        assert_eq!(told.code, Code::AutostashConflict);
        repository.assert_head_at("feature");
        assert!(has_unmerged_paths(&repository.repo()).unwrap());
        assert_eq!(stashes(&repository), [STASHED]);
    }
}

#[cfg(unix)]
#[test]
fn the_edits_are_back_when_git_refuses_the_switch_after_all() {
    let repository = feature_changing_the_last_line_of_a();
    stage(&repository.repo(), &[("c", "edit")]);
    repository.write("a", FITTING);

    let refused =
        check_out(&repository.repo(), &branch("feature"), REFUSED_ONCE_STASHED).unwrap_err();

    assert_eq!(refused.code, Code::CheckoutError);
    assert_eq!(refused.message, "the disk is full");
    repository.assert_head_at("main");
    repository.assert_file_content("a", FITTING);
    assert_eq!(
        repository.changed_paths(),
        ChangedPaths {
            staged: named(&["c"]),
            unstaged: named(&["a"])
        }
    );
    assert_eq!(stashes(&repository), [""; 0]);
}

#[cfg(unix)]
#[test]
fn says_where_the_edits_are_when_git_fails_once_they_are_stashed() {
    let repository = feature_changing_the_last_line_of_a();
    repository.write("a", FITTING);

    let refused =
        check_out(&repository.repo(), &branch("feature"), FAILING_ONCE_STASHED).unwrap_err();

    assert_eq!(refused.code, Code::CheckoutError);
    assert_eq!(
        refused.message,
        "the disk is full\n\nYour changes are in the stash list as \
         \"autostash while switching to 'feature'\"."
    );
    repository.assert_head_at("main");
    assert_eq!(stashes(&repository), [STASHED]);
}

#[cfg(unix)]
#[test]
fn says_where_the_edits_are_when_they_cannot_be_put_back() {
    let repository = feature_changing_the_last_line_of_a();
    repository.write("a", FITTING);

    let told = check_out(&repository.repo(), &branch("feature"), NEVER_PUT_BACK).unwrap_err();

    assert_eq!(told.code, Code::AutostashConflict);
    assert_eq!(
        told.message,
        "Checked out, but your changes could not be put back. They are in the stash list as \
         \"autostash while switching to 'feature'\". the disk is full"
    );
    repository.assert_head_at("feature");
    assert_eq!(stashes(&repository), [STASHED]);
}

#[cfg(unix)]
#[test]
fn the_edits_are_back_when_the_post_checkout_hook_fails() {
    let repository = feature_changing_the_last_line_of_a();
    repository.write("a", FITTING);
    repository.fail_after_each_checkout();

    let told = check_out(&repository.repo(), &branch("feature"), STASHING_EDITS).unwrap_err();

    assert_eq!(told, told_of_the_failed_hook());
    repository.assert_file_content("a", FITTED);
}
