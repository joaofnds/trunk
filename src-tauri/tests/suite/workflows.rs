//! Runs of commands as a user strings them together. Each command has a suite of its own,
//! and these hold what one leaves for the next.

use std::path::Path;

use crate::common::conflicts::conflicted_file_txt;
use crate::common::context::TestContext;
use trunk_git::error::Code;
use trunk_lib::operation::in_progress::OperationType;
use trunk_lib::operation::merge::MergeBeginResult;

fn one_commit() -> TestContext {
    TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build()
}

/// `main` checked out, with `feature` on the same commit.
fn two_branches() -> TestContext {
    TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .build()
}

/// `feature` checked out beside `main`, one commit each off a shared one, both changing
/// `file.txt`.
fn feature_diverged_from_main() -> TestContext {
    TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("Feature commit")
        .build()
}

fn write(ctx: &TestContext, path: &str, content: &str) {
    std::fs::write(ctx.repo_path().join(path), content).unwrap();
}

fn commit_file(ctx: &TestContext, path: &str) {
    write(ctx, path, "work");
    ctx.stage_file(path).unwrap();
    ctx.create_commit(&format!("Add {path}"), None).unwrap();
}

fn head(ctx: &TestContext) -> git2::Oid {
    ctx.repo().head().unwrap().target().unwrap()
}

fn operation(ctx: &TestContext) -> OperationType {
    ctx.get_operation_state().op_type
}

mod committing {
    use super::*;

    #[test]
    fn an_edited_file_is_staged_and_committed() {
        let ctx = one_commit();

        write(&ctx, "README.md", "updated content");
        ctx.assert_file_unstaged("README.md");
        ctx.stage_file("README.md").unwrap();
        ctx.assert_file_staged("README.md");
        ctx.create_commit("Update readme", None).unwrap();

        ctx.assert_status_clean();
        ctx.assert_head_message("Update readme");
        ctx.assert_commit_count(2);
    }

    #[test]
    fn a_change_moves_between_the_unstaged_and_the_staged_diff() {
        let ctx = one_commit();
        let changed_files = |ctx: &TestContext| {
            (
                ctx.diff_unstaged("README.md").unwrap().len(),
                ctx.diff_staged("README.md").unwrap().len(),
            )
        };

        write(&ctx, "README.md", "updated content");
        assert_eq!(changed_files(&ctx), (1, 0));
        ctx.stage_file("README.md").unwrap();
        assert_eq!(changed_files(&ctx), (0, 1));
        ctx.unstage_file("README.md").unwrap();

        assert_eq!(changed_files(&ctx), (1, 0));
    }

    #[test]
    fn redo_brings_back_the_undone_commit_and_keeps_what_was_staged_since() {
        let ctx = one_commit();
        commit_file(&ctx, "second.txt");
        let undone = head(&ctx);

        let undo = ctx.undo_commit().unwrap();
        ctx.assert_head_message("Initial commit");
        write(&ctx, "NOTES.md", "later");
        ctx.stage_file("NOTES.md").unwrap();
        ctx.redo_commit(undo).unwrap();

        assert_eq!(head(&ctx), undone);
        let index = ctx.repo().index().unwrap();
        assert!(index.get_path(Path::new("NOTES.md"), 0).is_some());
    }

    #[test]
    fn a_stash_comes_back_after_a_visit_to_another_branch() {
        let ctx = two_branches();
        write(&ctx, "README.md", "modified content");
        ctx.stage_file("README.md").unwrap();

        ctx.stash_save("work in progress").unwrap();
        ctx.assert_status_clean();
        ctx.checkout_branch("feature").unwrap();
        ctx.checkout_branch("main").unwrap();
        ctx.stash_pop(ctx.top_stash_oid()).unwrap();

        ctx.assert_file_content("README.md", "modified content");
        assert_eq!(ctx.list_stashes().unwrap().len(), 0);
    }
}

mod branching {
    use super::*;

    /// `main` checked out behind `feature`, which adds `feature.txt`.
    fn main_behind_feature() -> TestContext {
        let ctx = one_commit();
        ctx.create_branch("feature", None).unwrap();
        commit_file(&ctx, "feature.txt");
        ctx.checkout_branch("main").unwrap();
        ctx
    }

    #[test]
    fn a_branch_main_moved_away_from_merges_with_a_commit() {
        let ctx = main_behind_feature();
        commit_file(&ctx, "main.txt");

        let MergeBeginResult::Ready { message } = ctx.merge_branch_begin("feature").unwrap() else {
            panic!("expected a clean merge waiting for its message");
        };
        ctx.merge_continue(&message).unwrap();

        ctx.assert_head_at("main");
        ctx.assert_file_content("feature.txt", "work");
        ctx.assert_commit_count(4);
    }

