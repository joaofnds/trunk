use trunk_git::error::Code;

use crate::branches::fixtures::branches::repo_where_feat_changes_a_and_b;
use crate::branches::fixtures::sparse::leave_a_out;
use crate::common::conflicts::conflicted_file_txt;

#[test]
fn a_file_a_sparse_checkout_leaves_out_stays_out() {
    let ctx = repo_where_feat_changes_a_and_b();
    leave_a_out(&ctx);

    ctx.checkout_branch("feat").unwrap();

    ctx.assert_head_at("feat");
    ctx.assert_file_content("b", "feat");
    assert!(!ctx.repo_path().join("a").exists());
    ctx.assert_status_clean();
}

#[test]
fn a_merge_in_progress_is_kept() {
    let ctx = conflicted_file_txt();
    std::fs::write(ctx.repo_path().join("file.txt"), "resolved").unwrap();
    ctx.mark_resolved("file.txt").unwrap();

    let refused = ctx.checkout_branch("feature").unwrap_err();

    assert_eq!(refused.code, Code::CheckoutError);
    ctx.assert_head_at("main");
    assert_eq!(ctx.repo().state(), git2::RepositoryState::Merge);
}

#[test]
fn a_branch_that_is_gone_is_refused() {
    let ctx = repo_where_feat_changes_a_and_b();

    let refused = ctx.checkout_branch("gone").unwrap_err();

    assert_eq!(refused.code, Code::CheckoutError);
    ctx.assert_head_at("main");
}

#[test]
fn a_branch_git_would_read_as_an_option_is_refused() {
    let ctx = repo_where_feat_changes_a_and_b();
    ctx.checkout_branch("feat").unwrap();
    let main = ctx.resolve_ref("main").unwrap();
    let repo = ctx.repo();
    let feat = repo.refname_to_id("refs/heads/feat").unwrap();
    repo.reference("refs/heads/-Cmain", feat, false, "made")
        .unwrap();

    let refused = ctx.checkout_branch("-Cmain").unwrap_err();

    assert_eq!(refused.code, Code::CheckoutError);
    ctx.assert_head_at("feat");
    assert_eq!(ctx.resolve_ref("main").unwrap(), main);
}

mod when_the_post_checkout_hook_fails {
    use super::super::checking_out_a_remote_branch::repo_with_remote_topic;
    use super::*;
    use crate::common::context::TestContext;

    fn assert_told_of_the_hook(refused: &trunk_git::error::TrunkError) {
        assert_eq!(refused.code, Code::PostCheckoutFailed);
        assert_eq!(refused.message, "no git-lfs here");
    }

    fn with_a_failing_hook(ctx: TestContext) -> TestContext {
        ctx.install_hook("post-checkout", "echo 'no git-lfs here' >&2\nexit 2");
        ctx
    }

    #[test]
    fn the_branch_is_checked_out_and_the_hook_is_reported() {
        let ctx = with_a_failing_hook(repo_where_feat_changes_a_and_b());

        let told = ctx.checkout_branch("feat").unwrap_err();

        assert_told_of_the_hook(&told);
        ctx.assert_head_at("feat");
        ctx.assert_file_content("a", "feat");
    }

    #[test]
    fn the_commit_is_checked_out_and_the_hook_is_reported() {
        let ctx = with_a_failing_hook(repo_where_feat_changes_a_and_b());
        let feat = ctx.resolve_ref("feat").unwrap();

        let told = ctx.checkout_commit(&feat).unwrap_err();

        assert_told_of_the_hook(&told);
        ctx.assert_file_content("a", "feat");
    }

    #[test]
    fn a_new_branch_still_tracks_its_remote_branch() {
        let ctx = with_a_failing_hook(repo_with_remote_topic("origin"));

        let told = ctx
            .checkout_remote_branch("refs/remotes/origin/topic")
            .unwrap_err();

        assert_told_of_the_hook(&told);
        ctx.assert_head_at("topic");
        let repo = ctx.repo();
        let upstream = repo.branch_upstream_name("refs/heads/topic").unwrap();
        assert_eq!(upstream.as_str(), Ok("refs/remotes/origin/topic"));
    }

    #[test]
    fn a_refusal_is_still_a_refusal() {
        let ctx = with_a_failing_hook(repo_where_feat_changes_a_and_b());
        std::fs::write(ctx.repo_path().join("a"), "edit").unwrap();

        let refused = ctx.checkout_branch("feat").unwrap_err();

        assert_eq!(refused.code, Code::DirtyWorkdir);
        ctx.assert_head_at("main");
    }
}
