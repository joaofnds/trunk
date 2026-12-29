mod commits;
mod histories;

use std::path::Path;

use trunk_git::operation::conflict_stop::Outcome;
use trunk_git::operation::in_progress::OperationKind;
use trunk_git::operation::merge::MergeBeginResult;
use trunk_git::test_repo::head_commit;

use crate::common::conflicts::conflicted_file_txt;
use crate::common::context::TestContext;
use commits::commit_file;
use histories::{feature_diverged_from_main, one_commit, two_branches};

mod committing {
    use super::*;

    #[test]
    fn an_edited_file_is_staged_and_committed() {
        let context = one_commit();

        context.write("README.md", "updated content");
        context.assert_file_unstaged("README.md");
        context.stage_file("README.md").unwrap();
        context.assert_file_staged("README.md");
        context.create_commit("Update readme", None).unwrap();

        context.assert_status_clean();
        context.assert_head_message("Update readme");
        context.assert_commit_count(2);
    }

    #[test]
    fn a_change_moves_between_the_unstaged_and_the_staged_diff() {
        let context = one_commit();
        let changed = |context: &TestContext| {
            (
                context.has_unstaged_diff("README.md"),
                context.has_staged_diff("README.md"),
            )
        };

        context.write("README.md", "updated content");
        assert_eq!(changed(&context), (true, false));
        context.stage_file("README.md").unwrap();
        assert_eq!(changed(&context), (false, true));
        context.unstage_file("README.md").unwrap();

        assert_eq!(changed(&context), (true, false));
    }

    #[test]
    fn redo_brings_back_the_undone_commit_and_keeps_what_was_staged_since() {
        let context = one_commit();
        commit_file(&context, "second.txt");
        let undone = head_commit(&context.repo());

        let undo = context.undo_commit().unwrap();
        context.assert_head_message("Initial commit");
        context.write("NOTES.md", "later");
        context.stage_file("NOTES.md").unwrap();
        context.redo_commit(undo).unwrap();

        assert_eq!(head_commit(&context.repo()), undone);
        let index = context.repo().index().unwrap();
        assert!(index.get_path(Path::new("NOTES.md"), 0).is_some());
    }

    #[test]
    fn a_stash_comes_back_after_a_visit_to_another_branch() {
        let context = two_branches();
        context.write("README.md", "modified content");
        context.stage_file("README.md").unwrap();

        context.stash_save("work in progress").unwrap();
        context.assert_status_clean();
        context.checkout_branch("feature").unwrap();
        context.checkout_branch("main").unwrap();
        context.stash_pop(context.top_stash_oid()).unwrap();

        context.assert_file_content("README.md", "modified content");
        assert_eq!(context.list_stashes().unwrap().len(), 0);
    }
}

mod branching {
    use super::histories::main_behind_feature;
    use super::*;

    #[test]
    fn a_branch_main_moved_away_from_merges_with_a_commit() {
        let context = main_behind_feature();
        commit_file(&context, "main.txt");

        let MergeBeginResult::Ready { message } = context.merge_branch_begin("feature").unwrap()
        else {
            panic!("expected a clean merge waiting for its message");
        };

        context.merge_continue(&message).unwrap();

        context.assert_head_at("main");
        context.assert_file_content("feature.txt", "work");
        context.assert_commit_count(4);
    }

    #[test]
    fn a_branch_ahead_of_main_merges_by_fast_forward() {
        let context = main_behind_feature();

        let result = context.merge_branch_begin("feature").unwrap();

        assert!(matches!(result, MergeBeginResult::FastForwarded));
        assert_eq!(context.operation_under_way(), None);
        context.assert_file_content("feature.txt", "work");
        context.assert_commit_count(2);
    }

    #[test]
    fn a_commit_is_cherry_picked_from_another_branch() {
        let context = main_behind_feature();

        context
            .cherry_pick(&context.resolve_ref("feature").unwrap())
            .unwrap();

        context.assert_head_at("main");
        context.assert_file_content("feature.txt", "work");
        context.assert_commit_count(2);
    }

    #[test]
    fn the_refs_follow_a_tag_and_a_branch_as_they_come_and_go() {
        let context = two_branches();
        let listed = |context: &TestContext| {
            let refs = context.list_refs().unwrap();
            let branches: Vec<String> = refs
                .local
                .iter()
                .map(|branch| branch.name.to_string())
                .collect();
            let tags: Vec<String> = refs.tags.into_iter().map(|tag| tag.short_name).collect();

            (branches.join(" "), tags.join(" "))
        };

        context
            .create_tag(
                &head_commit(&context.repo()).to_string(),
                "v1.0",
                "Release v1.0",
            )
            .unwrap();
        assert_eq!(
            listed(&context),
            ("feature main".to_owned(), "v1.0".to_owned())
        );
        context.delete_branch("feature").unwrap();
        context.delete_tag("v1.0").unwrap();

        assert_eq!(listed(&context), ("main".to_owned(), String::new()));
    }
}

mod when_a_conflict_stops_the_operation {
    use super::*;

    #[test]
    fn a_resolved_merge_is_committed() {
        let context = conflicted_file_txt();
        assert_eq!(context.operation_under_way(), Some(OperationKind::Merge));

        context.write("file.txt", "resolved content");
        context.mark_resolved("file.txt").unwrap();
        context.merge_continue("Merge commit").unwrap();

        assert_eq!(context.operation_under_way(), None);
        context.assert_status_clean();
        context.assert_head_message("Merge commit");
    }

    #[test]
    fn an_aborted_merge_leaves_the_branch_as_it_was() {
        let context = conflicted_file_txt();

        context.merge_abort().unwrap();

        assert_eq!(context.operation_under_way(), None);
        context.assert_head_at("main");
        context.assert_file_content("file.txt", "main content");
    }

    #[test]
    fn a_rebase_that_skips_the_commit_ends_on_the_other_branch() {
        let context = feature_diverged_from_main();
        context.rebase_branch("main").unwrap();
        assert_eq!(context.operation_under_way(), Some(OperationKind::Rebase));

        context.rebase_skip().unwrap();

        assert_eq!(context.operation_under_way(), None);
        context.assert_head_at("feature");
        context.assert_file_content("file.txt", "main content");
    }

    #[test]
    fn an_aborted_rebase_leaves_the_branch_as_it_was() {
        let context = feature_diverged_from_main();
        context.rebase_branch("main").unwrap();
        assert_eq!(context.operation_under_way(), Some(OperationKind::Rebase));

        context.rebase_abort().unwrap();

        assert_eq!(context.operation_under_way(), None);
        context.assert_head_at("feature");
        context.assert_file_content("file.txt", "feature content");
    }

    #[test]
    fn a_cherry_pick_waits_for_the_resolution() {
        let context = feature_diverged_from_main();

        let picked = context
            .cherry_pick(&context.resolve_ref("main").unwrap())
            .unwrap();

        assert!(matches!(picked, Outcome::Stopped(_)));
        assert_eq!(
            context.operation_under_way(),
            Some(OperationKind::CherryPick)
        );
    }
}
