use serde_json::{Value, json};
use tauri::Manager;
use trunk_lib::background_fetch::BackgroundFetch;

use crate::fixtures::harness::Harness;
use crate::fixtures::remotes::{RemoteFixture, remote_outcome};

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn a_failed_remote_backs_off_while_healthy_updates_are_published() {
    let fixture = RemoteFixture::new();
    fixture
        .clone()
        .remote(
            "z-failed",
            fixture.remote.path().join("missing.git").to_str().unwrap(),
        )
        .unwrap();
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());
    let clock = harness.app().state::<BackgroundFetch>();
    clock.set_time_ms(10_000);
    let oid = fixture.advance_main();

    let first = harness.fetch(fixture.clone.path());
    let first_graph = harness.graph(fixture.clone.path());
    let first_fetch_head =
        std::fs::read_to_string(fixture.clone().path().join("FETCH_HEAD")).unwrap();
    let first_target = fixture
        .clone()
        .find_reference("refs/remotes/origin/main")
        .unwrap()
        .target();
    let first_failed = remote_outcome(&first, "z-failed");
    let first_retry = first_failed["retry_at_ms"].as_u64().unwrap();
    let first_attempt = first_failed["last_attempt_ms"].as_u64().unwrap();
    assert_eq!(first_attempt, 10_000);
    assert!((96_000..=120_000).contains(&(first_retry - first_attempt)));
    fixture
        .remote()
        .reference("refs/heads/main", fixture.existing, true, "fixture")
        .unwrap();
    clock.set_time_ms(first_retry - 1);
    let second = harness.fetch(fixture.clone.path());

    assert_eq!(first["outcome"], "failed");
    assert_eq!(remote_outcome(&first, "z-failed")["outcome"], "failed");
    assert_eq!(
        remote_outcome(&first, "z-failed")["last_success_ms"],
        Value::Null
    );
    assert!(
        remote_outcome(&first, "z-failed")["retry_at_ms"]
            .as_u64()
            .unwrap()
            > remote_outcome(&first, "z-failed")["last_attempt_ms"]
                .as_u64()
                .unwrap()
    );
    assert_eq!(remote_outcome(&first, "origin")["outcome"], "changed");
    assert_eq!(first["graph_error"], Value::Null);
    assert_eq!(first_target, Some(oid));
    assert!(
        first_fetch_head.contains(&oid.to_string()),
        "a later remote failure must preserve the healthy remote's fetch metadata"
    );
    assert!(
        first_graph["commits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["oid"] == oid.to_string())
    );
    assert_eq!(
        remote_outcome(&second, "z-failed")["outcome"],
        "skipped_backoff"
    );
    assert_eq!(
        remote_outcome(&second, "z-failed")["last_attempt_ms"],
        remote_outcome(&first, "z-failed")["last_attempt_ms"]
    );
    assert_eq!(
        remote_outcome(&first, "z-failed")["last_attempt_ms"],
        10_000
    );
    assert_eq!(
        remote_outcome(&first, "z-failed")["retry_at_ms"],
        first_retry
    );
    assert_eq!(remote_outcome(&second, "origin")["outcome"], "changed");
    assert!(remote_outcome(&second, "origin")["last_success_ms"].is_u64());
    assert_eq!(
        fixture
            .clone()
            .find_reference("refs/remotes/origin/main")
            .unwrap()
            .target(),
        Some(fixture.existing)
    );
    assert_eq!(harness.changes().len(), 2);

    clock.set_time_ms(first_retry);
    let retried = harness.fetch(fixture.clone.path());
    assert_eq!(remote_outcome(&retried, "z-failed")["outcome"], "failed");
    assert_eq!(
        remote_outcome(&retried, "z-failed")["last_attempt_ms"],
        first_retry
    );
    let second_retry = remote_outcome(&retried, "z-failed")["retry_at_ms"]
        .as_u64()
        .unwrap();
    assert!((192_000..=240_000).contains(&(second_retry - first_retry)));
    assert_eq!(harness.changes().len(), 2);
}

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn failed_and_unsupported_remotes_before_origin_do_not_preserve_stale_fetch_head() {
    let fixture = RemoteFixture::new();
    let repo = fixture.clone();
    repo.remote(
        "a-missing",
        fixture.remote.path().join("missing.git").to_str().unwrap(),
    )
    .unwrap();
    repo.remote("b-unsupported", fixture.remote.path().to_str().unwrap())
        .unwrap();
    repo.config()
        .unwrap()
        .set_str("remote.b-unsupported.uploadpack", "custom-upload-pack")
        .unwrap();
    let fetch_head = repo.path().join("FETCH_HEAD");
    let stale = format!("{}\t\tbranch 'stale' of stale\n", fixture.root);
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());
    std::fs::write(&fetch_head, stale.as_bytes()).unwrap();
    let updated = fixture.advance_main();

    let first = harness.fetch(fixture.clone.path());
    let first_metadata = std::fs::read(&fetch_head).unwrap();
    let first_lines = String::from_utf8(first_metadata.clone()).unwrap();
    let mut first_oids: Vec<String> = first_lines
        .lines()
        .map(|line| line.split_whitespace().next().unwrap().to_owned())
        .collect();
    first_oids.sort();
    let mut expected_oids = vec![updated.to_string(), fixture.existing.to_string()];
    expected_oids.sort();

    assert_eq!(remote_outcome(&first, "a-missing")["outcome"], "failed");
    assert_eq!(
        remote_outcome(&first, "b-unsupported")["outcome"],
        "unsupported"
    );
    assert_eq!(remote_outcome(&first, "origin")["outcome"], "changed");
    assert_eq!(first["graph_rebuilds"], 1);
    assert_eq!(
        first_lines.lines().count(),
        2,
        "only origin's branches belong in FETCH_HEAD"
    );
    assert_eq!(first_oids, expected_oids);
    assert!(!first_lines.contains("stale"));

    let path = fixture.clone.path().to_str().unwrap();
    harness
        .invoke("close_repo", json!({ "path": path }))
        .unwrap();
    harness.open(fixture.clone.path());
    let second = harness.fetch(fixture.clone.path());
    let second_metadata = std::fs::read(&fetch_head).unwrap();

    assert_eq!(remote_outcome(&second, "a-missing")["outcome"], "failed");
    assert_eq!(
        remote_outcome(&second, "b-unsupported")["outcome"],
        "unsupported"
    );
    assert_eq!(remote_outcome(&second, "origin")["outcome"], "unchanged");
    assert_eq!(second["graph_rebuilds"], 0);
    assert_eq!(
        second_metadata, first_metadata,
        "reopening and retrying must not accumulate FETCH_HEAD lines"
    );
    assert_eq!(harness.changes().len(), 1);
}

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn a_successful_manual_fetch_clears_failure_and_suppresses_an_immediate_background_check() {
    let fixture = RemoteFixture::new();
    let repo = fixture.clone();
    repo.remote_set_url(
        "origin",
        fixture.remote.path().join("missing.git").to_str().unwrap(),
    )
    .unwrap();
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());
    let clock = harness.app().state::<BackgroundFetch>();
    clock.set_time_ms(10_000);
    let failed = harness.fetch(fixture.clone.path());
    assert_eq!(remote_outcome(&failed, "origin")["outcome"], "failed");
    assert!(remote_outcome(&failed, "origin")["error_code"].is_string());
    repo.remote_set_url("origin", fixture.remote.path().to_str().unwrap())
        .unwrap();
    clock.set_time_ms(20_000);

    let manual = harness
        .invoke(
            "git_fetch",
            json!({ "path": fixture.clone.path().to_str().unwrap() }),
        )
        .unwrap();
    let cached = harness.snapshot(fixture.clone.path());
    let changes = harness.changes();
    let automatic = harness.fetch(fixture.clone.path());

    assert_eq!(manual["outcome"], "unchanged");
    assert_eq!(manual["graph_error"], Value::Null);
    let success = remote_outcome(&manual, "origin");
    assert_eq!(success["outcome"], "unchanged");
    assert_eq!(remote_outcome(&failed, "origin")["last_attempt_ms"], 10_000);
    assert_eq!(success["last_success_ms"], 20_000);
    assert_eq!(success["last_attempt_ms"], success["last_success_ms"]);
    assert_eq!(success["retry_at_ms"], Value::Null);
    assert_eq!(success["error_code"], Value::Null);
    assert_eq!(success["error_message"], Value::Null);
    assert_eq!(automatic["outcome"], "skipped_fresh");
    assert_eq!(
        remote_outcome(&automatic, "origin")["outcome"],
        "skipped_fresh"
    );
    assert_eq!(
        remote_outcome(&automatic, "origin")["last_success_ms"],
        success["last_success_ms"]
    );
    assert!(
        harness
            .snapshot(fixture.clone.path())
            .same_capture_as(&cached)
    );
    assert_eq!(harness.changes(), changes);

    clock.set_time_ms(79_999);
    let still_fresh = harness.fetch(fixture.clone.path());
    assert_eq!(
        remote_outcome(&still_fresh, "origin")["outcome"],
        "skipped_fresh"
    );
    clock.set_time_ms(80_000);
    let due = harness.fetch(fixture.clone.path());
    assert_eq!(remote_outcome(&due, "origin")["outcome"], "unchanged");
    assert_eq!(remote_outcome(&due, "origin")["last_attempt_ms"], 80_000);
    assert_eq!(remote_outcome(&due, "origin")["last_success_ms"], 80_000);

    clock.set_time_ms(140_000);
    let next = harness.fetch(fixture.clone.path());
    assert_eq!(remote_outcome(&next, "origin")["outcome"], "unchanged");
    assert_eq!(remote_outcome(&next, "origin")["last_attempt_ms"], 140_000);
    assert_eq!(remote_outcome(&next, "origin")["last_success_ms"], 140_000);
}

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn a_successful_manual_pull_resets_only_its_healthy_upstream_remote() {
    let fixture = RemoteFixture::new();
    fixture
        .clone()
        .remote(
            "z-failed",
            fixture.remote.path().join("missing.git").to_str().unwrap(),
        )
        .unwrap();
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());
    let clock = harness.app().state::<BackgroundFetch>();
    clock.set_time_ms(10_000);
    let previous = harness.fetch(fixture.clone.path());
    assert_eq!(remote_outcome(&previous, "origin")["outcome"], "unchanged");
    assert_eq!(remote_outcome(&previous, "z-failed")["outcome"], "failed");
    let oid = fixture.advance_main();
    clock.set_time_ms(20_000);

    let pulled = harness
        .invoke(
            "git_pull",
            json!({ "path": fixture.clone.path().to_str().unwrap(), "strategy": "ff-only" }),
        )
        .unwrap();
    let cached = harness.snapshot(fixture.clone.path());
    let changes = harness.changes();
    let automatic = harness.fetch(fixture.clone.path());

    assert_eq!(fixture.clone().head().unwrap().target(), Some(oid));
    assert_eq!(pulled["graph_error"], Value::Null);
    let healthy = remote_outcome(&pulled, "origin");
    assert_eq!(healthy["outcome"], "unchanged");
    assert!(
        healthy["last_success_ms"].as_u64().unwrap()
            >= remote_outcome(&previous, "origin")["last_success_ms"]
                .as_u64()
                .unwrap()
    );
    assert_eq!(healthy["last_attempt_ms"], healthy["last_success_ms"]);
    assert_eq!(healthy["retry_at_ms"], Value::Null);
    assert_eq!(healthy["error_code"], Value::Null);
    assert_eq!(
        remote_outcome(&pulled, "z-failed"),
        remote_outcome(&previous, "z-failed")
    );
    assert_eq!(
        remote_outcome(&automatic, "origin")["outcome"],
        "skipped_fresh"
    );
    assert_eq!(
        remote_outcome(&automatic, "origin")["last_success_ms"],
        healthy["last_success_ms"]
    );
    assert_eq!(
        remote_outcome(&automatic, "z-failed")["outcome"],
        "skipped_backoff"
    );
    assert_eq!(
        remote_outcome(&automatic, "z-failed")["last_attempt_ms"],
        remote_outcome(&previous, "z-failed")["last_attempt_ms"]
    );
    assert_eq!(
        remote_outcome(&automatic, "z-failed")["retry_at_ms"],
        remote_outcome(&previous, "z-failed")["retry_at_ms"]
    );
    assert_eq!(
        remote_outcome(&automatic, "z-failed")["error_code"],
        remote_outcome(&previous, "z-failed")["error_code"]
    );
    assert!(
        harness
            .snapshot(fixture.clone.path())
            .same_capture_as(&cached)
    );
    assert_eq!(harness.changes(), changes);
}
