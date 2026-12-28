mod fixtures;
mod submodules;

use git2::RepositoryState;

use super::check_out;
use crate::error::Code;
use crate::test_repo::checkouts::REFUSING_EDITS;
use crate::test_repo::histories::{feature_changing_a_and_b, with_topic_on};
use crate::test_repo::stops::merge_stopped_on_a_conflict;
use crate::test_repo::{TestRepository, branch, git, stage};

#[test]
fn writes_the_branchs_files_and_carries_an_edit_it_does_not_touch() {
    let repository = feature_changing_a_and_b();
    repository.write("c", "edit");

    check_out(&repository.repo(), &branch("feature"), REFUSING_EDITS).unwrap();

    repository.assert_head_at("feature");
    repository.assert_file_content("a", "feature");
    repository.assert_file_content("c", "edit");
}

#[test]
fn an_edit_the_branch_would_overwrite_is_refused() {
    let repository = feature_changing_a_and_b();
    repository.write("a", "edit");

    let refused = check_out(&repository.repo(), &branch("feature"), REFUSING_EDITS).unwrap_err();

    assert_eq!(refused.code, Code::DirtyWorkdir);
    repository.assert_head_at("main");
    repository.assert_file_content("a", "edit");
}

#[test]
fn a_file_a_sparse_checkout_leaves_out_stays_out() {
    let repository = feature_changing_a_and_b();
    let all_but_a = ["sparse-checkout", "set", "--no-cone", "/*", "!/a"];
    git(repository.repo_path(), &all_but_a);

    check_out(&repository.repo(), &branch("feature"), REFUSING_EDITS).unwrap();

    repository.assert_head_at("feature");
    repository.assert_file_content("b", "feature");
    assert!(!repository.repo_path().join("a").exists());
    repository.assert_status_clean();
}

#[test]
fn a_merge_in_progress_is_kept() {
    let repository = merge_stopped_on_a_conflict();
    stage(&repository.repo(), &[("file.txt", "resolved")]);

    let refused = check_out(&repository.repo(), &branch("feature"), REFUSING_EDITS).unwrap_err();

    assert_eq!(refused.code, Code::CheckoutError);
    repository.assert_head_at("main");
    assert_eq!(repository.repo().state(), RepositoryState::Merge);
}

#[test]
fn a_branch_that_is_gone_is_refused() {
    let repository = feature_changing_a_and_b();

    let refused = check_out(&repository.repo(), &branch("gone"), REFUSING_EDITS).unwrap_err();

    assert_eq!(refused.code, Code::CheckoutError);
    repository.assert_head_at("main");
}

#[test]
fn a_branch_only_a_remote_has_is_refused() {
    let repository = with_topic_on("origin");

    let refused = check_out(&repository.repo(), &branch("topic"), REFUSING_EDITS).unwrap_err();

    assert_eq!(refused.code, Code::CheckoutError);
    repository.assert_head_at("main");
    repository.assert_branch_not_exists("topic");
}

#[test]
fn a_branch_git_would_read_as_an_option_is_refused() {
    let repository = TestRepository::builder()
        .with_two_branches_changing("file.txt")
        .checkout("feature")
        .build();
    let main = repository.id_of("main");
    let feature = repository.id_of("feature");
    repository
        .repo()
        .reference("refs/heads/-Cmain", feature.oid(), false, "made")
        .unwrap();

    let refused = check_out(&repository.repo(), &branch("-Cmain"), REFUSING_EDITS).unwrap_err();

    assert_eq!(refused.code, Code::CheckoutError);
    repository.assert_head_at("feature");
    assert_eq!(repository.id_of("main"), main);
}

mod when_a_worktree_has_the_branch {
    use std::fs;

    use super::*;
    use crate::test_repo::branch_checked_out_in;

