mod common;

use common::context::TestContext;
use std::path::Path;
use trunk_git::branch_name::BranchName;
use trunk_git::error::Code;
use trunk_git::pull_safety::PullSafetyCopy;
use trunk_git::remote_name::RemoteName;
use trunk_git::repository::has_unmerged_paths;
use trunk_lib::commands::remote::{
    FORCE_PUSH_ARGS, PullStrategy, classify_git_error, get_push_target_inner, list_remotes_inner,
    resolve_push_target,
};

fn set_config(ctx: &TestContext, pairs: &[(&str, &str)]) {
    let repo = ctx.repo();
    let mut cfg = repo.config().unwrap();
    for (key, value) in pairs {
        cfg.set_str(key, value).unwrap();
    }
}

/// Point `branch` at the remote so a bare `git pull`/`git push` has a target.
/// `with_remote` registers the remote but configures no tracking.
fn track_upstream(ctx: &TestContext, remote: &str, branch: &str) {
    set_config(
        ctx,
        &[
            (&format!("branch.{branch}.remote"), remote),
            (
                &format!("branch.{branch}.merge"),
                &format!("refs/heads/{branch}"),
            ),
        ],
    );
}

fn bare_remote(ctx: &TestContext, remote: &str) -> std::path::PathBuf {
    ctx.repo_path().join(format!("{remote}.git"))
}

/// Commit straight into the bare remote, standing in for another clone pushing to it.
fn commit_on_remote(bare: &Path, branch: &str, file: &str, content: &str, message: &str) {
    let repo = git2::Repository::open(bare).unwrap();
    let tip = repo
        .find_reference(&format!("refs/heads/{branch}"))
        .unwrap()
        .peel_to_commit()
        .unwrap();
    let blob = repo.blob(content.as_bytes()).unwrap();
    let mut builder = repo.treebuilder(Some(&tip.tree().unwrap())).unwrap();
    builder
        .insert(file, blob, git2::FileMode::Blob.into())
        .unwrap();
    let tree = repo.find_tree(builder.write().unwrap()).unwrap();
    let sig =
        git2::Signature::new("Test User", "test@example.com", &git2::Time::new(0, 0)).unwrap();
    repo.commit(
        Some(&format!("refs/heads/{branch}")),
        &sig,
        &sig,
        message,
        &tree,
        &[&tip],
    )
    .unwrap();
}

// --- classify_git_error tests ---
// classify_git_error is a pure function (string -> TrunkError). No TestContext needed.

#[test]
fn classify_auth_failure_password() {
    let err =
        classify_git_error("fatal: Authentication failed for 'https://github.com/user/repo.git'");
    assert_eq!(err.code, Code::AuthFailure);
}

#[test]
fn classify_auth_failure_ssh() {
    let err = classify_git_error("permission denied (publickey).");
    assert_eq!(err.code, Code::AuthFailure);
}

#[test]
fn classify_a_remote_that_is_not_a_repository_as_a_remote_error() {
    let err = classify_git_error(
        "fatal: 'nosuch' does not appear to be a git repository\n\
         fatal: Could not read from remote repository.\n\n\
         Please make sure you have the correct access rights\n\
         and the repository exists.",
    );
    assert_eq!(err.code, Code::RemoteError);
}

#[test]
fn classify_an_ssh_key_the_server_refuses_as_auth_failure() {
    let err = classify_git_error(
        "git@github.com: Permission denied (publickey).\n\
         fatal: Could not read from remote repository.",
    );
    assert_eq!(err.code, Code::AuthFailure);
}

#[test]
fn classify_auth_failure_host_key() {
    let err = classify_git_error("Host key verification failed.");
    assert_eq!(err.code, Code::AuthFailure);
}

#[test]
fn classify_a_refused_connection_as_a_remote_error() {
    let err = classify_git_error("ssh: connect to host github.com port 22: Connection refused");
    assert_eq!(err.code, Code::RemoteError);
}

#[test]
fn classify_a_push_a_hook_declined_in_words_about_permission_as_declined() {
    let err = classify_git_error(
        "remote: Permission denied to update branch main\nTo ../remote.git\n ! [remote rejected] main -> main (pre-receive hook declined)\nerror: failed to push some refs to '../remote.git'",
    );
    assert_eq!(err.code, Code::PushDeclined);
}

#[test]
fn classify_non_fast_forward() {
    let err = classify_git_error("! [rejected] main -> main (non-fast-forward)");
    assert_eq!(err.code, Code::NonFastForward);
}

#[test]
fn classify_non_fast_forward_fetch_first() {
    let err = classify_git_error(
        "hint: Updates were rejected because the remote contains work that you do not have locally. Fetch first.",
    );
    assert_eq!(err.code, Code::NonFastForward);
}

#[test]
fn classify_a_failed_push_that_names_no_cause_is_not_non_fast_forward() {
    let err = classify_git_error("error: failed to push some refs to 'origin'");
    assert_eq!(err.code, Code::RemoteError);
}

#[test]
fn classify_remote_ref_updated_is_a_lease_refusal() {
    let err = classify_git_error(
        "! [rejected] main -> main (remote ref updated since checkout)\nerror: failed to push some refs",
    );
    assert_eq!(err.code, Code::PushLeaseRefused);
}

#[test]
fn classify_stale_info_is_a_lease_refusal() {
    let err = classify_git_error(
        "! [rejected] main -> main (stale info)\nerror: failed to push some refs",
    );
    assert_eq!(err.code, Code::PushLeaseRefused);
}

#[test]
fn classify_plain_divergence_is_not_a_lease_refusal() {
    let err = classify_git_error("! [rejected] main -> main (fetch first)");
    assert_eq!(err.code, Code::NonFastForward);
}

#[test]
fn classify_hook_forged_lease_markers_are_not_a_lease_refusal() {
    // A remote can print either marker on its own lines. Unscoped, that would make an
    // ordinary divergence render as a refusal and withhold the force-push remedy.
    let err = classify_git_error(
        "remote: error: your push contains stale info, please retry\nremote: error: remote ref updated since checkout\n ! [rejected]        main -> main (fetch first)\nerror: failed to push some refs to 'origin'",
    );
    assert_eq!(err.code, Code::NonFastForward);
}

#[test]
fn classify_hook_forged_tag_exists_is_not_tag_exists() {
    let err = classify_git_error(
        "remote: note: v1.0 (already exists) on the mirror\nfatal: the remote end hung up unexpectedly\nerror: failed to push some refs to 'origin'",
    );
    assert_eq!(err.code, Code::RemoteError);
}

#[test]
fn classify_hook_decline_is_not_non_fast_forward() {
    // Verbatim git 2.55 output for a pre-receive decline. It carries "failed to push
    // some refs" like every failed push, and a force push cannot fix a declined hook.
    let err = classify_git_error(
        "remote: error: pushing to a protected branch is not allowed\n! [remote rejected] HEAD -> master (pre-receive hook declined)\nerror: failed to push some refs to '/tmp/hookprobe/remote.git'",
    );
    assert_eq!(err.code, Code::PushDeclined);
}

#[test]
fn classify_no_upstream() {
    let err = classify_git_error("fatal: The current branch feature has no upstream branch.");
    assert_eq!(err.code, Code::NoUpstream);
}

#[test]
fn classify_generic_error() {
    let err = classify_git_error("some random error that doesn't match any pattern");
    assert_eq!(err.code, Code::RemoteError);
}

#[test]
fn classify_mixed_case_auth() {
    let err = classify_git_error("FATAL: AUTHENTICATION FAILED");
    assert_eq!(err.code, Code::AuthFailure);
}

#[test]
fn classify_combined_stderr_with_progress_and_error() {
    let stderr = "Counting objects: 100% (3/3), done.\nfatal: Authentication failed for 'https://github.com/user/repo.git'";
    let err = classify_git_error(stderr);
    assert_eq!(err.code, Code::AuthFailure);
}

// --- FORCE_PUSH_ARGS tests ---

#[test]
fn force_push_never_issues_bare_force() {
    // Criterion 11: Trunk never issues a bare `--force`.
    assert!(!FORCE_PUSH_ARGS.contains(&"--force"));
}

// --- live remote operations ---

#[test]
fn clean_pull_returns_ok() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&ctx, "origin", "main");
    let remote = ctx.remote();
    remote.push().unwrap();
    commit_on_remote(
        &bare_remote(&ctx, "origin"),
        "main",
        "upstream.txt",
        "from the remote",
        "Remote commit",
    );

    remote.pull(None).unwrap();

    let summaries: Vec<String> = remote
        .cached_graph()
        .expect("pull refreshes the cached graph")
        .layout()
        .commits
        .iter()
        .map(|c| c.summary.clone())
        .collect();
    assert!(
        summaries.contains(&"Remote commit".to_string()),
        "pull should bring the remote commit into the graph; got {summaries:?}"
    );
}

#[cfg(unix)]
#[test]
fn pull_returns_while_a_process_its_hook_started_still_runs() {
    let ctx = pushed("false");
    upstream_changes_file_txt(&ctx);
    let left_running = ctx.install_hook_leaving_a_process_running("post-merge");

    let result = ctx.remote().pull(Some(PullStrategy::FfOnly));

    left_running.release();
    result.unwrap();
    assert_eq!(read(&ctx, "file.txt"), "remote content");
}

