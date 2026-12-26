use serde_json::{Value, json};

use crate::background_fetch::fixtures::harness::Harness;
use crate::background_fetch::fixtures::remotes::{RemoteFixture, remote_outcome};

const BACKGROUND_MS: u64 = 10_000;
const USER_MS: u64 = 20_000;

#[test]
fn a_background_check_leaves_what_the_user_fetched_last_in_fetch_head() {
    let fixture = RemoteFixture::new();
    let fetched = format!("{}\t\tbranch 'other' of elsewhere\n", fixture.existing);
    std::fs::write(fixture.fetch_head(), &fetched).unwrap();
    fixture.advance_main();
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());

    let report = harness.fetch(fixture.clone.path());

    assert_eq!(report["outcome"], "changed");
    assert_eq!(
        std::fs::read_to_string(fixture.fetch_head()).unwrap(),
        fetched
    );
}

mod after_the_user_fetches_from_a_remote_that_had_failed {
    use super::*;

    fn fetched_by_the_user() -> (RemoteFixture, Harness, Value) {
        let fixture = RemoteFixture::new();
        let repo = fixture.clone();
        repo.remote_set_url("origin", &fixture.missing_address())
            .unwrap();
        let mut harness = Harness::setup();
        harness.open(fixture.clone.path());
        harness.set_time_ms(BACKGROUND_MS);
        let failed = harness.fetch(fixture.clone.path());
        assert_eq!(remote_outcome(&failed, "origin")["outcome"], "failed");
        repo.remote_set_url("origin", fixture.address()).unwrap();
        harness.set_time_ms(USER_MS);
        let report = harness
            .invoke("git_fetch", json!({ "path": fixture.path() }))
            .unwrap();
        (fixture, harness, report)
    }

    #[test]
    fn the_failure_is_cleared() {
        let (_fixture, _harness, report) = fetched_by_the_user();

        let origin = remote_outcome(&report, "origin");
        assert_eq!(report["outcome"], "unchanged");
        assert_eq!(report["graph_error"], Value::Null);
        assert_eq!(origin["outcome"], "unchanged");
        assert_eq!(origin["last_attempt_ms"], USER_MS);
        assert_eq!(origin["last_success_ms"], USER_MS);
        assert_eq!(origin["retry_at_ms"], Value::Null);
        assert_eq!(origin["error_code"], Value::Null);
        assert_eq!(origin["error_message"], Value::Null);
    }

    #[test]
    fn a_background_check_is_skipped_for_a_minute() {
        let (fixture, harness, _) = fetched_by_the_user();
        let cached = harness.snapshot(fixture.clone.path());
        let changes = harness.changes();
        harness.set_time_ms(USER_MS + 59_999);

        let report = harness.fetch(fixture.clone.path());

        let origin = remote_outcome(&report, "origin");
        assert_eq!(report["outcome"], "skipped_fresh");
        assert_eq!(origin["outcome"], "skipped_fresh");
        assert_eq!(origin["last_success_ms"], USER_MS);
        assert_eq!(harness.changes(), changes);
        assert!(
            harness
                .snapshot(fixture.clone.path())
                .same_capture_as(&cached)
        );
    }

    #[test]
    fn a_background_check_runs_after_a_minute() {
        let (fixture, harness, _) = fetched_by_the_user();
        let due = USER_MS + 60_000;
        harness.set_time_ms(due);

        let report = harness.fetch(fixture.clone.path());

        let origin = remote_outcome(&report, "origin");
        assert_eq!(origin["outcome"], "unchanged");
        assert_eq!(origin["last_attempt_ms"], due);
        assert_eq!(origin["last_success_ms"], due);
    }

    #[test]
    fn background_checks_go_on_a_minute_apart() {
        let (fixture, harness, _) = fetched_by_the_user();
        harness.set_time_ms(USER_MS + 60_000);
        harness.fetch(fixture.clone.path());
        let next = USER_MS + 120_000;
        harness.set_time_ms(next);

        let report = harness.fetch(fixture.clone.path());

        let origin = remote_outcome(&report, "origin");
        assert_eq!(origin["outcome"], "unchanged");
        assert_eq!(origin["last_success_ms"], next);
    }
}

mod after_the_user_pulls_while_another_remote_backs_off {
    use super::*;

    struct Pulled {
        fixture: RemoteFixture,
        harness: Harness,
        before: Value,
        report: Value,
    }

    fn pulled() -> Pulled {
        let fixture = RemoteFixture::new();
        fixture.add_missing_remote("z-failed");
        let mut harness = Harness::setup();
        harness.open(fixture.clone.path());
        harness.set_time_ms(BACKGROUND_MS);
        let before = harness.fetch(fixture.clone.path());
        fixture.advance_main();
        harness.set_time_ms(USER_MS);
        let mut pulled = harness
            .invoke(
                "git_pull",
                json!({ "path": fixture.path(), "strategy": "ff-only" }),
            )
            .unwrap();

        Pulled {
            fixture,
            harness,
            before,
            report: pulled["fetched"].take(),
        }
    }

    #[test]
    fn the_pulled_remote_counts_as_checked() {
        let Pulled {
            fixture, report, ..
        } = pulled();

        let origin = remote_outcome(&report, "origin");
        assert_eq!(
            fixture.clone().head().unwrap().target(),
            fixture.seen_main()
        );
        assert_eq!(report["graph_error"], Value::Null);
        assert_eq!(origin["outcome"], "unchanged");
        assert_eq!(origin["last_attempt_ms"], USER_MS);
        assert_eq!(origin["last_success_ms"], USER_MS);
        assert_eq!(origin["retry_at_ms"], Value::Null);
        assert_eq!(origin["error_code"], Value::Null);
    }

    #[test]
    fn the_other_remote_keeps_its_failure() {
        let Pulled { before, report, .. } = pulled();

        assert_eq!(
            remote_outcome(&report, "z-failed"),
            remote_outcome(&before, "z-failed")
        );
    }

    #[test]
    fn the_next_background_check_skips_both_remotes() {
        let Pulled {
            fixture,
            harness,
            before,
            ..
        } = pulled();
        let cached = harness.snapshot(fixture.clone.path());
        let changes = harness.changes();

        let report = harness.fetch(fixture.clone.path());

        let origin = remote_outcome(&report, "origin");
        let other = remote_outcome(&report, "z-failed");
        let failed = remote_outcome(&before, "z-failed");
        assert_eq!(origin["outcome"], "skipped_fresh");
        assert_eq!(origin["last_success_ms"], USER_MS);
        assert_eq!(other["outcome"], "skipped_backoff");
        assert_eq!(other["last_attempt_ms"], failed["last_attempt_ms"]);
        assert_eq!(other["retry_at_ms"], failed["retry_at_ms"]);
        assert_eq!(other["error_code"], failed["error_code"]);
        assert_eq!(harness.changes(), changes);
        assert!(
            harness
                .snapshot(fixture.clone.path())
                .same_capture_as(&cached)
        );
    }
}
