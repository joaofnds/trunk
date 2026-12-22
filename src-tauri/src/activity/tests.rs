use super::*;

#[test]
fn preparation_only_admits_token_bearing_flushes() {
    let state = ActivityState::default();
    let token = state.begin_prepare().unwrap();

    assert!(state.acquire().is_err());
    assert!(state.acquire_command("stage_all", Some(&token)).is_err());
    assert!(state.acquire_command("prefs_set", Some("stale")).is_err());
    assert!(state.acquire_command("prefs_set", None).is_err());
    assert!(state.acquire_command("prefs_set", Some(&token)).is_ok());
    assert!(
        state
            .acquire_command("prefs_open_tabs", Some(&token))
            .is_err()
    );
    assert!(
        state
            .acquire_command("prefs_set_tabs", Some("stale"))
            .is_err()
    );
    assert!(state.acquire_command("prefs_set_tabs", None).is_err());
    assert!(
        state
            .acquire_command("prefs_set_tabs", Some(&token))
            .is_ok()
    );
    assert!(state.acquire_command("delete_draft", Some(&token)).is_ok());
    assert!(state.acquire_command("clear_draft", Some(&token)).is_err());
}

#[test]
fn exit_drains_an_accepted_tab_save_without_waiting_for_unrelated_work() {
    let state = ActivityState::default();
    let save = state.acquire_command("prefs_set_tabs", None).unwrap();
    let _unrelated = state.acquire().unwrap();

    let exiting = std::thread::spawn({
        let state = state.clone();
        move || state.finish_preference_saves_at_exit()
    });
    state.wait_until_parked();

    assert!(!exiting.is_finished());
    assert!(state.acquire_command("prefs_set_tabs", None).is_err());
    drop(save);
    exiting.join().unwrap();
}

#[test]
fn exit_drains_a_native_menu_save_even_when_no_tabs_are_being_saved() {
    let state = ActivityState::default();
    let save = state.acquire_preference_save().unwrap();
    let _unrelated = state.acquire().unwrap();

    let exiting = std::thread::spawn({
        let state = state.clone();
        move || state.finish_preference_saves_at_exit()
    });
    state.wait_until_parked();

    assert!(state.acquire_preference_save().is_err());
    drop(save);
    exiting.join().unwrap();
}

#[test]
fn restores_can_wait_asynchronously_for_all_accepted_tab_saves() {
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    let state = ActivityState::default();
    let first_save = state.acquire_command("prefs_set_tabs", None).unwrap();
    let second_save = state.acquire_command("prefs_set_tabs", None).unwrap();
    let _pending_menu_save = state.acquire_preference_save().unwrap();
    let _unrelated = state.acquire().unwrap();
    let mut first_restore = pin!(state.wait_for_tab_saves());
    let mut second_restore = pin!(state.wait_for_tab_saves());
    let mut context = Context::from_waker(Waker::noop());

    assert_eq!(first_restore.as_mut().poll(&mut context), Poll::Pending);
    drop(first_save);
    assert_eq!(second_restore.as_mut().poll(&mut context), Poll::Pending);
    drop(second_save);

    assert_eq!(first_restore.as_mut().poll(&mut context), Poll::Ready(()));
    assert_eq!(second_restore.as_mut().poll(&mut context), Poll::Ready(()));
}

#[test]
fn draining_closes_admission_and_prepares_once_earlier_work_settles() {
    let state = ActivityState::default();
    let work = state.acquire().unwrap();

    let token = state.begin_drain().unwrap();

    assert!(state.acquire().is_err());
    assert!(state.acquire_command("prefs_set", Some(&token)).is_err());
    drop(work);
    assert!(state.acquire().is_err());
    assert!(state.acquire_command("prefs_set", Some(&token)).is_ok());
}

