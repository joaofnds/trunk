//! A command on a repository that is not open answers `not_open`, whichever of the two
//! ways it opens one.

use std::sync::Mutex;
use tauri::Manager;
use tauri::async_runtime::block_on;
use tauri::test::MockRuntime;
use trunk_git::error::Code;
use trunk_lib::activity::Activity;
use trunk_lib::commands::history::refresh_commit_graph;
use trunk_lib::remote::RemoteCommand;
use trunk_lib::state::{CommitCache, GraphCache, OpenRepos, RefVisibilityState, RepoState};

const UNREGISTERED: &str = "/not/a/registered/repo";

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
fn a_remote_command_reports_not_open_for_an_unregistered_repo() {
    let app = app_with_no_open_repository();
    let activity = activity();

    let refused = RemoteCommand::on(&activity, app.handle(), UNREGISTERED).err();

    assert_eq!(refused.map(|error| error.code), Some(Code::NotOpen));
}

/// What the window reads `code` from to tell a closed repository from a failure.
#[test]
fn a_command_reports_not_open_for_an_unregistered_repo() {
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
