use serde_json::{Value, json};
use std::path::Path;
use trunk_git::test_repo::by;
use trunk_lib::repo_changed::{RepoChanged, WhatChanged};

use crate::background_fetch::fixtures::blocked_fetch::BlockedFetch;
use crate::background_fetch::fixtures::graph::{has_stash, refs, row, rows};
use crate::background_fetch::fixtures::remotes::RemoteFixture;

fn assert_reported_during_the_fetch(change: &RepoChanged, blocked: &BlockedFetch) {
    assert_eq!(change.repo, *blocked.path());
    assert!(matches!(change.change, WhatChanged::Files { .. }));
    assert!(
        blocked.holds_the_repository(),
        "a local change must be delivered before the fetch reservation is released"
    );
}

fn edit_readme(fixture: &RemoteFixture) {
    std::fs::write(fixture.clone.path().join("README.md"), "edited\n").unwrap();
}

fn answer(blocked: &BlockedFetch, command: &str) -> Value {
    blocked
        .harness
        .invoke(command, json!({ "path": blocked.path() }))
        .unwrap()
}

fn refreshed_graph(blocked: &BlockedFetch) -> Value {
    blocked
        .harness
        .invoke(
            "refresh_commit_graph",
            json!({ "path": blocked.path(), "loaded": 200, "shownRevision": 0 }),
        )
        .unwrap()
}

#[test]
fn an_edited_file_is_reported() {
    let blocked = BlockedFetch::at_a_remote_while_watched(RemoteFixture::with_a_blocked_remote());

    edit_readme(&blocked.fixture);

    let change = blocked.next_change_to(&["README.md"]);
    assert_reported_during_the_fetch(&change, &blocked);
    let status = answer(&blocked, "get_status");
    assert_eq!(status["unstaged"][0]["path"], "README.md");
}

#[test]
fn a_staged_file_is_reported() {
    let blocked = BlockedFetch::at_a_remote_while_watched(RemoteFixture::with_a_blocked_remote());
    edit_readme(&blocked.fixture);
    let repo = blocked.fixture.clone();
    let mut index = repo.index().unwrap();

    index.add_path(Path::new("README.md")).unwrap();
    index.write().unwrap();

    let change = blocked.next_change_to(&[".git/index"]);
    assert_reported_during_the_fetch(&change, &blocked);
    let status = answer(&blocked, "get_status");
    assert_eq!(status["staged"][0]["path"], "README.md");
    assert_eq!(status["unstaged"], json!([]));
    assert_eq!(answer(&blocked, "get_wip_diff_stats")["files_changed"], 1);
}

#[test]
fn a_moved_head_is_reported() {
    let blocked = BlockedFetch::at_a_remote_while_watched(RemoteFixture::with_a_blocked_remote());
    let root = blocked.fixture.root;

    blocked.fixture.clone().set_head_detached(root).unwrap();

    let change = blocked.next_change_to(&[".git/HEAD"]);
    assert_reported_during_the_fetch(&change, &blocked);
    let graph = refreshed_graph(&blocked);
    let main = refs(&graph)
        .find(|reference| reference["name"] == "refs/heads/main")
        .unwrap();
    assert_eq!(row(&graph, root)["column"], 0);
    assert_eq!(main["is_head"], false);
}

#[test]
fn a_changed_upstream_is_reported() {
    let blocked = BlockedFetch::at_a_remote_while_watched(RemoteFixture::with_a_blocked_remote());

    blocked
        .fixture
        .clone()
        .config()
        .unwrap()
        .set_str("branch.main.merge", "refs/heads/other")
        .unwrap();

    let change = blocked.next_change_to(&[".git/config"]);
    assert_reported_during_the_fetch(&change, &blocked);
    let listed = answer(&blocked, "list_refs");
    assert_eq!(listed["local"][0]["name"], "main");
    assert_eq!(listed["local"][0]["upstream"], "origin/other");
}

#[test]
fn a_dropped_stash_is_reported() {
    let fixture = RemoteFixture::with_a_blocked_remote();
    edit_readme(&fixture);
    let stash = fixture
        .clone()
        .stash_save(&by("T", 1_700_100_000), "Saved before fetch", None)
        .unwrap();
    let blocked = BlockedFetch::at_a_remote_while_watched(fixture);
    let before = blocked.harness.graph(blocked.fixture.clone.path());
    assert!(has_stash(&before, stash));

    blocked.fixture.clone().stash_drop(0).unwrap();

    let change = blocked.next_change_to(&[".git/refs/stash", ".git/logs/refs/stash"]);
    assert_reported_during_the_fetch(&change, &blocked);
    let graph = refreshed_graph(&blocked);
    assert!(rows(&graph).iter().all(|row| row["is_stash"] == false));
    assert_eq!(answer(&blocked, "list_refs")["stashes"], json!([]));
}