#[test]
fn draining_waits_for_work_carried_on_by_a_copy_of_its_lease() {
    let state = ActivityState::default();
    let work = state.acquire().unwrap();
    let carried = work.clone();
    let token = state.begin_drain().unwrap();

    drop(work);

    assert!(state.acquire_command("prefs_set", Some(&token)).is_err());
    drop(carried);
    assert!(state.acquire_command("prefs_set", Some(&token)).is_ok());
}

#[test]
fn a_drain_completes_while_new_work_keeps_asking_for_admission() {
    let state = ActivityState::default();
    let work = state.acquire().unwrap();
    let carried = work.clone();
    let token = state.begin_drain().unwrap();
    let waiter = {
        let state = state.clone();
        let token = token.clone();
        std::thread::spawn(move || state.wait_for_preparation(&token))
    };
    state.wait_until_parked();

    assert!(state.acquire().is_err());
    drop(work);
    assert!(state.acquire().is_err());
    drop(carried);
    assert!(state.acquire().is_err());

    assert_eq!(waiter.join().unwrap(), Ok(()));
    assert!(state.acquire_command("prefs_set", Some(&token)).is_ok());
}

#[test]
fn a_drain_waits_for_blocking_work_whose_caller_was_dropped() {
    let state = ActivityState::default();
    let work = state.acquire().unwrap();
    let (started, running) = std::sync::mpsc::channel();
    let (release, finish) = std::sync::mpsc::channel();
    let task = work.spawn_blocking(move || {
        started.send(()).unwrap();
        finish.recv().unwrap();
    });
    running.recv().unwrap();
    task.abort();
    drop(work);
    let token = state.begin_drain().unwrap();

    assert!(state.acquire_command("prefs_set", Some(&token)).is_err());
    release.send(()).unwrap();
    tauri::async_runtime::block_on(task).unwrap();
    assert_eq!(state.wait_for_preparation(&token), Ok(()));
}

#[test]
fn an_accepted_exit_refuses_a_later_drain() {
    let state = ActivityState::default();

    assert!(state.begin_exit());

    assert_eq!(state.begin_drain(), Err(ActivityError::busy()));
}

#[test]
fn cancelling_a_drain_reopens_admission_while_earlier_work_runs() {
    let state = ActivityState::default();
    let _work = state.acquire().unwrap();
    let token = state.begin_drain().unwrap();

    assert_eq!(state.cancel_prepare(&token), Ok(()));

    assert!(state.acquire().is_ok());
}

#[test]
fn a_drain_accepts_native_exit() {
    let state = ActivityState::default();
    let _work = state.acquire().unwrap();
    state.begin_drain().unwrap();

    assert!(state.begin_exit());
}

#[test]
fn waiting_on_a_drain_returns_once_preparation_begins() {
    let state = ActivityState::default();
    let work = state.acquire().unwrap();
    let token = state.begin_drain().unwrap();
    let waiter = {
        let state = state.clone();
        std::thread::spawn(move || state.wait_for_preparation(&token))
    };
    state.wait_until_parked();

    drop(work);

    assert_eq!(waiter.join().unwrap(), Ok(()));
}

#[test]
fn waiting_on_a_drain_reports_it_ended_when_cancelled() {
    let state = ActivityState::default();
    let _work = state.acquire().unwrap();
    let token = state.begin_drain().unwrap();
    let waiter = {
        let state = state.clone();
        let token = token.clone();
        std::thread::spawn(move || state.wait_for_preparation(&token))
    };
    state.wait_until_parked();

    state.cancel_prepare(&token).unwrap();

    assert_eq!(waiter.join().unwrap(), Err(ActivityError::invalid()));
}

#[test]
fn waiting_on_a_drain_reports_it_ended_when_trunk_exits() {
    let state = ActivityState::default();
    let _work = state.acquire().unwrap();
    let token = state.begin_drain().unwrap();
    let waiter = {
        let state = state.clone();
        std::thread::spawn(move || state.wait_for_preparation(&token))
    };
    state.wait_until_parked();

    assert!(state.begin_exit());

    assert_eq!(waiter.join().unwrap(), Err(ActivityError::invalid()));
}

