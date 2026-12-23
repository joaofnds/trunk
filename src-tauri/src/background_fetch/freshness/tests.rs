use super::*;

const INTERVAL: u64 = 100;
const FIRST_WAIT: std::ops::RangeInclusive<u64> = 160..=200;
const SECOND_WAIT: std::ops::RangeInclusive<u64> = 320..=400;

fn check(outcome: Outcome) -> Check {
    check_under(outcome, &[])
}

fn check_under(outcome: Outcome, config: &[String]) -> Check {
    Check {
        interval: INTERVAL,
        outcome,
        failure: None,
        config: config.to_vec(),
    }
}

fn config(setting: &str) -> Vec<String> {
    vec![setting.to_owned()]
}

/// Check again the moment each wait ends, failing `times` times, and answer when the last
/// wait ends.
fn fail_repeatedly(freshness: &mut Freshness, times: u32) -> u64 {
    let mut now = 1_000;
    for _ in 0..times {
        freshness.record(now, check(Outcome::Failed));
        now = freshness.retry;
    }

    now
}

mod when_a_check_fails {
    use super::*;

    #[test]
    fn keeps_the_time_of_the_last_success() {
        let mut freshness = Freshness::default();
        freshness.record(10, check(Outcome::Unchanged));

        freshness.record(20, check(Outcome::Failed));

        assert_eq!(freshness.success, Some(10));
    }

    #[test]
    fn waits_about_twice_the_interval() {
        let mut freshness = Freshness::default();

        freshness.record(20, check(Outcome::Failed));

        assert!(FIRST_WAIT.contains(&(freshness.retry - 20)));
    }

    #[test]
    fn doubles_the_wait_when_it_fails_again() {
        let mut freshness = Freshness::default();
        let first_retry = fail_repeatedly(&mut freshness, 1);

        freshness.record(first_retry, check(Outcome::Failed));

        assert!(SECOND_WAIT.contains(&(freshness.retry - first_retry)));
    }

    #[test]
    fn stops_doubling_at_the_longest_backoff() {
        let mut freshness = Freshness::default();

        let retry = fail_repeatedly(&mut freshness, 14);

        let wait = retry - freshness.attempt.unwrap();
        assert!((MAX_BACKOFF_MS - MAX_BACKOFF_MS / 5..=MAX_BACKOFF_MS).contains(&wait));
    }

    #[test]
    fn waits_one_interval_when_that_is_longer_than_the_longest_backoff() {
        let interval = MAX_BACKOFF_MS + 100;
        let mut freshness = Freshness::default();

        freshness.record(
            10,
            Check {
                interval,
                ..check(Outcome::Failed)
            },
        );

        assert_eq!(freshness.retry - 10, interval);
    }

    #[test]
    fn defers_until_the_wait_ends_whatever_the_configuration() {
        let mut freshness = Freshness::default();
        freshness.record(10, check_under(Outcome::Failed, &config("a")));
        let retry = freshness.retry;

        let deferred = [(retry - 1, "a"), (retry - 1, "b"), (retry, "a")]
            .map(|(now, setting)| freshness.deferred(now, &config(setting)));

        assert_eq!(
            deferred,
            [
                Some(Outcome::SkippedBackoff),
                Some(Outcome::SkippedBackoff),
                None
            ]
        );
    }
}

mod when_a_check_succeeds_after_failures {
    use super::*;

    #[test]
    fn is_due_again_at_once() {
        let mut freshness = Freshness::default();
        let retry = fail_repeatedly(&mut freshness, 14);

        freshness.record(retry, check(Outcome::Changed));

        assert_eq!(freshness.success, Some(retry));
        assert_eq!(freshness.deferred(retry, &[]), None);
    }

    #[test]
    fn starts_the_next_backoff_from_the_shortest_wait() {
        let mut freshness = Freshness::default();
        let retry = fail_repeatedly(&mut freshness, 2);
        freshness.record(retry, check(Outcome::Changed));

        freshness.record(retry + 1, check(Outcome::Failed));

        assert!(FIRST_WAIT.contains(&(freshness.retry - retry - 1)));
    }
}

mod when_the_configuration_is_unsupported {
    use super::*;

    fn unsupported() -> Freshness {
        let mut freshness = Freshness::default();
        freshness.record(10, check_under(Outcome::Unsupported, &config("a")));

        freshness
    }

    #[test]
    fn defers_that_configuration_until_the_wait_ends() {
        let freshness = unsupported();
        let retry = freshness.retry;

        let deferred = [20, retry - 1, retry].map(|now| freshness.deferred(now, &config("a")));

        assert_eq!(
            deferred,
            [Some(Outcome::Unsupported), Some(Outcome::Unsupported), None]
        );
    }

    #[test]
    fn checks_a_changed_configuration_at_once() {
        assert_eq!(unsupported().deferred(20, &config("b")), None);
    }

    #[test]
    fn checks_it_again_once_another_configuration_worked() {
        let mut freshness = unsupported();

        freshness.record(20, check_under(Outcome::Unchanged, &config("b")));

        assert_eq!(freshness.deferred(21, &config("a")), None);
    }
}

mod when_the_user_checked_the_remote {
    use super::*;

    #[test]
    fn defers_for_the_interval_of_the_last_timed_check() {
        let mut freshness = Freshness::default();
        freshness.record(10, check(Outcome::Failed));

        freshness.checked_by_user(20);

        assert_eq!(
            [119, 120].map(|now| freshness.deferred(now, &[])),
            [Some(Outcome::SkippedFresh), None]
        );
    }

    #[test]
    fn defers_for_the_default_interval_before_any_timed_check() {
        let mut freshness = Freshness::default();

        freshness.checked_by_user(20);

        let until = 20 + DEFAULT_FETCH_INTERVAL_MS;
        assert_eq!(
            [until - 1, until].map(|now| freshness.deferred(now, &[])),
            [Some(Outcome::SkippedFresh), None]
        );
    }
}