#[cfg(unix)]
#[test]
fn push_its_pre_push_hook_refuses_reports_the_hooks_reason_as_a_remote_error() {
    let ctx = repo_on_main();
    track_upstream(&ctx, "origin", "main");
    ctx.install_hook("pre-push", "echo 'run the tests first' >&2\nexit 1");

    let err = ctx.remote().push().unwrap_err();

    assert_eq!(err.code, Code::RemoteError);
    assert!(
        err.message.contains("run the tests first"),
        "{}",
        err.message
    );
}

#[cfg(unix)]
#[test]
fn push_returns_while_a_process_its_hook_started_still_runs() {
    let ctx = repo_on_main();
    track_upstream(&ctx, "origin", "main");
    let left_running = ctx.install_hook_leaving_a_process_running("pre-push");

    let result = ctx.remote().push();

    left_running.release();
    result.unwrap();
    assert_eq!(
        remote_tip(&bare_remote(&ctx, "origin"), "main").to_string(),
        ctx.resolve_ref("main").unwrap()
    );
}

#[cfg(unix)]
#[test]
fn fetch_returns_while_a_process_its_hook_started_still_runs() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");
    git(&ctx, &["push", "origin", "main"]);
    commit_on_remote(&bare, "main", "theirs.txt", "theirs", "Their commit");
    let left_running = ctx.install_hook_leaving_a_process_running("reference-transaction");

    let result = ctx.remote().fetch();

    left_running.release();
    result.unwrap();
    assert_eq!(
        ctx.resolve_ref("origin/main").unwrap(),
        remote_tip(&bare, "main").to_string()
    );
}

#[test]
fn delete_remote_branch_removes_the_branch_from_its_remote_and_the_graph() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");
    branch_on_remote(&ctx, "feature");
    let remote = ctx.remote();

    remote.delete_remote_branch("origin/feature").unwrap();

    assert!(!has_branch(&bare, "feature"));
    let refs = refs_in_graph(&remote);
    assert!(
        refs.contains(&"refs/heads/main".to_string())
            && !refs.contains(&"refs/remotes/origin/feature".to_string()),
        "the refreshed graph keeps main and drops origin/feature; got {refs:?}"
    );
}

#[test]
fn delete_remote_branch_removes_a_branch_of_a_remote_whose_name_has_a_slash() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("team/fork")
        .build();
    let bare = bare_remote(&ctx, "team/fork");
    git(&ctx, &["push", "team/fork", "HEAD:refs/heads/feature"]);

    let remote = ctx.remote();

    remote.delete_remote_branch("team/fork/feature").unwrap();

    assert!(!has_branch(&bare, "feature"));
    assert!(
        !refs_in_graph(&remote).contains(&"refs/remotes/team/fork/feature".to_string()),
        "the refreshed graph drops team/fork/feature"
    );
}

#[test]
fn delete_remote_branch_removes_a_branch_a_refspec_writes_under_remotes() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");
    git(
        &ctx,
        &[
            "config",
            "remote.origin.fetch",
            "+refs/heads/*:remotes/origin/*",
        ],
    );
    branch_on_remote(&ctx, "feature");

    ctx.remote().delete_remote_branch("origin/feature").unwrap();

    assert!(!has_branch(&bare, "feature"));
}

#[test]
fn delete_remote_branch_removes_a_branch_its_remote_no_longer_fetches() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");
    branch_on_remote(&ctx, "feature");
    git(&ctx, &["remote", "set-branches", "origin", "main"]);

    ctx.remote().delete_remote_branch("origin/feature").unwrap();

    assert!(!has_branch(&bare, "feature"));
}

#[test]
fn delete_remote_branch_removes_the_branch_a_renaming_refspec_reads() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");
    branch_on_remote(&ctx, "team/feature");
    branch_on_remote(&ctx, "feature");
    git(
        &ctx,
        &[
            "config",
            "remote.origin.fetch",
            "+refs/heads/team/*:refs/remotes/origin/*",
        ],
    );

    ctx.remote().delete_remote_branch("origin/feature").unwrap();

    assert!(!has_branch(&bare, "team/feature"));
    assert!(has_branch(&bare, "feature"));
}

#[test]
fn delete_remote_branch_refuses_a_branch_of_no_configured_remote() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");
    branch_on_remote(&ctx, "feature");

    let err = ctx
        .remote()
        .delete_remote_branch("elsewhere/feature")
        .unwrap_err();

    assert_eq!(err.code, Code::InvalidRef);
    assert!(has_branch(&bare, "feature"));
}

#[cfg(unix)]
#[test]
fn delete_remote_branch_returns_while_a_process_its_hook_started_still_runs() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");
    branch_on_remote(&ctx, "feature");
    let left_running = ctx.install_hook_leaving_a_process_running("pre-push");

    let result = ctx.remote().delete_remote_branch("origin/feature");

    left_running.release();
    result.unwrap();
    assert!(!has_branch(&bare, "feature"));
}

fn branch_on_remote(ctx: &TestContext, branch: &str) {
    git(
        ctx,
        &["push", "origin", &format!("HEAD:refs/heads/{branch}")],
    );
}

fn refs_in_graph(remote: &common::drivers::remote::RemoteDriver<'_>) -> Vec<String> {
    remote
        .cached_graph()
        .expect("the operation refreshes the cached graph")
        .layout()
        .commits
        .iter()
        .flat_map(|commit| commit.refs.iter().map(|label| label.name.clone()))
        .collect()
}

fn repo_with_release_branch() -> TestContext {
    TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("release")
        .checkout("release")
        .with_file("release.txt", "release work")
        .with_commit("Release commit")
        .checkout("main")
        .with_remote("origin")
        .build()
}

fn local_tip(ctx: &TestContext, branch: &str) -> git2::Oid {
    ctx.repo()
        .find_branch(branch, git2::BranchType::Local)
        .unwrap()
        .get()
        .target()
        .unwrap()
}

#[test]
fn push_branch_publishes_a_branch_that_is_not_checked_out_and_tracks_it() {
    let ctx = repo_with_release_branch();

    ctx.remote().publish_branch("release").unwrap();

    let bare = bare_remote(&ctx, "origin");
    assert_eq!(remote_tip(&bare, "release"), local_tip(&ctx, "release"));
    let config = ctx.repo().config().unwrap().snapshot().unwrap();
    assert_eq!(config.get_str("branch.release.remote").unwrap(), "origin");
    assert_eq!(
        config.get_str("branch.release.merge").unwrap(),
        "refs/heads/release"
    );
}

#[test]
fn push_branch_sends_new_commits_to_the_upstream_it_tracks() {
    let ctx = repo_with_release_branch();
    let remote = ctx.remote();
    remote.publish_branch("release").unwrap();
    checkout_branch(&ctx, "release");
    write(&ctx, "release.txt", "more release work");
    git(&ctx, &["commit", "-qam", "More release work"]);
    checkout_branch(&ctx, "main");

    remote.push_branch("release").unwrap();

    let bare = bare_remote(&ctx, "origin");
    assert_eq!(remote_tip(&bare, "release"), local_tip(&ctx, "release"));
}

#[test]
fn push_branch_refuses_a_branch_the_repository_does_not_have() {
    let ctx = repo_with_release_branch();

    let err = ctx.remote().push_branch("nope").unwrap_err();

    assert_eq!(err.code, Code::InvalidRef, "{}", err.message);
}

#[test]
fn push_branch_reports_a_remote_that_moved_on() {
    let ctx = repo_with_release_branch();
    let remote = ctx.remote();
    remote.publish_branch("release").unwrap();
    let bare = bare_remote(&ctx, "origin");
    commit_on_remote(&bare, "release", "theirs.txt", "theirs", "Their commit");

    let err = remote.push_branch("release").unwrap_err();

    assert_eq!(err.code, Code::NonFastForward, "{}", err.message);
}

#[test]
fn push_branch_asks_before_publishing_a_branch_that_tracks_nothing() {
    let ctx = repo_with_release_branch();

    let err = ctx.remote().push_branch("release").unwrap_err();

    assert_eq!(err.code, Code::NoUpstream, "{}", err.message);
    assert_eq!(
        err.message,
        "release does not track a branch on origin yet."
    );
    assert!(!has_branch(&bare_remote(&ctx, "origin"), "release"));
}

#[test]
fn push_branch_never_forces_the_branch_a_leading_plus_would_name() {
    let ctx = repo_with_release_branch();
    let remote = ctx.remote();
    remote.publish_branch("release").unwrap();
    let bare = bare_remote(&ctx, "origin");
    commit_on_remote(&bare, "release", "theirs.txt", "theirs", "Their commit");
    let theirs = remote_tip(&bare, "release");
    git(&ctx, &["branch", "+release", "release"]);

    remote.publish_branch("+release").unwrap();

    assert_eq!(remote_tip(&bare, "release"), theirs);
    assert_eq!(remote_tip(&bare, "+release"), local_tip(&ctx, "+release"));
}