    #[test]
    fn another_ones_is_refused_naming_where_it_is() {
        let repository = feature_changing_a_and_b();
        let holder = repository.add_linked_worktree("wt", "feature");

        let refused =
            check_out(&repository.repo(), &branch("feature"), REFUSING_EDITS).unwrap_err();

        assert_eq!(refused.code, Code::BranchInWorktree);
        assert_eq!(
            refused.message,
            format!(
                "feature is checked out in the worktree at {}, so this one was left as it was",
                holder.display()
            )
        );
        repository.assert_head_at("main");
        repository.assert_file_content("a", "base");
    }

    #[test]
    fn one_a_linked_worktree_is_bisecting_from_is_refused() {
        let repository = feature_changing_a_and_b();
        repository.add_linked_worktree("wt", "feature");
        let records = repository.worktree_records("wt");
        let feature = repository.id_of("feature");
        fs::write(records.join("HEAD"), format!("{feature}\n")).unwrap();
        fs::write(records.join("BISECT_START"), "feature\n").unwrap();

        let refused =
            check_out(&repository.repo(), &branch("feature"), REFUSING_EDITS).unwrap_err();

        assert_eq!(refused.code, Code::BranchInWorktree);
        repository.assert_head_at("main");
        repository.assert_file_content("a", "base");
    }

    #[test]
    fn the_main_worktrees_is_refused_in_a_linked_one() {
        let repository = feature_changing_a_and_b();
        let linked = repository.add_linked_worktree("wt", "feature");
        let from_linked = git2::Repository::open(&linked).unwrap();

        let refused = check_out(&from_linked, &branch("main"), REFUSING_EDITS).unwrap_err();

        assert_eq!(refused.code, Code::BranchInWorktree);
        assert_eq!(branch_checked_out_in(&linked), "feature");
        assert_eq!(fs::read_to_string(linked.join("a")).unwrap(), "feature");
    }

    #[test]
    fn its_own_is_checked_out_again() {
        let repository = feature_changing_a_and_b();
        let linked = repository.add_linked_worktree("wt", "feature");
        let from_linked = git2::Repository::open(&linked).unwrap();

        check_out(&repository.repo(), &branch("main"), REFUSING_EDITS).unwrap();
        check_out(&from_linked, &branch("feature"), REFUSING_EDITS).unwrap();

        repository.assert_head_at("main");
        assert_eq!(branch_checked_out_in(&linked), "feature");
    }
}

mod when_the_post_checkout_hook_fails {
    use super::*;
    use crate::test_repo::told_of_the_failed_hook;

    #[test]
    fn the_branch_is_checked_out_and_the_hook_is_reported() {
        let repository = feature_changing_a_and_b();
        repository.fail_after_each_checkout();

        let told = check_out(&repository.repo(), &branch("feature"), REFUSING_EDITS).unwrap_err();

        assert_eq!(told, told_of_the_failed_hook());
        repository.assert_head_at("feature");
        repository.assert_file_content("a", "feature");
    }

    #[test]
    fn a_refusal_is_still_a_refusal() {
        let repository = feature_changing_a_and_b();
        repository.fail_after_each_checkout();
        repository.write("a", "edit");

        let refused =
            check_out(&repository.repo(), &branch("feature"), REFUSING_EDITS).unwrap_err();

        assert_eq!(refused.code, Code::DirtyWorkdir);
        repository.assert_head_at("main");
    }
}

mod when_another_writer_runs_meanwhile {
    use super::*;
    use crate::test_repo::unstage_everything;

    #[test]
    fn carries_the_file_it_staged_first() {
        let repository = feature_changing_a_and_b();

        repository
            .act_while_another_writer_stages("d", || {
                check_out(&repository.repo(), &branch("feature"), REFUSING_EDITS)
            })
            .unwrap();

        repository.assert_head_at("feature");
        assert_eq!(repository.paths_staged_over_head(), ["d"]);
    }

    #[test]
    fn moves_head_before_it_reads_it() {
        let repository = feature_changing_a_and_b();

        repository
            .act_then_another_writer_at_release(
                |repo| unstage_everything(repo),
                || check_out(&repository.repo(), &branch("feature"), REFUSING_EDITS),
            )
            .unwrap();

        assert_eq!(repository.paths_staged_over_head(), Vec::<String>::new());
    }
}
