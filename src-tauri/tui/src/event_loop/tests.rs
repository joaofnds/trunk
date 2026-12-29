mod repositories;
mod screens;

use std::io;
use std::time::Duration;

use super::{Cause, Fault, Next};
use repositories::opened;
use screens::{screen, shows};

const COMMITTED: u64 = 90_000;

#[test]
fn a_quit_takes_none_of_the_input_typed_after_it() {
    let (_dir, mut app, mut shown) = opened();
    let (mut screen, keyboard, _causes) = screen();
    keyboard.type_keys("qj");

    let next = screen.wake(&mut app, &mut shown, Vec::new(), Duration::ZERO);

    assert!(
        matches!(next, Ok(Next::Quit)) && keyboard.untaken() == 1,
        "{next:?}"
    );
}

#[test]
fn after_drawing_the_loop_waits_for_the_next_minute_at_most() {
    let (_dir, mut app, mut shown) = opened();
    let (mut screen, _keyboard, _causes) = screen();

    let next = screen.wake(
        &mut app,
        &mut shown,
        Vec::new(),
        Duration::from_millis(125_500),
    );

    assert!(
        matches!(next, Ok(Next::WaitAtMost(wait)) if wait == Duration::from_millis(54_500)),
        "{next:?}"
    );
}

#[test]
fn input_that_will_not_read_stops_the_loop_with_its_error() {
    let (_dir, mut app, mut shown) = opened();
    let (mut screen, keyboard, _causes) = screen();
    keyboard.fail(io::Error::other("the terminal went away"));

    let next = screen.wake(&mut app, &mut shown, Vec::new(), Duration::ZERO);

    assert!(
        matches!(&next, Err(Fault::Input(error)) if error.to_string() == "the terminal went away"),
        "{next:?}"
    );
}

#[test]
fn the_rows_are_dated_by_the_time_of_the_wake() {
    let (_dir, mut app, mut shown) = opened();
    let (mut screen, _keyboard, _causes) = screen();

    screen
        .wake(
            &mut app,
            &mut shown,
            Vec::new(),
            Duration::from_secs(COMMITTED + 3 * 3_600),
        )
        .unwrap();

    assert!(shows(&screen, "3h ago"), "{:?}", screen.backend());
}

#[test]
fn a_key_typed_after_the_loop_took_all_the_input_wakes_the_loop() {
    let (_dir, mut app, mut shown) = opened();
    let (mut screen, keyboard, causes) = screen();
    screen
        .wake(&mut app, &mut shown, Vec::new(), Duration::ZERO)
        .unwrap();

    keyboard.type_keys("j");

    assert!(matches!(causes.try_recv(), Ok(Cause::Input)));
}

mod woken {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::super::{Cause, wait_for_causes};

    #[test]
    fn every_cause_already_sent_is_taken_at_once() {
        let (wake, causes) = mpsc::channel();
        wake.send(Cause::Input).unwrap();
        wake.send(Cause::Input).unwrap();

        let taken = wait_for_causes(&causes, Duration::MAX);

        assert_eq!(taken.len(), 2);
    }

    #[test]
    fn nothing_is_taken_when_no_cause_arrives_in_time() {
        let (_wake, causes) = mpsc::channel();

        let taken = wait_for_causes(&causes, Duration::ZERO);

        assert!(taken.is_empty());
    }
}