#[test]
fn push_branch_pushes_a_branch_that_shares_its_name_with_a_tag() {
    let ctx = repo_with_release_branch();
    git(&ctx, &["tag", "release", "main"]);

    ctx.remote().publish_branch("release").unwrap();

    let bare = bare_remote(&ctx, "origin");
    assert_eq!(remote_tip(&bare, "release"), local_tip(&ctx, "release"));
}

#[test]
fn push_branch_sends_the_branch_to_its_differently_named_upstream_under_push_default_upstream() {
    let ctx = repo_with_release_branch();
    set_config(
        &ctx,
        &[
            ("push.default", "upstream"),
            ("branch.release.remote", "origin"),
            ("branch.release.merge", "refs/heads/stable"),
        ],
    );

    ctx.remote().push_branch("release").unwrap();

    let bare = bare_remote(&ctx, "origin");
    assert_eq!(remote_tip(&bare, "stable"), local_tip(&ctx, "release"));
    assert!(!has_branch(&bare, "release"));
}

fn tag_on(bare: &Path, tag: &str) -> Option<git2::Oid> {
    git2::Repository::open(bare)
        .unwrap()
        .find_reference(&format!("refs/tags/{tag}"))
        .ok()
        .and_then(|reference| reference.target())
}

#[test]
fn push_tag_sends_the_tag_to_the_remote() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");
    git(&ctx, &["tag", "v1"]);

    ctx.remote().push_tag("origin", "v1").unwrap();

    assert_eq!(tag_on(&bare, "v1"), ctx.repo().head().unwrap().target());
}

#[test]
fn push_tag_refuses_to_move_a_tag_the_remote_has_at_another_object() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");
    let elsewhere = {
        let repo = git2::Repository::open(&bare).unwrap();
        let tree = repo.treebuilder(None).unwrap().write().unwrap();
        repo.reference("refs/tags/v1", tree, false, "another clone's v1")
            .unwrap();
        tree
    };
    git(&ctx, &["tag", "v1"]);

    let err = ctx.remote().push_tag("origin", "v1").unwrap_err();

    assert_eq!(err.code, Code::TagExists, "{}", err.message);
    assert_eq!(tag_on(&bare, "v1"), Some(elsewhere));
}

#[test]
fn delete_remote_tag_removes_the_tag_from_the_remote_and_keeps_it_here() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");
    git(&ctx, &["tag", "v1"]);
    git(&ctx, &["push", "origin", "refs/tags/v1"]);

    ctx.remote().delete_remote_tag("origin", "v1").unwrap();

    assert_eq!(tag_on(&bare, "v1"), None);
    assert!(ctx.repo().find_reference("refs/tags/v1").is_ok());
}

#[test]
fn a_tag_change_refuses_a_remote_the_repository_does_not_configure() {
    let ctx = repo_on_main();
    git(&ctx, &["tag", "v1"]);

    let err = ctx
        .remote()
        .push_tag("--upload-pack=touch", "v1")
        .unwrap_err();

    assert_eq!(err.code, Code::InvalidRef, "{}", err.message);
}

#[test]
fn delete_remote_tag_refuses_a_name_that_is_not_a_tag_git_accepts() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");
    branch_on_remote(&ctx, "main");

    let err = ctx
        .remote()
        .delete_remote_tag("origin", "v1:refs/heads/main")
        .unwrap_err();

    assert_eq!(err.code, Code::InvalidRef, "{}", err.message);
    assert!(has_branch(&bare, "main"));
}

#[test]
fn push_tag_refuses_a_tag_the_repository_does_not_have() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");

    let err = ctx.remote().push_tag("origin", "v1").unwrap_err();

    assert_eq!(err.code, Code::InvalidRef, "{}", err.message);
    assert_eq!(tag_on(&bare, "v1"), None);
}

#[test]
fn list_remotes_names_every_configured_remote() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("origin")
        .with_remote("team/fork")
        .build();

    let mut names = list_remotes_inner(ctx.path(), ctx.state_map()).unwrap();
    names.sort();

    assert_eq!(names, ["origin", "team/fork"]);
}

fn has_branch(bare: &Path, branch: &str) -> bool {
    git2::Repository::open(bare)
        .unwrap()
        .find_reference(&format!("refs/heads/{branch}"))
        .is_ok()
}

/// A file name long enough that `git pull` writes about 200 bytes to stdout for
/// the file, in its diffstat line and its `create mode` line together.
fn bulk_file(i: usize) -> String {
    format!("bulk-{i:05}-{}.txt", "x".repeat(90))
}

/// One commit adding `count` files, so the merge output `git pull` writes to
/// stdout runs about 200 bytes per file.
fn commit_many_on_remote(bare: &Path, branch: &str, count: usize, message: &str) {
    let repo = git2::Repository::open(bare).unwrap();
    let tip = repo
        .find_reference(&format!("refs/heads/{branch}"))
        .unwrap()
        .peel_to_commit()
        .unwrap();
    let mut builder = repo.treebuilder(Some(&tip.tree().unwrap())).unwrap();
    for i in 0..count {
        let blob = repo.blob(format!("line {i}\n").as_bytes()).unwrap();
        builder
            .insert(bulk_file(i), blob, git2::FileMode::Blob.into())
            .unwrap();
    }
    let tree = repo.find_tree(builder.write().unwrap()).unwrap();
    let sig =
        git2::Signature::new("Test User", "test@example.com", &git2::Time::new(0, 0)).unwrap();
    repo.commit(
        Some(&format!("refs/heads/{branch}")),
        &sig,
        &sig,
        message,
        &tree,
        &[&tip],
    )
    .unwrap();
}

#[test]
fn pull_completes_when_the_diffstat_outgrows_the_stdout_pipe_buffer() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&ctx, "origin", "main");
    let remote = ctx.remote();
    remote.push().unwrap();
    commit_many_on_remote(&bare_remote(&ctx, "origin"), "main", 1000, "Bulk import");

    remote.pull(None).unwrap();

    assert!(ctx.repo_path().join(bulk_file(999)).exists());
}

#[test]
fn push_is_refused_while_the_same_repo_has_an_op_running() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&ctx, "origin", "main");
    let remote = ctx.remote();
    remote.seed_running_op(ctx.path());

    let err = remote.push().unwrap_err();

    assert_eq!(err.code, Code::OpInProgress);
}

#[test]
fn push_proceeds_while_a_different_repo_has_an_op_running() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&ctx, "origin", "main");
    let remote = ctx.remote();
    remote.seed_running_op("/another/repo");

    remote.push().unwrap();

    assert_eq!(
        remote_tip(&bare_remote(&ctx, "origin"), "main"),
        ctx.repo().head().unwrap().target().unwrap(),
        "one repo's running op must not hold another repo's push"
    );
}

#[test]
fn pull_reports_autostash_conflict() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&ctx, "origin", "main");
    ctx.repo()
        .config()
        .unwrap()
        .set_bool("rebase.autostash", true)
        .unwrap();
    let remote = ctx.remote();
    remote.push().unwrap();
    commit_on_remote(
        &bare_remote(&ctx, "origin"),
        "main",
        "file.txt",
        "remote content",
        "Remote commit",
    );
    std::fs::write(ctx.repo_path().join("file.txt"), "local content").unwrap();

    let err = remote.pull(Some(PullStrategy::Rebase)).unwrap_err();

    assert_eq!(err.code, Code::AutostashConflict);
    let summaries: Vec<String> = remote
        .cached_graph()
        .expect("the graph is refreshed before the conflict is reported")
        .layout()
        .commits
        .iter()
        .map(|c| c.summary.clone())
        .collect();
    assert!(
        summaries.contains(&"Remote commit".to_string()),
        "the cache must already hold the post-pull graph when the Err arrives; got {summaries:?}"
    );
}

#[test]
fn pull_over_a_preexisting_stash_pop_conflict_is_not_blamed_as_an_autostash_conflict() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&ctx, "origin", "main");
    let remote = ctx.remote();
    remote.push().unwrap();
    std::fs::write(ctx.repo_path().join("file.txt"), "stashed content").unwrap();
    ctx.stage_file("file.txt").unwrap();
    ctx.stash_save("wip").unwrap();
    std::fs::write(ctx.repo_path().join("file.txt"), "committed content").unwrap();
    ctx.stage_file("file.txt").unwrap();
    ctx.create_commit("Diverging commit", None).unwrap();
    ctx.stash_pop(&ctx.top_stash_oid()).unwrap_err();
    assert!(
        has_unmerged_paths(&ctx.repo()).unwrap(),
        "setup precondition: the pop leaves conflicted paths behind"
    );

    let err = remote.pull(None).unwrap_err();

    assert_eq!(
        err.code,
        Code::RemoteError,
        "git refuses to pull at all over an unmerged index"
    );
    assert_ne!(
        err.code,
        Code::AutostashConflict,
        "a conflict the pull did not cause must never be reported as one it did"
    );
}

