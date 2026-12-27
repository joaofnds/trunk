use std::convert::Infallible;
use std::sync::mpsc;
use std::time::Duration;

use super::link::Link;
use crate::serve::wire;

/// A beat is as rare as a server says, so a thread that slept until the next would
/// outlive its connection by that long, and keep what requests are written to open.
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

/// A server that hears nothing else ends the connection at its silence limit.
pub(super) fn keep_alive(link: &Link, due: impl Iterator<Item = ()>) {
    for () in due {
        let written = link.write(&mut link.requests(), &format!("{}\n", wire::BEAT));
        if written.is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests;
