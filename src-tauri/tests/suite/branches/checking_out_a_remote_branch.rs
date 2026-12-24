use trunk_git::error::Code;

use crate::branches::fixtures::branches::repo_where_feat_changes_a_and_b;
use crate::branches::fixtures::locks::lock_config;
use crate::common::context::TestContext;

/// `repo_where_feat_changes_a_and_b`, with `remote` holding branch `topic` at
/// `feat`'s commit and no local `topic`.
pub(super) fn repo_with_remote_topic(remote: &str) -> TestContext {
    let ctx = repo_where_feat_changes_a_and_b();
    let repo = ctx.repo();
    repo.remote(remote, "file:///nowhere").unwrap();
    let feat = repo.revparse_single("feat").unwrap().id();
    repo.reference(
        &format!("refs/remotes/{remote}/topic"),
        feat,
        false,
        "fetch",
    )
    .unwrap();
    drop(repo);
    ctx
}

pub(super) fn tip(ctx: &TestContext, refname: &str) -> git2::Oid {
    ctx.repo().revparse_single(refname).unwrap().id()
}

fn upstream(ctx: &TestContext, branch: &str) -> Option<String> {
    let repo = ctx.repo();
    let branch = repo.find_branch(branch, git2::BranchType::Local).unwrap();
    branch
        .upstream()
        .ok()
        .and_then(|upstream| upstream.name().ok().flatten().map(str::to_owned))
}

fn local_branches(ctx: &TestContext) -> Vec<String> {
    let mut names: Vec<String> = ctx
        .list_refs()
        .unwrap()
        .local
        .into_iter()
        .map(|branch| branch.name)
        .collect();
    names.sort();
    names
}

#[test]
fn creates_a_local_branch_tracking_it_and_keeps_an_unrelated_edit() {
    let ctx = repo_with_remote_topic("origin");
    std::fs::write(ctx.repo_path().join("c"), "edit").unwrap();

    ctx.checkout_remote_branch("refs/remotes/origin/topic")
        .unwrap();

    ctx.assert_head_at("topic");
    assert_eq!(tip(&ctx, "topic"), tip(&ctx, "feat"));
    assert_eq!(upstream(&ctx, "topic").as_deref(), Some("origin/topic"));
    ctx.assert_file_content("a", "feat");
    ctx.assert_file_content("c", "edit");
}

#[test]
fn tracks_the_remote_branch_past_a_local_branch_and_a_tag_of_its_short_name() {
    let ctx = repo_with_remote_topic("origin");
    {
        let repo = ctx.repo();
        let main = repo.head().unwrap().peel_to_commit().unwrap();
        repo.branch("origin/topic", &main, false).unwrap();
        repo.tag_lightweight("origin/topic", main.as_object(), false)
            .unwrap();
    }

    ctx.checkout_remote_branch("refs/remotes/origin/topic")
        .unwrap();

    assert_eq!(tip(&ctx, "refs/heads/topic"), tip(&ctx, "refs/heads/feat"));
    assert_eq!(upstream(&ctx, "topic").as_deref(), Some("origin/topic"));
}

#[test]
fn names_the_local_branch_after_the_remote_prefix_when_the_remote_name_holds_a_slash() {
    let ctx = repo_with_remote_topic("my/fork");

    let name = ctx
        .checkout_remote_branch("refs/remotes/my/fork/topic")
        .unwrap();

    assert_eq!(name.as_str(), "topic");
    ctx.assert_head_at("topic");
    assert_eq!(upstream(&ctx, "topic").as_deref(), Some("my/fork/topic"));
}

/// `repo_where_feat_changes_a_and_b`, with remote `remote` fetching through
/// `fetch` and its tracking ref `tracking` at `feat`'s commit.
pub(super) fn repo_with_remote_fetching(remote: &str, fetch: &str, tracking: &str) -> TestContext {
    let ctx = repo_where_feat_changes_a_and_b();
    let repo = ctx.repo();
    repo.remote_with_fetch(remote, "file:///nowhere", fetch)
        .unwrap();
    let feat = repo.revparse_single("feat").unwrap().id();
    repo.reference(tracking, feat, false, "fetch").unwrap();
    drop(repo);
    ctx
}

fn merge_config(ctx: &TestContext, branch: &str) -> String {
    ctx.repo()
        .config()
        .unwrap()
        .snapshot()
        .unwrap()
        .get_str(&format!("branch.{branch}.merge"))
        .unwrap()
        .to_owned()
}

/// git maps the tracking ref back through the fetch refspec, so the upstream names
/// the branch on the remote, not one guessed from the local name.
#[test]
fn tracks_the_remote_branch_a_renaming_refspec_fetched() {
    let ctx = repo_with_remote_fetching(
        "origin",
        "+refs/heads/team/*:refs/remotes/origin/*",
        "refs/remotes/origin/topic",
    );

    let name = ctx
        .checkout_remote_branch("refs/remotes/origin/topic")
        .unwrap();

    assert_eq!(name.as_str(), "topic");
    assert_eq!(merge_config(&ctx, "topic"), "refs/heads/team/topic");
    assert_eq!(upstream(&ctx, "topic").as_deref(), Some("origin/topic"));
}