    #[test]
    fn a_branch_ahead_of_main_merges_by_fast_forward() {
        let ctx = main_behind_feature();

        let result = ctx.merge_branch_begin("feature").unwrap();

        assert!(matches!(result, MergeBeginResult::FastForwarded));
        assert_eq!(operation(&ctx), OperationType::None);
        ctx.assert_file_content("feature.txt", "work");
        ctx.assert_commit_count(2);
    }

    #[test]
    fn a_commit_is_cherry_picked_from_another_branch() {
        let ctx = main_behind_feature();

        ctx.cherry_pick(&ctx.resolve_ref("feature").unwrap())
            .unwrap();

        ctx.assert_head_at("main");
        ctx.assert_file_content("feature.txt", "work");
        ctx.assert_commit_count(2);
    }

    #[test]
    fn the_refs_follow_a_tag_and_a_branch_as_they_come_and_go() {
        let ctx = two_branches();
        let listed = |ctx: &TestContext| {
            let refs = ctx.list_refs().unwrap();
            let branches: Vec<String> = refs.local.into_iter().map(|branch| branch.name).collect();
            let tags: Vec<String> = refs.tags.into_iter().map(|tag| tag.short_name).collect();
            (branches.join(" "), tags.join(" "))
        };

        ctx.create_tag(&head(&ctx).to_string(), "v1.0", "Release v1.0")
            .unwrap();
        assert_eq!(listed(&ctx), ("feature main".to_owned(), "v1.0".to_owned()));
        ctx.delete_branch("feature").unwrap();
        ctx.delete_tag("v1.0").unwrap();

        assert_eq!(listed(&ctx), ("main".to_owned(), String::new()));
    }
}

mod when_a_conflict_stops_the_operation {
    use super::*;

    #[test]
    fn a_resolved_merge_is_committed() {
        let ctx = conflicted_file_txt();
        assert_eq!(operation(&ctx), OperationType::Merge);

        write(&ctx, "file.txt", "resolved content");
        ctx.mark_resolved("file.txt").unwrap();
        ctx.merge_continue("Merge commit").unwrap();

        assert_eq!(operation(&ctx), OperationType::None);
        ctx.assert_status_clean();
        ctx.assert_head_message("Merge commit");
    }

    #[test]
    fn an_aborted_merge_leaves_the_branch_as_it_was() {
        let ctx = conflicted_file_txt();

        ctx.merge_abort().unwrap();

        assert_eq!(operation(&ctx), OperationType::None);
        ctx.assert_head_at("main");
        ctx.assert_file_content("file.txt", "main content");
    }

    #[test]
    fn a_rebase_that_skips_the_commit_ends_on_the_other_branch() {
        let ctx = feature_diverged_from_main();
        ctx.rebase_branch("main").unwrap();
        assert_eq!(operation(&ctx), OperationType::Rebase);

        ctx.rebase_skip().unwrap();

        assert_eq!(operation(&ctx), OperationType::None);
        ctx.assert_head_at("feature");
        ctx.assert_file_content("file.txt", "main content");
    }

    #[test]
    fn an_aborted_rebase_leaves_the_branch_as_it_was() {
        let ctx = feature_diverged_from_main();
        ctx.rebase_branch("main").unwrap();
        assert_eq!(operation(&ctx), OperationType::Rebase);

        ctx.rebase_abort().unwrap();

        assert_eq!(operation(&ctx), OperationType::None);
        ctx.assert_head_at("feature");
        ctx.assert_file_content("file.txt", "feature content");
    }

    #[test]
    fn a_cherry_pick_waits_for_the_resolution() {
        let ctx = feature_diverged_from_main();

        let error = ctx
            .cherry_pick(&ctx.resolve_ref("main").unwrap())
            .unwrap_err();

        assert_eq!(error.code, Code::ConflictState);
        assert_eq!(operation(&ctx), OperationType::CherryPick);
    }
}

mod searching {
    use super::*;

    fn matches(query: &str) -> usize {
        let mut ctx = TestContext::builder()
            .with_file("README.md", "init")
            .with_commit("Initial setup")
            .with_file("feature.txt", "feature")
            .with_commit("Add feature X")
            .with_file("bugfix.txt", "fix")
            .with_commit("Fix bug in Y")
            .build();
        ctx.populate_cache();

        ctx.search_commits(query).len()
    }

    #[test]
    fn a_word_of_the_summary_finds_its_commit() {
        assert_eq!(matches("feature"), 1);
    }

    #[test]
    fn an_authors_name_finds_every_commit_they_wrote() {
        assert_eq!(matches("Test User"), 3);
    }
}
