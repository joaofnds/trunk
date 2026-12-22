use std::io::{BufRead, BufReader, Read};
use std::num::NonZeroU64;
use std::sync::mpsc;
use std::time::Duration;

use serde::Deserialize;

use super::output::next_line;
use crate::machines::GiveUp;
use crate::machines::reach::{Unreached, needing_a_change_as};

/// What the server's first message asks of this side.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Opening {
    /// How often it has to be written a beat.
    pub(super) beat: Duration,
    pub(super) max_request_bytes: usize,
}

/// An opening, and the output that follows it.
pub(super) type Opened<Output> = (Opening, BufReader<Output>);

/// Read the first message `output` holds on a thread of its own, and hand it to `opened`.
pub(super) fn read_opening<Output: Read + Send + 'static>(
    output: Output,
    opened: mpsc::Sender<std::io::Result<Opened<Output>>>,
) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("machine-opening".into())
        .spawn(move || {
            let mut output = BufReader::new(output);
            let _ = opened.send(opening(&mut output, &this_trunk()).map(|hello| (hello, output)));
        })
        .map(drop)
}

/// What gives up a try whose opening `opened` hands on: the try is handed that it
/// took too long, in place of the opening. A try that is over ignores it.
pub(super) fn gives_up<Opening: Send + 'static>(
    opened: mpsc::Sender<std::io::Result<Opening>>,
) -> GiveUp {
    Box::new(move || {
        let _ = opened.send(Err(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            "it did not answer in time",
        )));
    })
}

/// The version of the Trunk this window runs.
fn this_trunk() -> semver::Version {
    semver::Version::parse(env!("CARGO_PKG_VERSION")).expect("Cargo writes a version")
}

/// Read the server's first message. Returns its beat interval and request byte
/// limit or why a server on another Trunk version than `ours` is not followed. The
/// two ends must run one version (`docs/architecture/serve-wire.md`).
fn opening(output: &mut impl BufRead, ours: &semver::Version) -> std::io::Result<Opening> {
    let not_understood = || {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "its server's first message was not understood",
        )
    };
    let hello: Hello = serde_json::from_slice(&next_line(output)?).map_err(|_| not_understood())?;
    let theirs = semver::Version::parse(&hello.trunk).map_err(|_| not_understood())?;

    match theirs.cmp(ours) {
        std::cmp::Ordering::Less => Err(needing_a_change_as(
            &format!(
                "it runs Trunk {theirs}, older than this Mac's {ours}, so open Trunk there to update it"
            ),
            Unreached::OtherVersion,
        )),
        std::cmp::Ordering::Greater => Err(needing_a_change_as(
            &format!(
                "it runs Trunk {theirs}, newer than this Mac's {ours}, so update Trunk on this Mac"
            ),
            Unreached::OtherVersion,
        )),
        std::cmp::Ordering::Equal => Ok(Opening {
            beat: Duration::from_millis(hello.beat_ms.get()),
            max_request_bytes: hello.max_request_bytes,
        }),
    }
}

/// What this side reads of the server's first message.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Hello {
    trunk: String,
    beat_ms: NonZeroU64,
    max_request_bytes: usize,
}

#[cfg(test)]
mod tests;
