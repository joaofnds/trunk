mod race;

use race::{count_failures, start_a_child_during_the_first_use};

#[test]
fn a_child_survives_another_threads_first_use_of_notifications() {
    assert_eq!(count_failures("child::notification_tests::one_race"), 0);
}

#[test]
#[ignore = "run by the test above, since a process first uses notifications only once"]
fn one_race() {
    let ended = start_a_child_during_the_first_use();

    assert!(ended.success(), "{ended}");
}
