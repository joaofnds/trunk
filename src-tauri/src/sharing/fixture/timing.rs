//! Waits that no test sits out.

use std::future::{Future, Pending, Ready};
use std::pin::Pin;

use crate::sharing::waits::{Wait, Waits};

/// Waits whose looks follow one another at once, with deadlines of type `Expiry`.
pub(in crate::sharing) type AtOnce<Expiry> = Waits<fn() -> Ready<()>, fn(Wait) -> Expiry>;

/// A deadline of either kind.
pub(in crate::sharing) type Either = Pin<Box<dyn Future<Output = ()> + Send>>;

/// Looks that follow one another at once, with deadlines that never pass.
pub(in crate::sharing) fn patient() -> AtOnce<Pending<()>> {
    Waits {
        look_again: at_once,
        deadline: |_| std::future::pending(),
    }
}

/// Looks that follow one another at once, with deadlines already passed.
pub(in crate::sharing) fn hurried() -> AtOnce<Ready<()>> {
    Waits {
        look_again: at_once,
        deadline: |_| std::future::ready(()),
    }
}

/// Looks that follow one another at once, with the wait for a listener to
/// answer already over and the wait for one to stop never over.
pub(in crate::sharing) fn hurried_to_listen() -> AtOnce<Either> {
    Waits {
        look_again: at_once,
        deadline: |wait| match wait {
            Wait::Listening => Box::pin(std::future::ready(())),
            Wait::Stopping => Box::pin(std::future::pending()),
        },
    }
}

/// The pause between two looks, which a test does not wait out.
pub(in crate::sharing) fn at_once() -> Ready<()> {
    std::future::ready(())
}