#[test]
fn flushing_defers_installation_and_cancellation() {
    let state = ActivityState::default();
    let token = state.begin_prepare().unwrap();
    let flush = state.acquire_command("save_draft", Some(&token)).unwrap();

    assert_eq!(state.finish_prepare(&token), Err(ActivityError::busy()));
    assert_eq!(state.cancel_prepare(&token), Err(ActivityError::busy()));
    drop(flush);
    assert_eq!(state.finish_prepare(&token), Ok(()));
    assert_eq!(state.cancel_prepare(&token), Err(ActivityError::invalid()));
    assert!(state.acquire_command("save_draft", Some(&token)).is_err());
}

#[test]
fn stale_preparation_cannot_cancel_a_new_preparation() {
    let state = ActivityState::default();
    let old = state.begin_prepare().unwrap();
    state.cancel_prepare(&old).unwrap();
    let current = state.begin_prepare().unwrap();

    assert_ne!(old, current);
    assert_eq!(state.cancel_prepare(&old), Err(ActivityError::invalid()));
    assert!(state.acquire().is_err());
    state.cancel_prepare(&current).unwrap();
    assert!(state.acquire().is_ok());
}

#[test]
fn dropped_caller_retains_admission_until_blocking_work_exits() {
    let state = ActivityState::default();
    let work = state.acquire().unwrap();
    let (started, running) = std::sync::mpsc::channel();
    let (release, finish) = std::sync::mpsc::channel();
    let task = work.spawn_blocking(move || {
        started.send(()).unwrap();
        finish.recv().unwrap();
    });
    running.recv().unwrap();

    task.abort();
    drop(work);
    assert_eq!(state.begin_prepare(), Err(ActivityError::busy()));
    release.send(()).unwrap();
    tauri::async_runtime::block_on(task).unwrap();
    assert!(state.begin_prepare().is_ok());
}
#[test]
fn only_the_install_owner_can_reopen_after_verified_recovery() {
    let state = ActivityState::default();
    let token = state.begin_prepare().unwrap();
    state.finish_prepare(&token).unwrap();

    assert_eq!(
        state.recover_install("stale"),
        Err(ActivityError::invalid())
    );
    assert!(state.acquire().is_err());
    assert_eq!(state.recover_install(&token), Ok(()));
    assert!(state.acquire().is_ok());
}
#[test]
fn racing_work_and_preparation_have_only_one_admitted_owner() {
    let state = ActivityState::default();
    let start = Arc::new(std::sync::Barrier::new(3));
    let worker_state = state.clone();
    let worker_start = Arc::clone(&start);
    let worker = std::thread::spawn(move || {
        worker_start.wait();
        worker_state.acquire()
    });
    let prepare_start = Arc::clone(&start);
    let preparation = std::thread::spawn(move || {
        prepare_start.wait();
        state.begin_prepare()
    });

    start.wait();
    let work = worker.join().unwrap();
    let preparation = preparation.join().unwrap();

    assert_ne!(work.is_ok(), preparation.is_ok());
}
#[test]
fn an_accepted_exit_permanently_defers_update_preparation() {
    let state = ActivityState::default();
    let work = state.acquire().unwrap();

    assert!(state.begin_exit());
    drop(work);

    assert_eq!(state.begin_prepare(), Err(ActivityError::busy()));
    assert!(state.acquire().is_err());
    assert!(state.begin_exit());
}

#[test]
fn preparation_defers_native_exit_until_cancellation() {
    let state = ActivityState::default();
    let token = state.begin_prepare().unwrap();

    assert!(!state.begin_exit());
    state.cancel_prepare(&token).unwrap();

    assert!(state.begin_exit());
}

#[test]
fn installation_defers_native_exit() {
    let state = ActivityState::default();
    let token = state.begin_prepare().unwrap();
    state.finish_prepare(&token).unwrap();

    assert!(!state.begin_exit());
}