/// Replace `branch`'s tip with a fresh commit on the same parent, as an amend or
/// an interactive rebase would.
fn rewrite_tip(ctx: &TestContext, branch: &str, content: &str) {
    let repo = ctx.repo();
    let tip = repo
        .find_branch(branch, git2::BranchType::Local)
        .unwrap()
        .get()
        .peel_to_commit()
        .unwrap();
    let parent = tip.parent(0).unwrap();
    let blob = repo.blob(content.as_bytes()).unwrap();
    let mut builder = repo.treebuilder(Some(&parent.tree().unwrap())).unwrap();
    builder
        .insert("rewritten.txt", blob, git2::FileMode::Blob.into())
        .unwrap();
    let tree = repo.find_tree(builder.write().unwrap()).unwrap();
    let sig =
        git2::Signature::new("Test User", "test@example.com", &git2::Time::new(0, 0)).unwrap();
    let rewritten = repo
        .commit(
            None,
            &sig,
            &sig,
            &format!("Rewritten {branch}"),
            &tree,
            &[&parent],
        )
        .unwrap();
    repo.reference(
        &format!("refs/heads/{branch}"),
        rewritten,
        true,
        "rewrite tip",
    )
    .unwrap();
    repo.checkout_head(Some(git2::build::CheckoutBuilder::default().force()))
        .unwrap();
}

fn checkout_branch(ctx: &TestContext, branch: &str) {
    let repo = ctx.repo();
    repo.set_head(&format!("refs/heads/{branch}")).unwrap();
    repo.checkout_head(Some(git2::build::CheckoutBuilder::default().force()))
        .unwrap();
}

fn remote_tip(bare: &Path, branch: &str) -> git2::Oid {
    git2::Repository::open(bare)
        .unwrap()
        .find_reference(&format!("refs/heads/{branch}"))
        .unwrap()
        .target()
        .unwrap()
}

fn on_a_branch_the_remote_lacks() -> TestContext {
    TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("topic")
        .checkout("topic")
        .with_file("topic.txt", "topic work")
        .with_commit("Topic commit")
        .with_remote("origin")
        .build()
}

#[test]
fn publishing_a_branch_puts_it_on_the_remote_and_tracks_it() {
    let ctx = on_a_branch_the_remote_lacks();
    let remote = ctx.remote();

    remote.push_publish("origin", "topic").unwrap();

    assert_eq!(
        remote_tip(&bare_remote(&ctx, "origin"), "topic"),
        ctx.repo().head().unwrap().target().unwrap()
    );
    let config = ctx.repo().config().unwrap().snapshot().unwrap();
    assert_eq!(config.get_str("branch.topic.remote").unwrap(), "origin");
    assert_eq!(
        config.get_str("branch.topic.merge").unwrap(),
        "refs/heads/topic"
    );
}

#[test]
fn publishing_refuses_when_the_repo_left_the_confirmed_branch() {
    let ctx = on_a_branch_the_remote_lacks();
    checkout_branch(&ctx, "main");

    let result = ctx.remote().push_publish("origin", "topic");

    assert_eq!(result.unwrap_err().code, Code::PushTargetChanged);
    assert!(
        git2::Repository::open(bare_remote(&ctx, "origin"))
            .unwrap()
            .find_reference("refs/heads/topic")
            .is_err(),
        "a publish confirmed for topic must not push from another branch"
    );
}

#[test]
fn publishing_names_the_remote_when_only_the_remote_changed() {
    let ctx = on_a_branch_the_remote_lacks();

    let result = ctx.remote().push_publish("mirror", "topic");

    assert_eq!(
        result.unwrap_err().message,
        "You confirmed a push of topic to mirror, but it would now push topic to origin. Nothing was pushed."
    );
}

#[test]
fn publishing_names_both_the_branch_and_the_remote_when_both_changed() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("topic")
        .with_remote("origin")
        .with_remote("upstream")
        .build();
    track_upstream(&ctx, "upstream", "main");

    let result = ctx.remote().push_publish("origin", "topic");

    assert_eq!(
        result.unwrap_err().message,
        "You confirmed a push of topic to origin, but it would now push main to upstream. Nothing was pushed."
    );
}

#[test]
fn force_push_to_a_differently_named_upstream_is_refused_as_from_the_terminal() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_file("main.txt", "main work")
        .with_commit("Main commit")
        .with_remote("origin")
        .build();
    set_config(
        &ctx,
        &[
            ("push.default", "upstream"),
            ("branch.main.remote", "origin"),
            ("branch.main.merge", "refs/heads/trunk"),
        ],
    );
    let remote = ctx.remote();
    remote.push().unwrap();
    let bare = bare_remote(&ctx, "origin");
    let trunk_before = remote_tip(&bare, "trunk");
    rewrite_tip(&ctx, "main", "rewritten main");

    let err = remote.push_force("origin", "trunk").unwrap_err();

    // `--force-if-includes` reads the reflog of the local branch named after the remote
    // one, so git itself refuses this push from the user's terminal too.
    assert_eq!(err.code, Code::PushLeaseRefused);
    assert_eq!(remote_tip(&bare, "trunk"), trunk_before);
    assert!(
        git2::Repository::open(&bare)
            .unwrap()
            .find_reference("refs/heads/main")
            .is_err(),
        "the force push must not create a branch named after the local one"
    );
}

#[test]
fn force_push_targets_only_the_current_branch() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("release")
        .checkout("release")
        .with_file("release.txt", "release work")
        .with_commit("Release commit")
        .checkout("main")
        .with_file("main.txt", "main work")
        .with_commit("Main commit")
        .with_remote("origin")
        .build();
    track_upstream(&ctx, "origin", "main");
    // Exactly the fan-out trigger finding 1 reproduces: git derives the ref set from
    // config, not from the branch the confirmation named.
    ctx.repo()
        .config()
        .unwrap()
        .set_str("remote.origin.push", "refs/heads/*:refs/heads/*")
        .unwrap();
    let remote = ctx.remote();
    remote.push().unwrap();
    let bare = bare_remote(&ctx, "origin");
    let release_before = remote_tip(&bare, "release");
    rewrite_tip(&ctx, "release", "rewritten release");
    rewrite_tip(&ctx, "main", "rewritten main");

    remote.push_force("origin", "main").unwrap();

    assert_eq!(
        remote_tip(&bare, "release"),
        release_before,
        "force-pushing main must not move a branch the caller never named"
    );
    assert_eq!(
        remote_tip(&bare, "main"),
        ctx.repo().head().unwrap().target().unwrap(),
        "force-pushing main must move main"
    );
}

#[test]
fn force_push_refuses_when_the_repo_left_the_confirmed_branch() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("release")
        .checkout("release")
        .with_file("release.txt", "release work")
        .with_commit("Release commit")
        .checkout("main")
        .with_file("main.txt", "main work")
        .with_commit("Main commit")
        .with_remote("origin")
        .build();
    track_upstream(&ctx, "origin", "main");
    ctx.repo()
        .config()
        .unwrap()
        .set_str("remote.origin.push", "refs/heads/*:refs/heads/*")
        .unwrap();
    let remote = ctx.remote();
    remote.push().unwrap();
    let bare = bare_remote(&ctx, "origin");
    let release_before = remote_tip(&bare, "release");
    let main_before = remote_tip(&bare, "main");
    rewrite_tip(&ctx, "release", "rewritten release");
    checkout_branch(&ctx, "release");

    let result = remote.push_force("origin", "main");

    assert_eq!(
        remote_tip(&bare, "release"),
        release_before,
        "a force push confirmed for main must not rewrite the branch checked out since"
    );
    assert_eq!(
        remote_tip(&bare, "main"),
        main_before,
        "a force push confirmed for main must not put another branch's commits on it"
    );
    assert_eq!(result.unwrap_err().code, Code::PushTargetChanged);
}

#[test]
fn force_push_refuses_mid_merge() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .with_remote("origin")
        .with_conflict("feature")
        .build();
    track_upstream(&ctx, "origin", "main");
    let remote = ctx.remote();
    remote.push().unwrap();
    let bare = bare_remote(&ctx, "origin");
    commit_on_remote(&bare, "main", "remote.txt", "ahead", "Remote commit");
    let before = remote_tip(&bare, "main");

    let err = remote.push_force("origin", "main").unwrap_err();

    assert_eq!(err.code, Code::OpInProgressLocal);
    assert_eq!(
        remote_tip(&bare, "main"),
        before,
        "a refused force push must not reach the remote at all"
    );
}

#[test]
fn force_push_lease_refuses_a_remote_tip_we_never_fetched() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_file("main.txt", "main work")
        .with_commit("Main commit")
        .with_remote("origin")
        .build();
    track_upstream(&ctx, "origin", "main");
    let remote = ctx.remote();
    remote.push().unwrap();
    let bare = bare_remote(&ctx, "origin");
    commit_on_remote(
        &bare,
        "main",
        "upstream.txt",
        "from a colleague",
        "Remote commit",
    );
    let before = remote_tip(&bare, "main");
    rewrite_tip(&ctx, "main", "rewritten main");

    let err = remote.push_force("origin", "main").unwrap_err();

    assert_eq!(err.code, Code::PushLeaseRefused);
    assert_eq!(
        remote_tip(&bare, "main"),
        before,
        "the lease must keep a rewrite off a remote tip this clone never saw"
    );
}

