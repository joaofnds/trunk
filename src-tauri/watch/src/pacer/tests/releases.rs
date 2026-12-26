use std::time::Duration;

use super::START;
use super::writers::unlocked;
use crate::pacer::{Changes, GATHER_WINDOW, Pacer, Writer};
use crate::test_changes::paths;

pub(super) fn released(
    pacer: &mut Pacer,
    now: Duration,
    writer: impl FnOnce() -> Writer,
) -> Option<Changes> {
    let mut delivered = None;
    pacer.release(now, writer, |changes| {
        delivered = Some(changes);
        true
    });

    delivered
}

pub(super) fn refreshed_once() -> (Pacer, Duration) {
    let delivered = START + GATHER_WINDOW;
    let mut pacer = Pacer::default();
    pacer.record(START, paths(&["a"]));
    released(&mut pacer, delivered, unlocked);

    (pacer, delivered)
}
