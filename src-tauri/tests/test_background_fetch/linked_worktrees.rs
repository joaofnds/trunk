use git2::Repository;
use serde_json::{Value, json};
use std::path::PathBuf;
use trunk_lib::watcher::RepoChanged;

use crate::common::graph_shapes::sig_at;
use crate::fixtures::graph::{has_ref, head_oid};
use crate::fixtures::harness::Harness;
use crate::fixtures::remotes::RemoteFixture;

struct LinkedWorktree {
    _directory: tempfile::TempDir,
    path: PathBuf,
}

impl LinkedWorktree {
    fn new(fixture: &RemoteFixture) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("linked");
        let repo = fixture.clone();
        repo.reference("refs/heads/topic", fixture.existing, false, "fixture")
            .unwrap();
        let reference = repo.find_reference("refs/heads/topic").unwrap();
        repo.worktree(
            "linked",
            &path,
            Some(git2::WorktreeAddOptions::new().reference(Some(&reference))),
        )
        .unwrap();
        Self {
            _directory: directory,
            path,
        }
    }
}

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn a_shared_ref_update_preserves_each_worktrees_head_dirtiness_and_visibility() {
    let fixture = RemoteFixture::new();
    let linked = LinkedWorktree::new(&fixture);
    let mut repo = fixture.clone();
    std::fs::write(fixture.clone.path().join("README.md"), "saved change").unwrap();
    let stash = repo
        .stash_save(&sig_at(1_700_100_000), "Saved change", None)
        .unwrap();
    std::fs::write(linked.path.join("README.md"), "unsaved change").unwrap();
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());
    harness.open(&linked.path);
    harness.invoke("set_ref_visibility", json!({
        "path": fixture.clone.path().to_str().unwrap(),
        "visibility": { "hiddenRefs": ["refs/remotes/origin/other"], "hiddenStashes": [] }, "loaded": 0,
    })).unwrap();
    let before_a = harness.snapshot(fixture.clone.path());
    let before_b = harness.snapshot(&linked.path);
    fixture.advance_main();

    let report = harness.fetch(fixture.clone.path());
    let graph_a = harness.graph(fixture.clone.path());
    let graph_b = harness.graph(&linked.path);
    let expected_a = serde_json::to_value(
        trunk_git::graph::snapshot(&mut fixture.clone(), before_a.visibility()).unwrap(),
    )
    .unwrap();
    let expected_b = serde_json::to_value(
        trunk_git::graph::snapshot(
            &mut Repository::open(&linked.path).unwrap(),
            before_b.visibility(),
        )
        .unwrap(),
    )
    .unwrap();
    let wip_a = harness
        .invoke(
            "get_wip_diff_stats",
            json!({ "path": fixture.clone.path().to_str().unwrap() }),
        )
        .unwrap();
    let wip_b = harness
        .invoke(
            "get_wip_diff_stats",
            json!({ "path": linked.path.to_str().unwrap() }),
        )
        .unwrap();

    assert_eq!(report["outcome"], "changed");
    assert_eq!(report["graph_error"], Value::Null);
    assert_eq!(head_oid(&graph_a), fixture.root.to_string());
    assert_eq!(head_oid(&graph_b), fixture.existing.to_string());
    assert_eq!(wip_a["files_changed"], 0);
    assert_eq!(wip_b["files_changed"], 1);
    assert_eq!(graph_a["commits"], expected_a["commits"]);
    assert_eq!(graph_b["commits"], expected_b["commits"]);
    assert!(
        graph_a["commits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["is_stash"] == true && row["oid"] == stash.to_string())
    );
    assert!(
        graph_b["commits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["is_stash"] == true && row["oid"] == stash.to_string())
    );
    assert!(!has_ref(&graph_a, "refs/remotes/origin/other"));
    assert!(has_ref(&graph_b, "refs/remotes/origin/other"));
    assert_eq!(
        harness.snapshot(fixture.clone.path()).visibility(),
        before_a.visibility()
    );
    assert_eq!(
        harness.snapshot(&linked.path).visibility(),
        before_b.visibility()
    );
    assert!(
        !harness
            .snapshot(fixture.clone.path())
            .same_capture_as(&before_a)
    );
    assert!(!harness.snapshot(&linked.path).same_capture_as(&before_b));
    let mut changes = harness.changes();
    changes.sort_unstable_by(|a, b| a.repo.cmp(&b.repo));
    let mut expected = vec![
        RepoChanged {
            repo: fixture.clone.path().to_str().unwrap().to_owned(),
            paths: Vec::new(),
            graph_revision: graph_a["revision"].as_u64(),
            refs_only: true,
            command_completed: false,
        },
        RepoChanged {
            repo: linked.path.to_str().unwrap().to_owned(),
            paths: Vec::new(),
            graph_revision: graph_b["revision"].as_u64(),
            refs_only: true,
            command_completed: false,
        },
    ];
    expected.sort_unstable_by(|a, b| a.repo.cmp(&b.repo));
    assert_eq!(changes, expected);
    assert!(harness.reconcile(fixture.clone.path()).is_none());
    assert!(harness.reconcile(&linked.path).is_none());
}

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn each_linked_worktree_fetches_its_private_destination_and_fetch_head() {
    let fixture = RemoteFixture::new();
    let linked = LinkedWorktree::new(&fixture);
    fixture
        .clone()
        .config()
        .unwrap()
        .set_str(
            "remote.origin.fetch",
            "+refs/heads/main:refs/worktree/from-origin",
        )
        .unwrap();
    let repo_a = fixture.clone();
    let repo_b = Repository::open(&linked.path).unwrap();
    let fetch_head_a = repo_a.path().join("FETCH_HEAD");
    let fetch_head_b = repo_b.path().join("FETCH_HEAD");
    let _ = std::fs::remove_file(&fetch_head_a);
    let _ = std::fs::remove_file(&fetch_head_b);
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());
    harness.open(&linked.path);
    let oid = fixture.advance_main();

    let report_a = harness.fetch(fixture.clone.path());
    let first_fetch_head = std::fs::read_to_string(&fetch_head_a).unwrap();
    let private_b_before = repo_b
        .find_reference("refs/worktree/from-origin")
        .err()
        .unwrap()
        .code();
    let report_b = harness.fetch(&linked.path);

    assert_eq!(report_a["outcome"], "changed");
    assert_eq!(report_b["outcome"], "changed");
    assert_eq!(private_b_before, git2::ErrorCode::NotFound);
    assert_eq!(
        repo_a
            .find_reference("refs/worktree/from-origin")
            .unwrap()
            .target(),
        Some(oid)
    );
    assert_eq!(
        repo_b
            .find_reference("refs/worktree/from-origin")
            .unwrap()
            .target(),
        Some(oid)
    );
    assert!(first_fetch_head.contains(&oid.to_string()));
    assert!(
        std::fs::read_to_string(fetch_head_b)
            .unwrap()
            .contains(&oid.to_string())
    );
    assert_eq!(
        std::fs::read_to_string(fetch_head_a).unwrap(),
        first_fetch_head
    );
}
