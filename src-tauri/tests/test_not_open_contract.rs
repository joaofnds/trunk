//! Every command seam resolves its repo path through `OpenRepos::path_for`, so
//! they all owe the frontend the same `not_open` code. This suite pins the
//! contract at each seam, where the frontend actually meets it.

use std::path::Path;
use std::sync::Mutex;
use tauri::Manager;
use tauri::async_runtime::block_on;
use tauri::test::MockRuntime;
use trunk_git::branch_name::BranchName;
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::remote_name::RemoteName;
use trunk_git::tag_name::TagName;
use trunk_lib::activity::Activity;
use trunk_lib::commands::branches::{
    Deletions, branch_hold_inner, checkout_branch_inner, checkout_remote_branch_inner,
    commits_only_on_branch_inner, create_branch_inner, delete_branch_inner, fast_forward_to_inner,
    redo_branch_delete_inner, rename_branch_inner, restore_branch_inner,
};
use trunk_lib::commands::commit_actions::{
    ResetMode, checkout_commit_inner, cherry_pick_inner, create_tag_inner, delete_tag_inner,
    reset_to_commit_inner, revert_abort_inner, revert_commit_begin_inner, revert_continue_inner,
    undo_commit_inner,
};
use trunk_lib::commands::history::refresh_commit_graph;
use trunk_lib::commands::interactive_rebase::{
    RebasePreviewTarget, RebaseSource, get_rebase_todo_inner, start_interactive_rebase_blocking,
};
use trunk_lib::commands::operation_state::{
    merge_abort_inner, merge_branch_begin_inner, merge_continue_inner, rebase_abort_inner,
    rebase_branch_inner, rebase_continue_inner, rebase_skip_inner,
};
use trunk_lib::commands::remote::{
    ConfirmedPush, git_pull_inner, git_push_force_inner, git_push_inner,
};
use trunk_lib::state::{CommitCache, GraphCache, OpenRepos, RefVisibilityState, RepoState};

const UNREGISTERED: &str = "/not/a/registered/repo";

fn assert_reports_not_open<T: std::fmt::Debug>(
    seam: impl Fn(&str, &OpenRepos) -> Result<T, TrunkError>,
) {
    let err = seam(UNREGISTERED, &OpenRepos::default()).unwrap_err();

    assert_eq!(err.code, Code::NotOpen);
}

macro_rules! not_open_contract {
    ($($name:ident => $seam:expr;)*) => {
        $(
            #[test]
            fn $name() {
                assert_reports_not_open($seam);
            }
        )*
    };
}

