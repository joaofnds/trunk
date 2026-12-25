use crate::background_fetch::fixtures::harness::Harness;
use crate::background_fetch::fixtures::remotes::RemoteFixture;

const FIRST_FETCH_MS: u64 = 10_000;

fn opened(fixture: &RemoteFixture) -> Harness {
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());
    harness.set_time_ms(FIRST_FETCH_MS);
    harness
}

mod when_one_remote_is_missing {
    use serde_json::Value;

    use super::*;
    use crate::background_fetch::fixtures::graph::row;
    use crate::background_fetch::fixtures::remotes::remote_outcome;

    fn clone_with_a_missing_remote() -> RemoteFixture {
        let fixture = RemoteFixture::new();
        fixture.add_missing_remote("z-failed");
        fixture
    }

    #[test]
    fn the_healthy_remotes_update_is_published() {
        let fixture = clone_with_a_missing_remote();
        let harness = opened(&fixture);
        let update = fixture.advance_main();

        let report = harness.fetch(fixture.clone.path());

        assert_eq!(report["outcome"], "failed");
        assert_eq!(report["graph_error"], Value::Null);
        assert_eq!(remote_outcome(&report, "origin")["outcome"], "changed");
        assert_eq!(fixture.seen_main(), Some(update));
        let graph = harness.graph(fixture.clone.path());
        assert_eq!(row(&graph, update)["oid"], update.to_string());
    }

    #[test]
    fn the_missing_remote_waits_about_two_minutes_for_its_next_try() {
        let fixture = clone_with_a_missing_remote();
        let harness = opened(&fixture);

        let report = harness.fetch(fixture.clone.path());

        let missing = remote_outcome(&report, "z-failed");
        let wait = missing["retry_at_ms"].as_u64().unwrap() - FIRST_FETCH_MS;
        assert_eq!(missing["outcome"], "failed");
        assert_eq!(missing["last_attempt_ms"], FIRST_FETCH_MS);
        assert_eq!(missing["last_success_ms"], Value::Null);
        assert!((96_000..=120_000).contains(&wait), "waits {wait} ms");
    }

    #[test]
    fn only_the_healthy_remote_is_checked_before_the_next_try() {
        let fixture = clone_with_a_missing_remote();
        let harness = opened(&fixture);
        let first = harness.fetch(fixture.clone.path());
        let retry = remote_outcome(&first, "z-failed")["retry_at_ms"]
            .as_u64()
            .unwrap();
        let update = fixture.advance_main();
        harness.set_time_ms(retry - 1);

        let second = harness.fetch(fixture.clone.path());

        let missing = remote_outcome(&second, "z-failed");
        assert_eq!(missing["outcome"], "skipped_backoff");
        assert_eq!(missing["last_attempt_ms"], FIRST_FETCH_MS);
        assert_eq!(remote_outcome(&second, "origin")["outcome"], "changed");
        assert_eq!(fixture.seen_main(), Some(update));
    }

    #[test]
    fn a_second_failure_doubles_the_wait() {
        let fixture = clone_with_a_missing_remote();
        let harness = opened(&fixture);
        let first = harness.fetch(fixture.clone.path());
        let retry = remote_outcome(&first, "z-failed")["retry_at_ms"]
            .as_u64()
            .unwrap();
        harness.set_time_ms(retry);

        let second = harness.fetch(fixture.clone.path());

        let missing = remote_outcome(&second, "z-failed");
        let wait = missing["retry_at_ms"].as_u64().unwrap() - retry;
        assert_eq!(missing["outcome"], "failed");
        assert_eq!(missing["last_attempt_ms"], retry);
        assert!((192_000..=240_000).contains(&wait), "waits {wait} ms");
        assert_eq!(harness.changes(), []);
    }
}

mod when_a_missing_remote_comes_before_origin {
    use super::*;
    use crate::background_fetch::fixtures::remotes::remote_outcome;

    #[test]
    fn origin_is_still_checked() {
        let fixture = RemoteFixture::new();
        fixture.add_missing_remote("a-missing");
        let harness = opened(&fixture);
        fixture.advance_main();

        let report = harness.fetch(fixture.clone.path());

        assert_eq!(remote_outcome(&report, "a-missing")["outcome"], "failed");
        assert_eq!(remote_outcome(&report, "origin")["outcome"], "changed");
        assert_eq!(report["graph_rebuilds"], 1);
        assert_eq!(harness.changes().len(), 1);
    }
}

mod when_a_remote_does_not_answer {
    use std::sync::mpsc;
    use std::time::Duration;

    use trunk_lib::background_fetch::BackgroundFetch;

    use super::*;
    use crate::background_fetch::fixtures::blocked_remote::BlockedRemote;
    use crate::background_fetch::fixtures::remotes::remote_outcome;
    use crate::common::application::ApplicationHarness;

    #[test]
    fn the_check_is_given_up_at_its_deadline() {
        let (events, _observations) = mpsc::channel();
        let blocked = BlockedRemote::setup(events);
        let fixture = RemoteFixture::with_a_blocked_remote();
        fixture.reach_blocked_through(&blocked.upload_pack());
        let mut harness = Harness::boot(
            ApplicationHarness::setup()
                .with_background_fetch(BackgroundFetch::giving_up_after(Duration::ZERO)),
        );
        harness.open(fixture.clone.path());

        let report = harness.fetch(fixture.clone.path());

        let silent = remote_outcome(&report, "blocked");
        assert_eq!(silent["outcome"], "timed_out");
        assert!(silent["retry_at_ms"].is_u64());
    }
}