#[test]
fn force_push_refuses_a_worktree_with_unresolved_conflicts() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&ctx, "origin", "main");
    let remote = ctx.remote();
    remote.push().unwrap();
    let bare = bare_remote(&ctx, "origin");
    let before = remote_tip(&bare, "main");
    std::fs::write(ctx.repo_path().join("file.txt"), "stashed content").unwrap();
    ctx.stage_file("file.txt").unwrap();
    ctx.stash_save("wip").unwrap();
    std::fs::write(ctx.repo_path().join("file.txt"), "committed content").unwrap();
    ctx.stage_file("file.txt").unwrap();
    ctx.create_commit("Diverging commit", None).unwrap();
    ctx.stash_pop(&ctx.top_stash_oid()).unwrap_err();
    assert!(
        has_unmerged_paths(&ctx.repo()).unwrap(),
        "setup precondition: the pop leaves conflicted paths behind"
    );
    assert_eq!(
        ctx.repo().state(),
        git2::RepositoryState::Clean,
        "setup precondition: repo.state() alone cannot see this conflict, which is the gap under test"
    );

    let err = remote.push_force("origin", "main").unwrap_err();

    assert_eq!(err.code, Code::OpInProgressLocal);
    assert_eq!(
        remote_tip(&bare, "main"),
        before,
        "a refused force push must not reach the remote at all"
    );
}

// --- resolve_push_target tests ---

fn remote_named(name: &str) -> RemoteName {
    RemoteName(name.to_owned())
}

fn branch_named(name: &str) -> BranchName {
    name.parse().unwrap()
}
// The four-step chain git itself walks: branch.<n>.pushRemote -> remote.pushDefault
// -> branch.<n>.remote -> origin-by-name.

fn repo_on_main() -> TestContext {
    TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build()
}

#[test]
fn push_target_prefers_the_branch_push_remote() {
    let ctx = repo_on_main();
    set_config(
        &ctx,
        &[
            ("branch.main.pushRemote", "mirror"),
            ("remote.pushDefault", "fallback"),
            ("branch.main.remote", "origin"),
        ],
    );

    let target = resolve_push_target(&ctx.repo()).unwrap();

    assert_eq!(target.remote, Some(remote_named("mirror")));
    assert_eq!(target.branch, Some(branch_named("main")));
}

#[test]
fn push_target_falls_back_to_the_push_default() {
    let ctx = repo_on_main();
    set_config(
        &ctx,
        &[
            ("remote.pushDefault", "mirror"),
            ("branch.main.remote", "origin"),
        ],
    );

    let target = resolve_push_target(&ctx.repo()).unwrap();

    assert_eq!(target.remote, Some(remote_named("mirror")));
}

#[test]
fn push_target_falls_back_to_the_branch_remote() {
    let ctx = repo_on_main();
    set_config(&ctx, &[("branch.main.remote", "upstream")]);

    let target = resolve_push_target(&ctx.repo()).unwrap();

    assert_eq!(target.remote, Some(remote_named("upstream")));
}

#[test]
fn push_target_falls_back_to_origin() {
    let ctx = repo_on_main();

    let target = resolve_push_target(&ctx.repo()).unwrap();

    assert_eq!(target.remote, Some(remote_named("origin")));
}

#[test]
fn push_target_reports_a_config_git_cannot_read_rather_than_no_remote() {
    let ctx = repo_on_main();
    let repo = ctx.repo();
    let config = std::path::Path::new(ctx.path()).join(".git/config");
    let mut text = std::fs::read_to_string(&config).unwrap();
    text.push_str("[branch \"main\"\n\tremote = origin\n");
    std::fs::write(&config, text).unwrap();

    let err = resolve_push_target(&repo).unwrap_err();

    assert_eq!(err.code, Code::GitError);
    assert!(err.message.contains("config"), "{}", err.message);
}

#[test]
fn push_target_has_no_remote_when_none_is_named_origin() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("upstream")
        .build();

    let target = resolve_push_target(&ctx.repo()).unwrap();

    assert_eq!(
        target.remote, None,
        "a sole non-origin remote is not a target"
    );
    assert_eq!(target.branch, Some(branch_named("main")));
}

#[test]
fn push_target_names_the_upstream_branch_when_push_default_is_upstream() {
    let ctx = repo_on_main();
    set_config(
        &ctx,
        &[
            ("push.default", "upstream"),
            ("branch.main.remote", "origin"),
            ("branch.main.merge", "refs/heads/trunk"),
        ],
    );

    let target = resolve_push_target(&ctx.repo()).unwrap();

    assert_eq!(target.remote, Some(remote_named("origin")));
    assert_eq!(target.branch, Some(branch_named("trunk")));
}

#[test]
fn push_target_keeps_the_branch_name_when_pushing_to_a_remote_other_than_the_upstream() {
    let ctx = repo_on_main();
    set_config(
        &ctx,
        &[
            ("push.default", "upstream"),
            ("branch.main.pushRemote", "mirror"),
            ("branch.main.remote", "origin"),
            ("branch.main.merge", "refs/heads/trunk"),
        ],
    );

    let target = resolve_push_target(&ctx.repo()).unwrap();

    assert_eq!(target.remote, Some(remote_named("mirror")));
    assert_eq!(target.branch, Some(branch_named("main")));
}

#[test]
fn push_target_keeps_the_branch_name_under_the_default_push_mode() {
    let ctx = repo_on_main();
    set_config(
        &ctx,
        &[
            ("branch.main.remote", "origin"),
            ("branch.main.merge", "refs/heads/trunk"),
        ],
    );

    let target = resolve_push_target(&ctx.repo()).unwrap();

    assert_eq!(target.branch, Some(branch_named("main")));
}

#[test]
fn push_target_has_no_branch_on_a_detached_head() {
    let ctx = repo_on_main();
    let repo = ctx.repo();
    let head = repo.head().unwrap().target().unwrap();
    repo.set_head_detached(head).unwrap();

    let target = resolve_push_target(&repo).unwrap();

    assert_eq!(target.branch, None);
}

#[test]
fn push_target_follows_settings_git_includes_only_where_a_remote_is_configured() {
    let ctx = repo_on_main();
    track_upstream(&ctx, "origin", "main");
    set_config(&ctx, &[("branch.main.merge", "refs/heads/trunk")]);
    let git_dir = ctx.repo_path().join(".git");
    std::fs::write(git_dir.join("extra.cfg"), "[push]\n\tdefault = upstream\n").unwrap();
    let mut config = std::fs::read_to_string(git_dir.join("config")).unwrap();
    config.push_str("[includeIf \"hasconfig:remote.*.url:**\"]\n\tpath = extra.cfg\n");
    std::fs::write(git_dir.join("config"), config).unwrap();

    let target = resolve_push_target(&ctx.repo()).unwrap();

    assert_eq!(target.remote, Some(remote_named("origin")));
    assert_eq!(target.branch, Some(branch_named("trunk")));
}

// --- get_push_target tests ---

#[test]
fn get_push_target_resolves_the_open_repo() {
    let ctx = repo_on_main();

    let target = get_push_target_inner(ctx.path(), ctx.state_map()).unwrap();

    assert_eq!(target.remote, Some(remote_named("origin")));
    assert_eq!(target.branch, Some(branch_named("main")));
}

#[test]
fn get_push_target_reports_not_open_for_an_unregistered_repo() {
    let ctx = repo_on_main();

    let err = get_push_target_inner("/not/a/registered/repo", ctx.state_map()).unwrap_err();

    assert_eq!(err.code, Code::NotOpen);
}

const COPY: Option<&str> = Some("Trunk: changes before pull");

/// The tree of the stash entry whose message names the pull safety copy, if one exists.
fn pull_safety_copy_tree(ctx: &TestContext) -> Option<git2::Oid> {
    let entry = ctx
        .list_stashes()
        .unwrap()
        .into_iter()
        .find(|entry| entry.name.ends_with("Trunk: changes before pull"))?;
    let repo = ctx.repo();
    let commit = repo
        .find_commit(git2::Oid::from_str(&entry.oid).unwrap())
        .unwrap();
    Some(commit.tree_id())
}

fn blob_at(ctx: &TestContext, tree: git2::Oid, file: &str) -> String {
    let repo = ctx.repo();
    let tree = repo.find_tree(tree).unwrap();
    let blob = tree
        .get_path(Path::new(file))
        .unwrap()
        .to_object(&repo)
        .unwrap()
        .peel_to_blob()
        .unwrap();
    String::from_utf8(blob.content().to_vec()).unwrap()
}

fn stash_names(ctx: &TestContext) -> Vec<String> {
    ctx.list_stashes()
        .unwrap()
        .into_iter()
        .map(|entry| entry.name)
        .collect()
}

fn read(ctx: &TestContext, file: &str) -> String {
    std::fs::read_to_string(ctx.repo_path().join(file)).unwrap()
}

fn write(ctx: &TestContext, file: &str, content: &str) {
    std::fs::write(ctx.repo_path().join(file), content).unwrap();
}

