use std::pin::Pin;
use std::task::{Context, Poll, Waker};

use super::*;

#[test]
fn a_step_asked_for_while_another_runs_starts_once_that_one_ends() {
    let (end_first, first_ends) = tokio::sync::oneshot::channel::<()>();
    let mut first = std::pin::pin!(one_at_a_time(async {
        first_ends.await.unwrap();
    }));
    let mut second = std::pin::pin!(one_at_a_time(async {}));

    let first_runs = polled(first.as_mut());
    let second_waits = polled(second.as_mut());
    end_first.send(()).unwrap();

    assert!(first_runs.is_pending());
    assert!(second_waits.is_pending());
    assert!(polled(first.as_mut()).is_ready());
    assert!(polled(second.as_mut()).is_ready());
}

/// Poll `step` once, as a runtime would when it first runs it.
fn polled<T>(step: Pin<&mut impl Future<Output = T>>) -> Poll<T> {
    step.poll(&mut Context::from_waker(Waker::noop()))
}