not_open_contract! {
    merge_continue_reports_not_open_for_an_unregistered_repo =>
        |path, state| merge_continue_inner(path, None, state);
    merge_abort_reports_not_open_for_an_unregistered_repo =>
        merge_abort_inner;
    merge_branch_begin_reports_not_open_for_an_unregistered_repo =>
        |path, state| merge_branch_begin_inner(path, "main", state);
    rebase_continue_reports_not_open_for_an_unregistered_repo =>
        |path, state| rebase_continue_inner(path, None, state);
    rebase_skip_reports_not_open_for_an_unregistered_repo =>
        rebase_skip_inner;
    rebase_abort_reports_not_open_for_an_unregistered_repo =>
        rebase_abort_inner;
    rebase_branch_reports_not_open_for_an_unregistered_repo =>
        |path, state| rebase_branch_inner(path, "main", state);
    cherry_pick_reports_not_open_for_an_unregistered_repo =>
        |path, state| cherry_pick_inner(path, a_commit(), state);
    revert_commit_begin_reports_not_open_for_an_unregistered_repo =>
        |path, state| revert_commit_begin_inner(path, a_commit(), state);
    revert_continue_reports_not_open_for_an_unregistered_repo =>
        |path, state| revert_continue_inner(path, Some("a message"), state);
    revert_abort_reports_not_open_for_an_unregistered_repo =>
        revert_abort_inner;
    reset_to_commit_reports_not_open_for_an_unregistered_repo =>
        |path, state| reset_to_commit_inner(path, a_commit(), ResetMode::Hard, state);
    fast_forward_to_reports_not_open_for_an_unregistered_repo =>
        |path, state| fast_forward_to_inner(path, a_commit(), state);
    get_rebase_todo_reports_not_open_for_an_unregistered_repo =>
        |path, state| get_rebase_todo_inner(path, &RebasePreviewTarget::Branch { ref_name: "refs/heads/main".into() }, state);
    delete_branch_reports_not_open_for_an_unregistered_repo =>
        |path, state| delete_branch_inner(path, &a_branch(), None, &Deletions::default(), state);
    restore_branch_reports_not_open_for_an_unregistered_repo =>
        |path, state| restore_branch_inner(path, 1, None, &Deletions::default(), state);
    redo_branch_delete_reports_not_open_for_an_unregistered_repo =>
        |path, state| redo_branch_delete_inner(path, &a_branch(), a_commit(), &Deletions::default(), state);
    branch_hold_reports_not_open_for_an_unregistered_repo =>
        |path, state| branch_hold_inner(path, &a_branch(), state);
    commits_only_on_branch_reports_not_open_for_an_unregistered_repo =>
        |path, state| commits_only_on_branch_inner(path, &a_branch(), state);
    rename_branch_reports_not_open_for_an_unregistered_repo =>
        |path, state| rename_branch_inner(path, &a_branch(), "renamed", state);
    checkout_branch_reports_not_open_for_an_unregistered_repo =>
        |path, state| checkout_branch_inner(path, &a_branch(), state);
    create_branch_reports_not_open_for_an_unregistered_repo =>
        |path, state| create_branch_inner(path, "feature", None, state);
    checkout_remote_branch_reports_not_open_for_an_unregistered_repo =>
        |path, state| checkout_remote_branch_inner(path, "refs/remotes/origin/feature", state);
    checkout_commit_reports_not_open_for_an_unregistered_repo =>
        |path, state| checkout_commit_inner(path, a_commit(), state);
    create_tag_reports_not_open_for_an_unregistered_repo =>
        |path, state| create_tag_inner(path, a_commit(), &a_tag(), "a message", state);
    delete_tag_reports_not_open_for_an_unregistered_repo =>
        |path, state| delete_tag_inner(path, &a_tag(), state);
    undo_commit_reports_not_open_for_an_unregistered_repo =>
        |path, state| undo_commit_inner(path, a_commit(), state);
    start_interactive_rebase_reports_not_open_for_an_unregistered_repo =>
        |path, state| start_interactive_rebase_blocking(
            path,
            &RebaseSource { ref_name: "refs/heads/main".into(), tip_oid: a_commit().to_string() },
            None,
            &[],
            Path::new("/tmp"),
            state,
        );
}

/// Any commit, since a repository that is not open is refused before it is looked for.
fn a_commit() -> CommitId {
    git2::Oid::ZERO_SHA1.into()
}

fn a_branch() -> BranchName {
    "feature".parse().unwrap()
}

fn a_tag() -> TagName {
    "v1".parse().unwrap()
}

fn app_with_no_open_repository() -> tauri::App<MockRuntime> {
    let app = tauri::test::mock_app();
    app.manage(RepoState(Mutex::new(OpenRepos::default())));
    app
}

fn activity() -> Activity {
    trunk_lib::activity::ActivityState::default()
        .acquire()
        .unwrap()
}

#[test]
fn git_pull_reports_not_open_for_an_unregistered_repo() {
    let app = app_with_no_open_repository();

    let err = block_on(git_pull_inner(
        &activity(),
        app.handle(),
        UNREGISTERED,
        None,
    ))
    .unwrap_err();

    assert_eq!(err.code, Code::NotOpen);
}

#[test]
fn git_push_reports_not_open_for_an_unregistered_repo() {
    let app = app_with_no_open_repository();

    let err = block_on(git_push_inner(&activity(), app.handle(), UNREGISTERED)).unwrap_err();

    assert_eq!(err.code, Code::NotOpen);
}

#[test]
fn git_push_force_reports_not_open_for_an_unregistered_repo() {
    let app = app_with_no_open_repository();

    let err = block_on(git_push_force_inner(
        &activity(),
        app.handle(),
        UNREGISTERED,
        ConfirmedPush {
            remote: RemoteName("origin".to_owned()),
            branch: a_branch(),
        },
    ))
    .unwrap_err();

    assert_eq!(err.code, Code::NotOpen);
}

/// The `#[tauri::command]` wrappers hand the frontend a JSON string, not a
/// `TrunkError`, and that string is where `CommitGraph.svelte` reads `code` from.
#[test]
fn a_command_wrapper_carries_not_open_through_its_json() {
    let app = app_with_no_open_repository();
    app.manage(CommitCache::new(GraphCache::default()));
    app.manage(RefVisibilityState::default());

    let error = block_on(refresh_commit_graph(
        activity(),
        UNREGISTERED.to_owned(),
        0,
        None,
        app.state(),
        app.state(),
        app.state(),
    ))
    .unwrap_err();

    assert_eq!(error.code, Code::NotOpen);
}