/// `file.txt` and `notes.txt` committed and pushed, with `rebase.autostash` set as
/// given, so `notes.txt` is a tracked file a test can dirty.
fn pushed(autostash: &str) -> TestContext {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base")
        .with_file("notes.txt", "notes")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&ctx, "origin", "main");
    set_config(&ctx, &[("rebase.autostash", autostash)]);
    ctx.remote().push().unwrap();
    ctx
}

fn upstream_changes_file_txt(ctx: &TestContext) {
    commit_on_remote(
        &bare_remote(ctx, "origin"),
        "main",
        "file.txt",
        "remote content",
        "Remote commit",
    );
}

/// A local commit on `file.txt` and an upstream commit on the same file, so a pull
/// stops on a conflict.
fn diverged_on_file_txt(autostash: &str) -> TestContext {
    let ctx = pushed(autostash);
    upstream_changes_file_txt(&ctx);
    write(&ctx, "file.txt", "local content");
    ctx.stage_file("file.txt").unwrap();
    ctx.create_commit("Local commit", None).unwrap();
    ctx
}

#[test]
fn pull_stopped_on_a_rebase_conflict_keeps_a_pull_safety_copy_of_the_uncommitted_change() {
    let ctx = diverged_on_file_txt("true");
    write(&ctx, "notes.txt", "uncommitted notes");

    let err = ctx.remote().pull(Some(PullStrategy::Rebase)).unwrap_err();

    assert_eq!(err.code, Code::RebaseConflict);
    assert_eq!(err.pull_safety_copy.as_deref(), COPY);
    let copy = pull_safety_copy_tree(&ctx).expect("the pull leaves a pull safety copy");
    assert_eq!(blob_at(&ctx, copy, "notes.txt"), "uncommitted notes");
}

#[test]
fn saving_a_pull_safety_copy_leaves_the_index_and_the_working_tree_as_they_were() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base\n")
        .with_commit("Initial commit")
        .build();
    write(&ctx, "file.txt", "staged\n");
    ctx.stage_file("file.txt").unwrap();
    write(&ctx, "file.txt", "staged\nunstaged\n");
    let staged_blob = |repo: &git2::Repository| {
        repo.index()
            .unwrap()
            .get_path(Path::new("file.txt"), 0)
            .unwrap()
            .id
    };
    let index_before = staged_blob(&ctx.repo());

    let copy = PullSafetyCopy::save(&mut ctx.repo()).unwrap();

    assert!(copy.is_some(), "a dirty tree gets a copy");
    assert_eq!(staged_blob(&ctx.repo()), index_before);
    assert_eq!(read(&ctx, "file.txt"), "staged\nunstaged\n");
}

#[test]
fn a_pull_safety_copy_holds_the_working_tree_as_it_was() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base\n")
        .with_commit("Initial commit")
        .build();
    write(&ctx, "file.txt", "staged\n");
    ctx.stage_file("file.txt").unwrap();
    write(&ctx, "file.txt", "staged\nunstaged\n");

    PullSafetyCopy::save(&mut ctx.repo()).unwrap();

    let tree = pull_safety_copy_tree(&ctx).unwrap();
    assert_eq!(blob_at(&ctx, tree, "file.txt"), "staged\nunstaged\n");
}

#[test]
fn pull_that_finishes_clean_leaves_the_stash_list_as_it_was() {
    let ctx = pushed("true");
    upstream_changes_file_txt(&ctx);
    write(&ctx, "notes.txt", "uncommitted notes");

    ctx.remote().pull(Some(PullStrategy::Rebase)).unwrap();

    assert_eq!(stash_names(&ctx), Vec::<String>::new());
    assert_eq!(read(&ctx, "notes.txt"), "uncommitted notes");
}

/// Holds the lock git takes to write the stash list, so no entry can be saved.
fn lock_the_stash_list(ctx: &TestContext) {
    std::fs::write(ctx.repo_path().join(".git/refs/stash.lock"), "").unwrap();
}

#[test]
fn pull_that_finishes_without_its_safety_copy_says_why_none_was_saved() {
    let ctx = pushed("true");
    upstream_changes_file_txt(&ctx);
    write(&ctx, "notes.txt", "uncommitted notes");
    lock_the_stash_list(&ctx);

    let err = ctx.remote().pull(Some(PullStrategy::Rebase)).unwrap_err();

    assert_eq!(err.code, Code::PullWithoutCopy);
    let why = err.pull_safety_copy_refused.unwrap();
    assert!(why.contains("stash"), "{why}");
    assert_eq!(read(&ctx, "file.txt"), "remote content");
    assert_eq!(read(&ctx, "notes.txt"), "uncommitted notes");
}

#[test]
fn pull_that_stops_on_a_conflict_without_its_safety_copy_says_so_beside_the_conflict() {
    let ctx = diverged_on_file_txt("true");
    write(&ctx, "notes.txt", "uncommitted notes");
    lock_the_stash_list(&ctx);

    let err = ctx.remote().pull(Some(PullStrategy::Rebase)).unwrap_err();

    assert_eq!(err.code, Code::RebaseConflict);
    assert!(err.pull_safety_copy_refused.is_some());
}

#[test]
fn pull_with_nothing_uncommitted_needs_no_safety_copy() {
    let ctx = pushed("true");
    upstream_changes_file_txt(&ctx);
    lock_the_stash_list(&ctx);

    assert_eq!(ctx.remote().pull(Some(PullStrategy::Rebase)), Ok(()));
}

#[test]
fn pull_that_git_refuses_on_a_dirty_tree_leaves_the_stash_list_and_the_tree_as_they_were() {
    let ctx = diverged_on_file_txt("false");
    write(&ctx, "notes.txt", "uncommitted notes");

    let err = ctx.remote().pull(Some(PullStrategy::Rebase)).unwrap_err();

    assert_eq!(err.code, Code::RemoteError);
    assert_eq!(err.pull_safety_copy, None);
    assert_eq!(stash_names(&ctx), Vec::<String>::new());
    assert_eq!(read(&ctx, "notes.txt"), "uncommitted notes");
}

#[test]
fn pull_on_a_clean_tree_makes_no_stash_entry() {
    let ctx = diverged_on_file_txt("true");

    let err = ctx.remote().pull(Some(PullStrategy::Rebase)).unwrap_err();

    assert_eq!(err.code, Code::RebaseConflict);
    assert_eq!(stash_names(&ctx), Vec::<String>::new());
}

fn git(ctx: &TestContext, args: &[&str]) -> String {
    let output = std::process::Command::new("git")
        .args(args)
        .current_dir(ctx.repo_path())
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?} failed in setup");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

#[test]
fn pull_whose_autostash_reapply_conflicts_keeps_the_copy_beside_gits_own_entry() {
    let ctx = pushed("true");
    upstream_changes_file_txt(&ctx);
    write(&ctx, "file.txt", "local content");

    let err = ctx.remote().pull(Some(PullStrategy::Rebase)).unwrap_err();

    assert_eq!(err.code, Code::AutostashConflict);
    assert_eq!(err.pull_safety_copy.as_deref(), COPY);
    assert_eq!(stash_names(&ctx).len(), 2, "git's entry and the copy");
    let copy = pull_safety_copy_tree(&ctx).unwrap();
    assert_eq!(blob_at(&ctx, copy, "file.txt"), "local content");
}

#[test]
fn pull_that_git_finishes_with_a_merge_left_in_progress_names_the_copy() {
    let ctx = diverged_on_file_txt("false");
    set_config(
        &ctx,
        &[
            ("pull.rebase", "false"),
            ("branch.main.mergeOptions", "--no-commit"),
        ],
    );
    ctx.stage_file("file.txt").unwrap();
    git(&ctx, &["reset", "-q", "--hard", "HEAD~1"]);
    write(&ctx, "notes.txt", "uncommitted notes");
    git(
        &ctx,
        &["commit", "-q", "--allow-empty", "-m", "Local commit"],
    );

    let err = ctx.remote().pull(None).unwrap_err();

    assert!(ctx.repo_path().join(".git/MERGE_HEAD").exists());
    assert_eq!(err.code, Code::PullKeptCopy);
    assert_eq!(err.pull_safety_copy.as_deref(), COPY);
}

#[test]
fn pull_over_a_resolved_merge_that_git_refuses_leaves_the_stash_list_as_it_was() {
    let ctx = diverged_on_file_txt("false");
    git(&ctx, &["branch", "side", "HEAD~1"]);
    git(&ctx, &["checkout", "-q", "side"]);
    write(&ctx, "side.txt", "side");
    git(&ctx, &["add", "side.txt"]);
    git(&ctx, &["commit", "-q", "-m", "Side commit"]);
    git(&ctx, &["checkout", "-q", "main"]);
    git(&ctx, &["merge", "--no-commit", "--no-ff", "side"]);
    assert!(ctx.repo_path().join(".git/MERGE_HEAD").exists());
    assert!(
        PullSafetyCopy::save(&mut ctx.repo()).unwrap().is_some(),
        "setup precondition: the staged merge is a tree the pull takes a copy of"
    );
    let dropped = ctx.top_stash_oid();
    ctx.stash_drop(&dropped).unwrap();

    let err = ctx.remote().pull(Some(PullStrategy::Rebase)).unwrap_err();

    assert_eq!(err.code, Code::RemoteError);
    assert_eq!(err.pull_safety_copy, None);
    assert_eq!(stash_names(&ctx), Vec::<String>::new());
}

