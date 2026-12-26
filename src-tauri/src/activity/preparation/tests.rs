use std::sync::{Arc, Barrier};
use std::thread::{self, JoinHandle};

use crate::activity::{ActivityError, ActivityState, UpdatePermit};

fn waiting_for_preparation(
    state: &ActivityState,
    permit: &UpdatePermit,
) -> JoinHandle<Result<(), ActivityError>> {
    let waiter = thread::spawn({
        let (state, permit) = (state.clone(), permit.clone());
        move || state.wait_for_preparation(&permit)
    });
    state.wait_until_parked();

    waiter
}

fn installing(state: &ActivityState) -> UpdatePermit {
    let permit = state.begin_prepare().unwrap();
    state.finish_prepare(&permit).unwrap();

    permit
}

mod preparing {
    use super::*;

    #[test]
    fn admits_no_ordinary_work() {
        let state = ActivityState::default();
        let _permit = state.begin_prepare().unwrap();

        assert!(state.acquire().is_err());
    }

    #[test]
    fn is_refused_while_work_runs() {
        let state = ActivityState::default();
        let _work = state.acquire().unwrap();

        assert_eq!(state.begin_prepare(), Err(ActivityError::busy()));
    }

    #[test]
    fn is_refused_after_trunk_began_to_quit() {
        let state = ActivityState::default();
        let _accepted = state.begin_exit();

        assert_eq!(state.begin_prepare(), Err(ActivityError::busy()));
    }

    #[test]
    fn defers_a_quit() {
        let state = ActivityState::default();
        let _permit = state.begin_prepare().unwrap();

        assert!(!state.begin_exit());
    }

    #[test]
    fn excludes_work_racing_it() {
        let state = ActivityState::default();
        let start = Arc::new(Barrier::new(2));
        let worker = thread::spawn({
            let (state, start) = (state.clone(), Arc::clone(&start));
            move || {
                start.wait();
                state.acquire()
            }
        });

        start.wait();
        let preparation = state.begin_prepare();

        let work = worker.join().unwrap();
        assert_ne!(work.is_ok(), preparation.is_ok());
    }
}

mod a_command_sent_while_preparing {
    use super::*;

    macro_rules! flush_cases {
        ($($name:ident: $command:literal,)*) => {$(
            #[test]
            fn $name() {
                let state = ActivityState::default();
                let permit = state.begin_prepare().unwrap();

                assert!(state.command_with(&permit, $command).is_ok());
            }
        )*};
    }

    flush_cases! {
        reads_settings: "prefs_get",
        saves_settings: "prefs_set",
        saves_tabs: "prefs_set_tabs",
        saves_a_draft: "save_draft",
        reads_a_draft: "get_draft",
        deletes_a_draft: "delete_draft",
    }

    #[test]
    fn is_refused_when_it_saves_nothing() {
        let state = ActivityState::default();
        let permit = state.begin_prepare().unwrap();

        assert!(state.command_with(&permit, "stage_all").is_err());
    }

    #[test]
    fn is_refused_without_the_permit() {
        let state = ActivityState::default();
        let _permit = state.begin_prepare().unwrap();

        assert!(state.command("prefs_set").is_err());
    }

    #[test]
    fn is_refused_with_a_stale_permit() {
        let state = ActivityState::default();
        let _permit = state.begin_prepare().unwrap();

        let answer = state.command_with(&UpdatePermit::from("stale"), "prefs_set");

        assert!(answer.is_err());
    }
}

mod draining {
    use super::*;

    #[test]
    fn becomes_preparation_at_once_when_nothing_runs() {
        let state = ActivityState::default();

        let permit = state.begin_drain().unwrap();

        assert!(state.command_with(&permit, "prefs_set").is_ok());
    }

    #[test]
    fn admits_nothing_while_earlier_work_runs() {
        let state = ActivityState::default();
        let _work = state.acquire().unwrap();

        let permit = state.begin_drain().unwrap();

        assert!(state.acquire().is_err());
        assert!(state.command_with(&permit, "prefs_set").is_err());
    }

    #[test]
    fn becomes_preparation_once_earlier_work_settles() {
        let state = ActivityState::default();
        let work = state.acquire().unwrap();
        let permit = state.begin_drain().unwrap();

        drop(work);

        assert!(state.command_with(&permit, "prefs_set").is_ok());
    }

    #[test]
    fn waits_for_work_a_copy_of_the_lease_carries_on() {
        let state = ActivityState::default();
        let work = state.acquire().unwrap();
        let _carried = work.clone();
        let permit = state.begin_drain().unwrap();

        drop(work);

        assert!(state.command_with(&permit, "prefs_set").is_err());
    }

    #[test]
    fn is_refused_after_trunk_began_to_quit() {
        let state = ActivityState::default();
        let _accepted = state.begin_exit();

        assert_eq!(state.begin_drain(), Err(ActivityError::busy()));
    }

    #[test]
    fn accepts_a_quit() {
        let state = ActivityState::default();
        let _work = state.acquire().unwrap();
        state.begin_drain().unwrap();

        assert!(state.begin_exit());
    }
}

