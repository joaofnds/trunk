use super::*;

const LIMIT: Duration = Duration::from_mins(15);

#[test]
fn an_instance_that_hears_nothing_quits_at_the_limit() {
    let launched = Instant::now();
    let idle = Idle::new(LIMIT, launched);

    assert_eq!(idle.remaining(launched + LIMIT), None);
}

#[test]
fn an_instance_waits_out_the_rest_of_the_limit() {
    let earlier = Instant::now();
    let idle = Idle::new(LIMIT, earlier + Duration::from_secs(1));

    let remaining = idle.remaining(earlier + LIMIT);

    assert_eq!(remaining, Some(Duration::from_secs(1)));
}

#[test]
fn a_request_restarts_the_wait() {
    let launched = Instant::now();
    let mut idle = Idle::new(LIMIT, launched);

    idle.heard(launched + LIMIT / 2);

    assert_eq!(idle.remaining(launched + LIMIT), Some(LIMIT / 2));
}

#[test]
fn a_request_that_finishes_after_a_later_one_keeps_the_later_wait() {
    let launched = Instant::now();
    let mut idle = Idle::new(LIMIT, launched);

    idle.heard(launched + LIMIT / 2);
    idle.heard(launched + LIMIT / 4);

    assert_eq!(idle.remaining(launched + LIMIT), Some(LIMIT / 2));
}
