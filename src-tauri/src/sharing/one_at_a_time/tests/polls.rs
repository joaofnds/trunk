use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};

pub(super) fn polled<T>(step: Pin<&mut impl Future<Output = T>>) -> Poll<T> {
    step.poll(&mut Context::from_waker(Waker::noop()))
}
