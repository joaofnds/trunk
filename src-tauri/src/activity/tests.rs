use std::pin::pin;
use std::task::{Context, Poll, Waker};
use std::thread;

use super::ActivityState;

#[test]
fn admits_work_while_no_update_is_being_prepared() {
    assert!(ActivityState::default().acquire().is_ok());
}

mod when_trunk_quits {
    use super::*;

    #[test]
    fn admits_nothing_more() {
        let state = ActivityState::default();

        assert!(state.begin_exit());

        assert!(state.acquire().is_err());
    }

    #[test]
    fn accepts_the_quit_again() {
        let state = ActivityState::default();
        let _accepted = state.begin_exit();

        assert!(state.begin_exit());
    }

    #[test]
    fn waits_for_a_tab_save_and_not_for_other_work() {
        let state = ActivityState::default();
        let save = state.command("prefs_set_tabs").unwrap();
        let _other = state.acquire().unwrap();
        let quitting = thread::spawn({
            let state = state.clone();
            move || state.finish_saves_at_exit()
        });
        state.wait_until_parked();

        drop(save);

        quitting.join().unwrap();
    }

    #[test]
    fn waits_for_a_menu_save_and_not_for_other_work() {
        let state = ActivityState::default();
        let save = state.acquire_menu_save().unwrap();
        let _other = state.acquire().unwrap();
        let quitting = thread::spawn({
            let state = state.clone();
            move || state.finish_saves_at_exit()
        });
        state.wait_until_parked();

        drop(save);

        quitting.join().unwrap();
    }

    #[test]
    fn refuses_a_save_that_arrives_after_it_began_to_wait() {
        let state = ActivityState::default();
        let save = state.command("prefs_set_tabs").unwrap();
        let quitting = thread::spawn({
            let state = state.clone();
            move || state.finish_saves_at_exit()
        });
        state.wait_until_parked();

        let late = state.command("prefs_set_tabs");

        assert!(late.is_err());
        drop(save);
        quitting.join().unwrap();
    }
}

mod waiting_for_tab_saves {
    use super::*;

    #[test]
    fn lasts_until_every_save_has_finished() {
        let state = ActivityState::default();
        let first = state.command("prefs_set_tabs").unwrap();
        let second = state.command("prefs_set_tabs").unwrap();
        let mut waiting = pin!(state.wait_for_tab_saves());
        let mut context = Context::from_waker(Waker::noop());

        let before = waiting.as_mut().poll(&mut context);
        drop(first);
        let between = waiting.as_mut().poll(&mut context);
        drop(second);
        let after = waiting.as_mut().poll(&mut context);

        assert_eq!(
            [before, between, after],
            [Poll::Pending, Poll::Pending, Poll::Ready(())]
        );
    }

    #[test]
    fn wakes_everyone_who_waits() {
        let state = ActivityState::default();
        let save = state.command("prefs_set_tabs").unwrap();
        let mut first = pin!(state.wait_for_tab_saves());
        let mut second = pin!(state.wait_for_tab_saves());
        let mut context = Context::from_waker(Waker::noop());
        let _pending = first.as_mut().poll(&mut context);
        let _pending = second.as_mut().poll(&mut context);

        drop(save);

        assert_eq!(
            [
                first.as_mut().poll(&mut context),
                second.as_mut().poll(&mut context)
            ],
            [Poll::Ready(()), Poll::Ready(())]
        );
    }

    #[test]
    fn ignores_menu_saves_and_other_work() {
        let state = ActivityState::default();
        let _menu = state.acquire_menu_save().unwrap();
        let _other = state.acquire().unwrap();

        let waiting = pin!(state.wait_for_tab_saves());

        let mut context = Context::from_waker(Waker::noop());
        assert_eq!(waiting.poll(&mut context), Poll::Ready(()));
    }
}
