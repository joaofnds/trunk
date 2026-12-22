use std::time::Duration;

use super::{minute_of, until_next_minute};

#[test]
fn a_time_falls_in_the_minute_it_has_reached() {
    assert_eq!(minute_of(Duration::from_secs(179)), 2);
}

#[test]
fn the_next_minute_starts_after_what_is_left_of_this_one() {
    assert_eq!(
        until_next_minute(Duration::from_millis(125_500)),
        Duration::from_millis(54_500)
    );
}
