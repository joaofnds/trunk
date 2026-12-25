use std::future::{Future, Pending, Ready};
use std::pin::Pin;

use crate::sharing::waits::{Wait, Waits};

pub(in crate::sharing) type AtOnce<Expiry> = Waits<fn() -> Ready<()>, fn(Wait) -> Expiry>;

pub(in crate::sharing) type Either = Pin<Box<dyn Future<Output = ()> + Send>>;

pub(in crate::sharing) fn patient() -> AtOnce<Pending<()>> {
    Waits {
        look_again: at_once,
        deadline: |_| std::future::pending(),
    }
}

pub(in crate::sharing) fn hurried() -> AtOnce<Ready<()>> {
    Waits {
        look_again: at_once,
        deadline: |_| std::future::ready(()),
    }
}

pub(in crate::sharing) fn hurried_to_listen() -> AtOnce<Either> {
    Waits {
        look_again: at_once,
        deadline: |wait| match wait {
            Wait::Listening => Box::pin(std::future::ready(())),
            Wait::Stopping => Box::pin(std::future::pending()),
        },
    }
}

pub(in crate::sharing) fn at_once() -> Ready<()> {
    std::future::ready(())
}
