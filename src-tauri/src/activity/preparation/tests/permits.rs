use std::thread;
use std::thread::JoinHandle;

use crate::activity::{ActivityError, ActivityState, UpdatePermit};

pub(super) fn waiting_for_preparation(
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

pub(super) fn installing(state: &ActivityState) -> UpdatePermit {
    let permit = state.begin_prepare().unwrap();
    state.finish_prepare(&permit).unwrap();

    permit
}