#[test]
fn merge_pull_that_conflicts_with_merge_autostash_keeps_the_copy() {
    let ctx = diverged_on_file_txt("false");
    set_config(
        &ctx,
        &[("pull.rebase", "false"), ("merge.autostash", "true")],
    );
    write(&ctx, "notes.txt", "uncommitted notes");

    let err = ctx.remote().pull(None).unwrap_err();

    assert_eq!(err.code, Code::MergeConflict);
    assert!(ctx.repo_path().join(".git/MERGE_AUTOSTASH").exists());
    assert_eq!(err.pull_safety_copy.as_deref(), COPY);
    let copy = pull_safety_copy_tree(&ctx).unwrap();
    assert_eq!(blob_at(&ctx, copy, "notes.txt"), "uncommitted notes");
}

#[test]
fn merge_pull_that_conflicts_names_the_conflict() {
    let ctx = diverged_on_file_txt("false");
    set_config(&ctx, &[("pull.rebase", "false")]);

    let err = ctx.remote().pull(None).unwrap_err();

    assert_eq!(err.code, Code::MergeConflict);
    assert!(
        err.message
            .contains("CONFLICT (content): Merge conflict in file.txt"),
        "{}",
        err.message
    );
}

/// A local commit on `notes.txt` and an upstream commit on `file.txt`, so the branch
/// and its upstream have diverged and either way of combining them succeeds.
fn diverged_apart() -> TestContext {
    let ctx = pushed("false");
    upstream_changes_file_txt(&ctx);
    write(&ctx, "notes.txt", "local notes");
    ctx.stage_file("notes.txt").unwrap();
    ctx.create_commit("Local commit", None).unwrap();
    ctx
}

/// `file.txt` pushed with no autostash configured, an upstream commit that changes its
/// first line, and an uncommitted change to its last, so git refuses the pull unless it
/// stashes the change around it.
fn dirty_where_upstream_changed_another_line() -> TestContext {
    let ctx = TestContext::builder()
        .with_file("file.txt", "one\ntwo\nthree\n")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&ctx, "origin", "main");
    ctx.remote().push().unwrap();
    commit_on_remote(
        &bare_remote(&ctx, "origin"),
        "main",
        "file.txt",
        "ONE\ntwo\nthree\n",
        "Remote commit",
    );
    write(&ctx, "file.txt", "one\ntwo\nTHREE\n");
    ctx
}

#[test]
fn pull_carries_an_uncommitted_change_across_a_merge() {
    let ctx = dirty_where_upstream_changed_another_line();

    ctx.remote().pull(None).unwrap();

    assert_eq!(read(&ctx, "file.txt"), "ONE\ntwo\nTHREE\n");
    assert_eq!(stash_names(&ctx), Vec::<String>::new());
}

#[test]
fn pull_carries_an_uncommitted_change_across_a_rebase() {
    let ctx = dirty_where_upstream_changed_another_line();

    ctx.remote().pull(Some(PullStrategy::Rebase)).unwrap();

    assert_eq!(read(&ctx, "file.txt"), "ONE\ntwo\nTHREE\n");
    assert_eq!(stash_names(&ctx), Vec::<String>::new());
}

const CARRIED: &str = "ONE\ntwo\nTHREE\n";

/// Pulls over an uncommitted change with `config` set, and returns the file the pull
/// left, or why it refused.
fn file_after_pull(
    config: &[(&str, &str)],
    strategy: Option<PullStrategy>,
) -> Result<String, String> {
    let ctx = dirty_where_upstream_changed_another_line();
    set_config(&ctx, config);

    ctx.remote()
        .pull(strategy)
        .map_err(|error| format!("{}: {}", error.code, error.message))?;

    Ok(read(&ctx, "file.txt"))
}

#[test]
fn rebase_pull_carries_an_uncommitted_change_when_only_merges_autostash() {
    assert_eq!(
        file_after_pull(&[("merge.autostash", "true")], Some(PullStrategy::Rebase)),
        Ok(CARRIED.to_owned())
    );
}

#[test]
fn merge_pull_carries_an_uncommitted_change_when_only_rebases_autostash() {
    assert_eq!(
        file_after_pull(&[("rebase.autostash", "true")], None),
        Ok(CARRIED.to_owned())
    );
}

#[test]
fn pull_the_repository_rebases_carries_an_uncommitted_change_when_only_merges_autostash() {
    assert_eq!(
        file_after_pull(
            &[("pull.rebase", "true"), ("merge.autostash", "true")],
            Some(PullStrategy::Ff)
        ),
        Ok(CARRIED.to_owned())
    );
}

#[test]
fn pull_the_branch_rebases_carries_an_uncommitted_change_when_only_merges_autostash() {
    assert_eq!(
        file_after_pull(
            &[
                ("branch.main.rebase", "merges"),
                ("merge.autostash", "true")
            ],
            Some(PullStrategy::FfOnly)
        ),
        Ok(CARRIED.to_owned())
    );
}

#[test]
fn pull_the_branch_merges_carries_an_uncommitted_change_when_only_rebases_autostash() {
    assert_eq!(
        file_after_pull(
            &[
                ("pull.rebase", "true"),
                ("branch.main.rebase", "false"),
                ("rebase.autostash", "true"),
            ],
            None
        ),
        Ok(CARRIED.to_owned())
    );
}

/// Pulls over an uncommitted change where `config` forbids stashing it, and returns
/// the refusal's code with the file the refusal left.
fn refused_pull(config: &[(&str, &str)], strategy: Option<PullStrategy>) -> (Code, String) {
    let ctx = dirty_where_upstream_changed_another_line();
    set_config(&ctx, config);

    let refusal = ctx.remote().pull(strategy).unwrap_err();

    (refusal.code, read(&ctx, "file.txt"))
}

#[test]
fn merge_pull_leaves_an_uncommitted_change_where_merges_must_not_autostash() {
    assert_eq!(
        refused_pull(&[("merge.autostash", "false")], None),
        (Code::RemoteError, "one\ntwo\nTHREE\n".to_owned())
    );
}

#[test]
fn rebase_pull_leaves_an_uncommitted_change_where_rebases_must_not_autostash() {
    assert_eq!(
        refused_pull(&[("rebase.autostash", "false")], Some(PullStrategy::Rebase)),
        (Code::RemoteError, "one\ntwo\nTHREE\n".to_owned())
    );
}

fn head_parents(ctx: &TestContext) -> Vec<String> {
    let repo = ctx.repo();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    head.parents()
        .map(|parent| parent.summary().unwrap().unwrap_or("").to_string())
        .collect()
}

#[test]
fn pull_merges_a_branch_that_diverged_from_its_upstream() {
    let ctx = diverged_apart();

    ctx.remote().pull(None).unwrap();

    assert_eq!(head_parents(&ctx), ["Local commit", "Remote commit"]);
}

#[test]
fn pull_rebases_when_the_repository_asks_pulls_to_rebase() {
    let ctx = diverged_apart();
    set_config(&ctx, &[("pull.rebase", "true")]);

    ctx.remote().pull(None).unwrap();

    assert_eq!(head_parents(&ctx), ["Remote commit"]);
}

#[test]
fn pull_refuses_to_merge_when_the_repository_allows_only_fast_forwards() {
    let ctx = diverged_apart();
    set_config(&ctx, &[("pull.ff", "only")]);

    ctx.remote().pull(None).unwrap_err();

    assert_eq!(head_parents(&ctx), ["Initial commit"]);
}

/// A barrier a git hook or helper script waits on. The script writes `started`, which
/// lets the test go on, and then blocks on `release`, so only a cancel ends it. Dropping
/// the barrier writes `started` itself, so a test whose pull ended before the script
/// ran fails instead of waiting on a reader nobody will wake.
#[cfg(unix)]
struct ScriptBarrier {
    dir: tempfile::TempDir,
}

#[cfg(unix)]
impl ScriptBarrier {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        for fifo in ["started", "release"] {
            let path = std::ffi::CString::new(dir.path().join(fifo).to_str().unwrap()).unwrap();
            // SAFETY: `path` is a NUL-terminated string that outlives the call.
            assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
        }
        Self { dir }
    }

    fn write_script(&self, path: &Path, after_release: &str) {
        std::fs::write(
            path,
            format!(
                "#!/bin/sh\necho started > {}\nread _ < {}\n{after_release}",
                shell_quote(&self.dir.path().join("started")),
                shell_quote(&self.dir.path().join("release")),
            ),
        )
        .unwrap();
        std::fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
    }

    fn release(&self) {
        std::fs::write(self.dir.path().join("release"), "\n").unwrap();
    }

    fn wait_started(&self) -> impl FnOnce() + Send + 'static {
        let started = self.dir.path().join("started");
        move || {
            std::fs::read(started).unwrap();
        }
    }
}

