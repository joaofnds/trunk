use trunk_lib::repo_changed::{RepoChanged, WhatChanged};

use crate::remote::fixtures::divergence::diverged_on_file_txt;

#[test]
fn a_pull_that_stops_on_a_conflict_tells_the_windows_what_it_left() {
    let ctx = diverged_on_file_txt("false");
    ctx.set_config(&[("pull.rebase", "false")]);
    let remote = ctx.remote();
    let changes = remote.announced_changes();

    remote.pull(None).unwrap_err();

    assert_eq!(
        changes.try_recv(),
        Ok(RepoChanged {
            repo: ctx.path().clone(),
            change: WhatChanged::Command { revision: None }
        })
    );
}

#[test]
fn a_fetch_one_remote_failed_tells_the_windows_what_the_others_brought() {
    let ctx = diverged_on_file_txt("false");
    ctx.repo()
        .remote("gone", "/nowhere/this-remote-is-gone.git")
        .unwrap();
    let remote = ctx.remote();
    let changes = remote.announced_changes();

    remote.fetch().unwrap_err();

    assert_eq!(
        changes.try_recv(),
        Ok(RepoChanged {
            repo: ctx.path().clone(),
            change: WhatChanged::Command { revision: None }
        })
    );
}
