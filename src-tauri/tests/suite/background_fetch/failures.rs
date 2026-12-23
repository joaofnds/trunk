use crate::background_fetch::fixtures::harness::Harness;
use crate::background_fetch::fixtures::remotes::RemoteFixture;

const FIRST_FETCH_MS: u64 = 10_000;

/// Open the clone with the background fetches' clock at the first fetch.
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
    fn the_healthy_remotes_lines_stay_in_fetch_head() {
        let fixture = clone_with_a_missing_remote();
        let harness = opened(&fixture);
        let update = fixture.advance_main();

        harness.fetch(fixture.clone.path());

        let fetch_head = std::fs::read_to_string(fixture.fetch_head()).unwrap();
        assert!(fetch_head.contains(&update.to_string()));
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

mod when_failed_and_unsupported_remotes_come_before_origin {
    use super::*;
    use crate::background_fetch::fixtures::remotes::remote_outcome;

    fn clone_with_two_remotes_before_origin() -> RemoteFixture {
        let fixture = RemoteFixture::new();
        fixture.add_missing_remote("a-missing");
        fixture.add_remote("b-unsupported");
        fixture
            .clone()
            .config()
            .unwrap()
            .set_str("remote.b-unsupported.uploadpack", "custom-upload-pack")
            .unwrap();
        fixture
    }

    #[test]
    fn origin_is_still_checked() {
        let fixture = clone_with_two_remotes_before_origin();
        let harness = opened(&fixture);
        fixture.advance_main();

        let report = harness.fetch(fixture.clone.path());

        let outcome = |remote| &remote_outcome(&report, remote)["outcome"];
        assert_eq!(outcome("a-missing"), "failed");
        assert_eq!(outcome("b-unsupported"), "unsupported");
        assert_eq!(outcome("origin"), "changed");
        assert_eq!(report["graph_rebuilds"], 1);
        assert_eq!(harness.changes().len(), 1);
    }

    #[test]
    fn fetch_head_holds_only_what_origin_sent() {
        let fixture = clone_with_two_remotes_before_origin();
        let harness = opened(&fixture);
        let stale = format!("{}\t\tbranch 'stale' of stale\n", fixture.root);
        std::fs::write(fixture.fetch_head(), stale).unwrap();
        let update = fixture.advance_main();

        harness.fetch(fixture.clone.path());

        let fetch_head = std::fs::read_to_string(fixture.fetch_head()).unwrap();
        let mut fetched: Vec<_> = fetch_head
            .lines()
            .map(|line| line.split_whitespace().next().unwrap().to_owned())
            .collect();
        fetched.sort();
        let mut sent = [update.to_string(), fixture.existing.to_string()];
        sent.sort();
        assert_eq!(fetched, sent);
    }

    #[test]
    fn fetching_again_after_reopening_adds_nothing_to_fetch_head() {
        let fixture = clone_with_two_remotes_before_origin();
        let mut harness = opened(&fixture);
        harness.fetch(fixture.clone.path());
        let before = std::fs::read(fixture.fetch_head()).unwrap();
        harness.close(fixture.clone.path());
        harness.open(fixture.clone.path());

        let again = harness.fetch(fixture.clone.path());

        assert_eq!(remote_outcome(&again, "origin")["outcome"], "unchanged");
        assert_eq!(again["graph_rebuilds"], 0);
        assert_eq!(std::fs::read(fixture.fetch_head()).unwrap(), before);
    }
}
