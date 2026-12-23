use std::sync::mpsc;

use crate::activity::{ActivityError, ActivityState};

#[test]
fn blocking_work_counts_as_running_after_its_caller_is_dropped() {
    let state = ActivityState::default();
    let work = state.acquire().unwrap();
    let (started, running) = mpsc::channel();
    let (release, finish) = mpsc::channel();
    let task = work.spawn_blocking(move || {
        started.send(()).unwrap();
        finish.recv().unwrap();
    });
    running.recv().unwrap();

    task.abort();
    drop(work);

    let while_it_runs = state.begin_prepare();
    release.send(()).unwrap();
    tauri::async_runtime::block_on(task).unwrap();
    assert_eq!(while_it_runs, Err(ActivityError::busy()));
}

#[test]
fn blocking_work_stops_counting_once_it_ends() {
    let state = ActivityState::default();
    let work = state.acquire().unwrap();

    let task = work.spawn_blocking(|| ());
    drop(work);
    tauri::async_runtime::block_on(task).unwrap();

    assert!(state.begin_prepare().is_ok());
}
