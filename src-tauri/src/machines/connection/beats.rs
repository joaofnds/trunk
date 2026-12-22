use std::convert::Infallible;
use std::sync::{Mutex, mpsc};
use std::time::Duration;

use super::link::Link;
use crate::serve::wire;

/// An item each time `interval` of the machine's clock has passed, and none once
/// the other end of `closed` has gone, however far off the next one was. A beat is
/// as rare as a server says, so a thread that slept until the next would outlive
/// its connection by that long, and keep what requests are written to open.
pub(super) fn every(
    interval: Duration,
    closed: mpsc::Receiver<Infallible>,
) -> impl Iterator<Item = ()> {
    std::iter::from_fn(move || match closed.recv_timeout(interval) {
        Err(mpsc::RecvTimeoutError::Timeout) => Some(()),
        Err(mpsc::RecvTimeoutError::Disconnected) => None,
        Ok(never) => match never {},
    })
}

/// Write a beat each time one falls due, which is what keeps a server that hears
/// nothing else from ending the connection at its silence limit.
pub(super) fn keep_alive(link: &Mutex<Link>, due: impl Iterator<Item = ()>) {
    for () in due {
        let written = link
            .lock()
            .unwrap()
            .input
            .write_all(format!("{}\n", wire::BEAT).as_bytes());
        if written.is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests;
