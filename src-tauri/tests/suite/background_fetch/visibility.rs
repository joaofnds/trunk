use serde_json::{Value, json};
use tauri::Manager;
use trunk_lib::state::CommitCache;

use crate::background_fetch::fixtures::graph::has_ref;
use crate::background_fetch::fixtures::harness::Harness;
use crate::background_fetch::fixtures::remotes::{RemoteFixture, remote_outcome};

#[test]
fn cached_visibility_changes_preserve_the_capture_without_a_repository_read() {
    let fixture = RemoteFixture::new();
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());
    let before = harness.snapshot(fixture.clone.path());
    let git_dir = fixture.clone().path().to_path_buf();
    let parked = fixture.clone.path().join("parked-git");
    std::fs::rename(&git_dir, &parked).unwrap();

    let changed = harness.invoke(
        "set_ref_visibility",
        json!({
            "path": fixture.clone.path().to_str().unwrap(),
            "visibility": { "hiddenRefs": ["refs/remotes/origin/other"], "hiddenStashes": [] },
            "loaded": 200,
        }),
    );
    std::fs::rename(&parked, &git_dir).unwrap();
    let changed = changed.unwrap();

    assert!(
        harness
            .snapshot(fixture.clone.path())
            .same_capture_as(&before)
    );
    assert!(!has_ref(&changed, "refs/remotes/origin/other"));
}

#[test]
fn uncached_visibility_capture_is_stamped_for_the_next_unchanged_fetch() {
    let fixture = RemoteFixture::new();
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());
    let path = fixture.clone.path().to_str().unwrap();
    let warmed = harness.fetch(fixture.clone.path());
    assert_eq!(warmed["graph_error"], Value::Null);
    assert!(matches!(
        remote_outcome(&warmed, "origin")["outcome"].as_str(),
        Some("changed" | "unchanged")
    ));

    // Keep the repository registered while forcing the visibility command down
    // its uncached capture path, as when the first graph has not landed yet.
    harness.app().state::<CommitCache>().open_session(path);
    let visible = harness
        .invoke(
            "set_ref_visibility",
            json!({
                "path": path,
                "visibility": {
                    "hiddenRefs": ["refs/remotes/origin/other"],
                    "hiddenStashes": []
                },
                "loaded": 0,
            }),
        )
        .unwrap();
    let before = harness.snapshot(fixture.clone.path());
    let changes = harness.changes();
    assert!(!has_ref(&visible, "refs/remotes/origin/other"));

    let report = harness.fetch(fixture.clone.path());
    let after = harness.snapshot(fixture.clone.path());

    assert_eq!(report["outcome"], "unchanged");
    assert_eq!(report["graph_rebuilds"], 0);
    assert!(after.same_capture_as(&before));
    assert_eq!(after.visibility(), before.visibility());
    assert!(!has_ref(
        &harness.graph(fixture.clone.path()),
        "refs/remotes/origin/other"
    ));
    assert_eq!(harness.changes(), changes);
}