mod waiting_on_a_drain {
    use super::*;

    #[test]
    fn ends_once_preparation_begins() {
        let state = ActivityState::default();
        let work = state.acquire().unwrap();
        let permit = state.begin_drain().unwrap();
        let waiter = waiting_for_preparation(&state, &permit);

        drop(work);

        assert_eq!(waiter.join().unwrap(), Ok(()));
    }

    #[test]
    fn ends_although_new_work_keeps_asking_for_admission() {
        let state = ActivityState::default();
        let work = state.acquire().unwrap();
        let permit = state.begin_drain().unwrap();
        let waiter = waiting_for_preparation(&state, &permit);

        let _refused = state.acquire();
        drop(work);
        let _refused = state.acquire();

        assert_eq!(waiter.join().unwrap(), Ok(()));
    }

    #[test]
    fn reports_that_it_was_cancelled() {
        let state = ActivityState::default();
        let _work = state.acquire().unwrap();
        let permit = state.begin_drain().unwrap();
        let waiter = waiting_for_preparation(&state, &permit);

        state.cancel_prepare(&permit).unwrap();

        assert_eq!(waiter.join().unwrap(), Err(ActivityError::invalid()));
    }

    #[test]
    fn reports_that_trunk_began_to_quit() {
        let state = ActivityState::default();
        let _work = state.acquire().unwrap();
        let permit = state.begin_drain().unwrap();
        let waiter = waiting_for_preparation(&state, &permit);

        let _accepted = state.begin_exit();

        assert_eq!(waiter.join().unwrap(), Err(ActivityError::invalid()));
    }
}

mod cancelling {
    use super::*;

    #[test]
    fn admits_work_again() {
        let state = ActivityState::default();
        let permit = state.begin_prepare().unwrap();

        state.cancel_prepare(&permit).unwrap();

        assert!(state.acquire().is_ok());
    }

    #[test]
    fn lets_trunk_quit_again() {
        let state = ActivityState::default();
        let permit = state.begin_prepare().unwrap();

        state.cancel_prepare(&permit).unwrap();

        assert!(state.begin_exit());
    }

    #[test]
    fn ends_a_drain_whose_earlier_work_still_runs() {
        let state = ActivityState::default();
        let _work = state.acquire().unwrap();
        let permit = state.begin_drain().unwrap();

        state.cancel_prepare(&permit).unwrap();

        assert!(state.acquire().is_ok());
    }

    #[test]
    fn is_refused_while_the_window_is_still_saving() {
        let state = ActivityState::default();
        let permit = state.begin_prepare().unwrap();
        let _flush = state.command_with(&permit, "save_draft").unwrap();

        assert_eq!(state.cancel_prepare(&permit), Err(ActivityError::busy()));
    }

    #[test]
    fn is_refused_once_the_install_began() {
        let state = ActivityState::default();
        let permit = installing(&state);

        assert_eq!(state.cancel_prepare(&permit), Err(ActivityError::invalid()));
    }

    #[test]
    fn is_refused_for_an_earlier_preparation() {
        let state = ActivityState::default();
        let earlier = state.begin_prepare().unwrap();
        state.cancel_prepare(&earlier).unwrap();
        let _current = state.begin_prepare().unwrap();

        assert_eq!(
            state.cancel_prepare(&earlier),
            Err(ActivityError::invalid())
        );
    }
}

mod installing {
    use super::*;

    #[test]
    fn waits_for_the_window_to_finish_saving() {
        let state = ActivityState::default();
        let permit = state.begin_prepare().unwrap();
        let _flush = state.command_with(&permit, "save_draft").unwrap();

        assert_eq!(state.finish_prepare(&permit), Err(ActivityError::busy()));
    }

    #[test]
    fn admits_nothing_even_with_the_permit() {
        let state = ActivityState::default();
        let permit = super::installing(&state);

        assert!(state.command_with(&permit, "save_draft").is_err());
    }

    #[test]
    fn defers_a_quit() {
        let state = ActivityState::default();
        let _permit = super::installing(&state);

        assert!(!state.begin_exit());
    }

    #[test]
    fn admits_work_again_after_its_owner_recovers_it() {
        let state = ActivityState::default();
        let permit = super::installing(&state);

        state.recover_install(&permit).unwrap();

        assert!(state.acquire().is_ok());
    }

    #[test]
    fn lets_trunk_quit_once_it_is_done() {
        let state = ActivityState::default();
        let permit = super::installing(&state);

        state.finish_install(&permit).unwrap();

        assert!(state.begin_exit());
        assert!(state.acquire().is_err());
    }

    #[test]
    fn is_not_finished_by_a_stale_permit() {
        let state = ActivityState::default();
        let _permit = super::installing(&state);

        assert_eq!(
            state.finish_install(&UpdatePermit::from("stale")),
            Err(ActivityError::invalid())
        );
    }

    #[test]
    fn is_not_recovered_by_a_stale_permit() {
        let state = ActivityState::default();
        let _permit = super::installing(&state);

        assert_eq!(
            state.recover_install(&UpdatePermit::from("stale")),
            Err(ActivityError::invalid())
        );
    }
}