#[cfg(unix)]
impl Drop for ScriptBarrier {
    fn drop(&mut self) {
        use std::os::unix::fs::OpenOptionsExt;
        let _ = std::fs::OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(self.dir.path().join("started"));
    }
}

#[cfg(unix)]
fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', r"'\''"))
}

#[cfg(unix)]
#[test]
fn pull_cancelled_during_its_fetch_leaves_the_stash_list_and_the_tree_as_they_were() {
    let ctx = diverged_on_file_txt("true");
    write(&ctx, "notes.txt", "uncommitted notes");
    let barrier = ScriptBarrier::new();
    let upload_pack = barrier.dir.path().join("upload-pack");
    barrier.write_script(&upload_pack, "exec git-upload-pack \"$@\"\n");
    set_config(
        &ctx,
        &[(
            "remote.origin.uploadpack",
            &upload_pack.display().to_string(),
        )],
    );

    let err = ctx
        .remote()
        .pull_cancelled_once(Some(PullStrategy::Rebase), barrier.wait_started())
        .unwrap_err();

    assert_eq!(err.code, Code::Cancelled);
    assert_eq!(err.pull_safety_copy, None);
    assert_eq!(stash_names(&ctx), Vec::<String>::new());
    assert_eq!(read(&ctx, "notes.txt"), "uncommitted notes");
}

#[cfg(unix)]
#[test]
fn pull_cancelled_after_git_took_its_autostash_keeps_the_copy() {
    let ctx = diverged_on_file_txt("true");
    write(&ctx, "notes.txt", "uncommitted notes");
    let barrier = ScriptBarrier::new();
    barrier.write_script(&ctx.repo_path().join(".git/hooks/pre-rebase"), "");

    let err = ctx
        .remote()
        .pull_cancelled_once(Some(PullStrategy::Rebase), barrier.wait_started())
        .unwrap_err();

    assert_eq!(err.code, Code::Cancelled);
    assert_eq!(err.pull_safety_copy.as_deref(), COPY);
    let rebase_dir: Vec<_> = std::fs::read_dir(ctx.repo_path().join(".git/rebase-merge"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(rebase_dir, ["autostash"]);
    let copy = pull_safety_copy_tree(&ctx).expect("the cancelled pull keeps the copy");
    assert_eq!(blob_at(&ctx, copy, "notes.txt"), "uncommitted notes");
}

/// While the pull fetches, a terminal stashes something else, so the copy is no longer
/// at the top of the list when the pull drops it.
#[cfg(unix)]
#[test]
fn pull_that_finishes_clean_drops_its_own_copy_and_not_the_entry_stashed_above_it() {
    let ctx = pushed("true");
    upstream_changes_file_txt(&ctx);
    write(&ctx, "file.txt", "elsewhere");
    let elsewhere = git(&ctx, &["stash", "create", "stashed elsewhere"]);
    git(&ctx, &["checkout", "--", "file.txt"]);
    write(&ctx, "notes.txt", "uncommitted notes");
    let upload_pack = ctx.repo_path().join(".git/stash-then-upload-pack");
    std::fs::write(
        &upload_pack,
        format!(
            "#!/bin/sh\nenv -u GIT_DIR -u GIT_WORK_TREE -u GIT_INDEX_FILE git -C {} stash store -m 'stashed elsewhere' {elsewhere}\nexec git-upload-pack \"$@\"\n",
            shell_quote(ctx.repo_path())
        ),
    )
    .unwrap();
    std::fs::set_permissions(
        &upload_pack,
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .unwrap();
    set_config(
        &ctx,
        &[(
            "remote.origin.uploadpack",
            &upload_pack.display().to_string(),
        )],
    );

    ctx.remote().pull(Some(PullStrategy::Rebase)).unwrap();

    assert_eq!(stash_names(&ctx), ["stashed elsewhere"]);
    assert_eq!(read(&ctx, "notes.txt"), "uncommitted notes");
}

/// A pull and another writer of the same repository overlapping.
mod when_another_writer_runs_meanwhile {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn pull_waiting_for_the_other_writer_leaves_only_its_file_staged() {
        let mut ctx = pushed("true");
        upstream_changes_file_txt(&ctx);

        ctx.act_while_another_writer_stages("a.txt", |ctx| ctx.remote().pull(None))
            .expect("pull failed");

        assert_eq!(read(&ctx, "file.txt"), "remote content");
        assert_eq!(ctx.paths_staged_over_head(), ["a.txt"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_stage_started_while_the_pull_fetches_waits_for_the_pull() {
        let ctx = pushed("true");
        upstream_changes_file_txt(&ctx);
        let barrier = ScriptBarrier::new();
        let upload_pack = barrier.dir.path().join("upload-pack");
        barrier.write_script(&upload_pack, "exec git-upload-pack \"$@\"\n");
        set_config(
            &ctx,
            &[(
                "remote.origin.uploadpack",
                &upload_pack.display().to_string(),
            )],
        );
        write(&ctx, "a.txt", "a");
        let (stage_waits_or_ends, first) = mpsc::channel();
        let waits = stage_waits_or_ends.clone();
        trunk_git::write_gate::on_next_wait(&ctx.repo(), move || {
            let _ = waits.send("waited");
        });

        let (pulled, staged) = std::thread::scope(|scope| {
            let pull = scope.spawn(|| ctx.remote().pull(None));
            barrier.wait_started()();
            let stage = scope.spawn(|| {
                let staged = ctx.stage_file("a.txt");
                let _ = stage_waits_or_ends.send("ended");
                staged
            });
            let stage_first = first.recv().unwrap();
            barrier.release();
            assert_eq!(stage_first, "waited", "the stage ran while git pulled");
            (pull.join().unwrap(), stage.join().unwrap())
        });

        pulled.expect("pull failed");
        staged.expect("stage_file failed");
        assert_eq!(read(&ctx, "file.txt"), "remote content");
        assert_eq!(ctx.paths_staged_over_head(), ["a.txt"]);
    }

    /// Without the cancel reaching the wait, the pull waits for a writer that frees the
    /// gate only once the pull returns, so the test fails by never ending.
    #[test]
    fn pull_cancelled_while_it_waits_for_its_turn_runs_no_git() {
        let ctx = pushed("true");
        upstream_changes_file_txt(&ctx);
        write(&ctx, "notes.txt", "uncommitted notes");
        let (holding_tx, holding) = mpsc::channel();
        let (release, released) = mpsc::channel::<()>();
        let (queued_tx, queued) = mpsc::channel();

        let pulled = std::thread::scope(|scope| {
            let location = ctx.repo_path().to_path_buf();
            scope.spawn(move || {
                let repo = git2::Repository::open(location).unwrap();
                trunk_git::write_gate::hold(&repo, |_| {
                    holding_tx.send(()).unwrap();
                    let _ = released.recv();
                    Ok(())
                })
                .unwrap();
            });
            holding.recv().unwrap();
            trunk_git::write_gate::on_next_wait(&ctx.repo(), move || {
                let _ = queued_tx.send(());
            });
            let pulled = ctx
                .remote()
                .pull_cancelled_once(None, move || queued.recv().unwrap());
            drop(release);
            pulled
        });

        assert_eq!(pulled.unwrap_err().code, Code::Cancelled);
        assert_eq!(read(&ctx, "file.txt"), "base");
        assert_eq!(stash_names(&ctx), Vec::<String>::new());
        assert_eq!(read(&ctx, "notes.txt"), "uncommitted notes");
    }

    #[test]
    fn pull_settles_its_safety_copy_before_the_next_writer_runs() {
        let ctx = pushed("true");
        upstream_changes_file_txt(&ctx);
        write(&ctx, "notes.txt", "uncommitted notes");
        let location = ctx.repo_path().to_path_buf();
        let (stashes_tx, stashes_at_release) = mpsc::channel();
        trunk_git::write_gate::on_next_release(&ctx.repo(), move || {
            let mut repo = git2::Repository::open(location).unwrap();
            let mut names = Vec::new();
            repo.stash_foreach(|_, name, _| {
                names.push(name.to_owned());
                true
            })
            .unwrap();
            let _ = stashes_tx.send(names);
        });

        ctx.remote().pull(None).unwrap();

        assert_eq!(stashes_at_release.recv().unwrap(), Vec::<String>::new());
        assert_eq!(read(&ctx, "notes.txt"), "uncommitted notes");
    }
}

#[test]
fn a_rebasing_pull_that_conflicts_is_named_when_git_gives_no_conflict_advice() {
    let ctx = diverged_on_file_txt("false");
    set_config(&ctx, &[("advice.mergeConflict", "false")]);

    let err = ctx.remote().pull(Some(PullStrategy::Rebase)).unwrap_err();

    assert_eq!(err.code, Code::RebaseConflict);
}

#[test]
fn a_pull_refused_while_a_merge_is_stopped_on_a_conflict_is_no_new_conflict() {
    let ctx = diverged_on_file_txt("false");
    set_config(&ctx, &[("pull.rebase", "false")]);
    ctx.remote().pull(None).unwrap_err();

    let err = ctx.remote().pull(None).unwrap_err();

    assert_eq!(err.code, Code::RemoteError);
}
