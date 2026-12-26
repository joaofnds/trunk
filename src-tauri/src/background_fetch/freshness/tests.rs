use super::*;

const INTERVAL: Duration = Duration::from_millis(100);
const FIRST_WAIT: std::ops::RangeInclusive<u64> = 160..=200;
const SECOND_WAIT: std::ops::RangeInclusive<u64> = 320..=400;
const LONGEST_WAIT_MS: u64 = 15 * 60_000;

fn failed() -> Check {
    ended(Err(TrunkError::new(
        Code::RemoteError,
        "no such repository",
    )))
}

const fn found(fetched: Fetched) -> Check {
    ended(Ok(fetched))
}

const fn ended(result: Result<Fetched, TrunkError>) -> Check {
    Check {
        interval: INTERVAL,
        result,
    }
}

fn at(ms: u64) -> Moment {
    Moment::from_ms(ms)
}

fn wait_after(freshness: &Freshness, checked: Moment) -> u64 {
    freshness.retry.unwrap().as_ms() - checked.as_ms()
}

/// The moment the last failure's wait ends.
fn fail_repeatedly(freshness: &mut Freshness, times: u32) -> Moment {
    let mut now = at(1_000);
    for _ in 0..times {
        freshness.record(now, failed());
        now = freshness.retry.unwrap();
    }

    now
}

mod when_a_check_fails {
    use super::*;

    #[test]
    fn keeps_the_time_of_the_last_success() {
        let mut freshness = Freshness::default();
        freshness.record(at(10), found(Fetched::Unchanged));

        freshness.record(at(20), failed());

        assert_eq!(freshness.success, Some(at(10)));
    }

    #[test]
    fn waits_about_twice_the_interval() {
        let mut freshness = Freshness::default();

        freshness.record(at(20), failed());

        assert!(FIRST_WAIT.contains(&wait_after(&freshness, at(20))));
    }

    #[test]
    fn doubles_the_wait_when_it_fails_again() {
        let mut freshness = Freshness::default();
        let first_retry = fail_repeatedly(&mut freshness, 1);

        freshness.record(first_retry, failed());

        assert!(SECOND_WAIT.contains(&wait_after(&freshness, first_retry)));
    }

    #[test]
    fn stops_doubling_at_the_longest_backoff() {
        let mut freshness = Freshness::default();
        let last_check = fail_repeatedly(&mut freshness, 13);

        freshness.record(last_check, failed());

        let wait = wait_after(&freshness, last_check);
        assert!((LONGEST_WAIT_MS - LONGEST_WAIT_MS / 5..=LONGEST_WAIT_MS).contains(&wait));
    }

    #[test]
    fn waits_one_interval_when_that_is_longer_than_the_longest_backoff() {
        let interval_ms = LONGEST_WAIT_MS + 100;
        let mut freshness = Freshness::default();

        freshness.record(
            at(10),
            Check {
                interval: Duration::from_millis(interval_ms),
                ..failed()
            },
        );

        assert_eq!(wait_after(&freshness, at(10)), interval_ms);
    }

    #[test]
    fn defers_until_the_wait_ends() {
        let mut freshness = Freshness::default();
        freshness.record(at(10), failed());
        let retry = freshness.retry.unwrap().as_ms();

        let deferred = [retry - 1, retry].map(|now| freshness.deferred(at(now)));

        assert_eq!(deferred, [Some(Outcome::SkippedBackoff), None]);
    }
}

mod when_the_user_cancels_a_check {
    use super::*;

    fn cancelled() -> Check {
        ended(Err(TrunkError::new(Code::Cancelled, "cancelled")))
    }

    #[test]
    fn the_wait_of_an_earlier_failure_stands() {
        let mut freshness = Freshness::default();
        let retry = fail_repeatedly(&mut freshness, 1);

        freshness.record(retry, cancelled());

        assert_eq!(freshness.retry, Some(retry));
        assert_eq!(freshness.outcome(), Outcome::Cancelled);
    }

    #[test]
    fn the_next_failure_waits_as_if_it_had_not_run() {
        let mut freshness = Freshness::default();
        freshness.record(at(10), cancelled());

        freshness.record(at(20), failed());

        assert!(FIRST_WAIT.contains(&wait_after(&freshness, at(20))));
    }
}

mod when_a_check_succeeds_after_failures {
    use super::*;

    #[test]
    fn is_due_again_at_once() {
        let mut freshness = Freshness::default();
        let retry = fail_repeatedly(&mut freshness, 14);

        freshness.record(retry, found(Fetched::Changed));

        assert_eq!(freshness.success, Some(retry));
        assert_eq!(freshness.deferred(retry), None);
    }

    #[test]
    fn starts_the_next_backoff_from_the_shortest_wait() {
        let mut freshness = Freshness::default();
        let retry = fail_repeatedly(&mut freshness, 2);
        freshness.record(retry, found(Fetched::Changed));

        freshness.record(retry, failed());

        assert!(FIRST_WAIT.contains(&wait_after(&freshness, retry)));
    }
}

mod when_the_user_checked_the_remote {
    use super::*;

    #[test]
    fn defers_for_the_interval_of_the_last_timed_check() {
        let mut freshness = Freshness::default();
        freshness.record(at(10), failed());

        freshness.checked_by_user(at(20));

        assert_eq!(
            [119, 120].map(|now| freshness.deferred(at(now))),
            [Some(Outcome::SkippedFresh), None]
        );
    }

    #[test]
    fn defers_for_the_default_interval_before_any_timed_check() {
        let mut freshness = Freshness::default();

        freshness.checked_by_user(at(20));

        assert_eq!(
            [60_019, 60_020].map(|now| freshness.deferred(at(now))),
            [Some(Outcome::SkippedFresh), None]
        );
    }
}