#[test]
fn names_the_branch_from_a_tracking_namespace_the_remote_is_not_named_after() {
    let ctx = repo_with_remote_fetching(
        "up",
        "+refs/heads/*:refs/remotes/upstream/*",
        "refs/remotes/upstream/topic",
    );

    let name = ctx
        .checkout_remote_branch("refs/remotes/upstream/topic")
        .unwrap();

    assert_eq!(name.as_str(), "topic");
    ctx.assert_head_at("topic");
    assert_eq!(merge_config(&ctx, "topic"), "refs/heads/topic");
    assert_eq!(upstream(&ctx, "topic").as_deref(), Some("upstream/topic"));
}

#[test]
fn tracks_the_remote_branch_of_a_fetch_destination_written_without_refs() {
    let ctx = repo_with_remote_fetching(
        "short",
        "+refs/heads/*:remotes/short/*",
        "refs/remotes/short/topic",
    );

    let name = ctx
        .checkout_remote_branch("refs/remotes/short/topic")
        .unwrap();

    assert_eq!(name.as_str(), "topic");
    ctx.assert_head_at("topic");
    assert_eq!(merge_config(&ctx, "topic"), "refs/heads/topic");
    assert_eq!(upstream(&ctx, "topic").as_deref(), Some("short/topic"));
}

#[test]
fn refuses_an_edit_the_remote_branch_would_overwrite_and_creates_nothing() {
    let ctx = repo_with_remote_topic("origin");
    std::fs::write(ctx.repo_path().join("a"), "edit").unwrap();

    let err = ctx
        .checkout_remote_branch("refs/remotes/origin/topic")
        .unwrap_err();

    assert_eq!(err.code, Code::DirtyWorkdir);
    ctx.assert_branch_not_exists("topic");
    ctx.assert_head_at("main");
    ctx.assert_file_content("a", "edit");
    let config = ctx.repo().config().unwrap().snapshot().unwrap();
    assert_eq!(
        config.get_str("branch.topic.remote").unwrap_err().code(),
        git2::ErrorCode::NotFound
    );
    assert_eq!(
        config.get_str("branch.topic.merge").unwrap_err().code(),
        git2::ErrorCode::NotFound
    );
}

#[test]
fn creates_nothing_when_the_upstream_will_not_save() {
    let ctx = repo_with_remote_topic("origin");
    let branches = local_branches(&ctx);
    let locked = lock_config(&ctx);

    let refused = ctx
        .checkout_remote_branch("refs/remotes/origin/topic")
        .unwrap_err();

    drop(locked);
    assert_eq!(refused.code, Code::GitLocked);
    assert_eq!(local_branches(&ctx), branches);
    ctx.assert_head_at("main");
}

#[test]
fn replaces_the_upstream_an_earlier_branch_of_that_name_left() {
    let ctx = repo_with_remote_topic("origin");
    {
        let mut config = ctx.repo().config().unwrap();
        config
            .set_multivar("branch.topic.merge", "^$", "refs/heads/old")
            .unwrap();
        config
            .set_multivar("branch.topic.merge", "^$", "refs/heads/older")
            .unwrap();
        config.set_str("branch.topic.rebase", "true").unwrap();
    }

    ctx.checkout_remote_branch("refs/remotes/origin/topic")
        .unwrap();

    assert_eq!(upstream(&ctx, "topic").as_deref(), Some("origin/topic"));
    let config = ctx.repo().config().unwrap();
    assert!(config.get_bool("branch.topic.rebase").unwrap());
}

#[test]
fn refuses_a_short_name_and_creates_nothing() {
    let ctx = repo_with_remote_topic("origin");

    let err = ctx.checkout_remote_branch("origin/topic").unwrap_err();

    assert_eq!(err.code, Code::NotARemoteBranch);
    ctx.assert_branch_not_exists("topic");
    ctx.assert_head_at("main");
}

mod when_a_local_branch_has_its_name {
    use super::*;

    fn repo_with_local_topic_at(start: &str) -> TestContext {
        let ctx = repo_with_remote_topic("origin");
        {
            let repo = ctx.repo();
            let commit = repo
                .revparse_single(start)
                .unwrap()
                .peel_to_commit()
                .unwrap();
            repo.branch("topic", &commit, false).unwrap();
        }
        ctx
    }

    #[test]
    fn checks_out_the_local_branch_where_it_is() {
        let ctx = repo_with_local_topic_at("main");
        let main = tip(&ctx, "main");
        let before = local_branches(&ctx);

        ctx.checkout_remote_branch("refs/remotes/origin/topic")
            .unwrap();

        ctx.assert_head_at("topic");
        assert_eq!(tip(&ctx, "topic"), main);
        assert_eq!(local_branches(&ctx), before);
    }

    #[test]
    fn refuses_a_local_branch_a_linked_worktree_holds_before_touching_files() {
        let ctx = repo_with_local_topic_at("feat");
        ctx.add_linked_worktree("wt", "topic");

        let err = ctx
            .checkout_remote_branch("refs/remotes/origin/topic")
            .unwrap_err();

        assert_eq!(err.code, Code::BranchInWorktree);
        ctx.assert_head_at("main");
        ctx.assert_file_content("a", "base");
    }

    #[test]
    fn refuses_an_edit_the_local_branch_would_overwrite() {
        let ctx = repo_with_local_topic_at("feat");
        std::fs::write(ctx.repo_path().join("a"), "edit").unwrap();

        let err = ctx
            .checkout_remote_branch("refs/remotes/origin/topic")
            .unwrap_err();

        assert_eq!(err.code, Code::DirtyWorkdir);
        ctx.assert_head_at("main");
        ctx.assert_file_content("a", "edit");
    }
}
