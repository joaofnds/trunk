mod presses;

use super::*;
use presses::{order_of_ends, press};

#[tokio::test]
async fn a_press_waits_for_the_one_before_it_on_its_repository() {
    assert_eq!(
        order_of_ends("/repos/one", "/repos/one").await,
        ["first", "second"]
    );
}

#[tokio::test]
async fn a_press_waits_for_none_on_another_repository() {
    assert_eq!(
        order_of_ends("/repos/two", "/repos/three").await,
        ["second", "first"]
    );
}

#[tokio::test(start_paused = true)]
async fn a_press_past_its_deadline_is_stopped() {
    let stopped: Result<(), TrunkError> = in_turn(
        Path::new("/repos/four"),
        press("Following these lines"),
        std::future::pending(),
    )
    .await;

    let error = stopped.unwrap_err();
    assert_eq!(error.code, Code::FileHistoryTimeout);
    assert_eq!(
        error.message,
        "Following these lines ran past 30 seconds and was stopped."
    );
}
