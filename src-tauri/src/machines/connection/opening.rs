use std::io::{BufRead, BufReader, Read};
use std::num::NonZeroU64;
use std::sync::mpsc;
use std::time::Duration;

use serde::Deserialize;

use super::output::next_line;
use crate::machines::GiveUp;
use crate::machines::reach::{Failure, Unreached};

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Opening {
    pub(super) beat: Duration,
    pub(super) max_request_bytes: usize,
}

pub(super) type Opened<Output> = (Opening, BufReader<Output>);

pub(super) fn read_opening<Output: Read + Send + 'static>(
    output: Output,
    opened: mpsc::Sender<Result<Opened<Output>, Failure>>,
) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("machine-opening".into())
        .spawn(move || {
            let mut output = BufReader::new(output);
            let _ = opened.send(opening(&mut output, &this_trunk()).map(|hello| (hello, output)));
        })
        .map(drop)
}

pub(super) fn gives_up<Opening: Send + 'static>(
    opened: mpsc::Sender<Result<Opening, Failure>>,
) -> GiveUp {
    Box::new(move || {
        let _ = opened.send(Err(Failure::passing(
            "it did not answer in time",
            Unreached::NoAnswer,
        )));
    })
}

fn this_trunk() -> semver::Version {
    semver::Version::parse(env!("CARGO_PKG_VERSION")).expect("Cargo writes a version")
}

/// Read the server's first message. Returns its beat interval and request byte
/// limit or why a server on another Trunk version than `ours` is not followed. The
/// two ends must run one version (`docs/architecture/serve-wire.md`).
fn opening(output: &mut impl BufRead, ours: &semver::Version) -> Result<Opening, Failure> {
    let not_understood = || {
        Failure::passing(
            "its server's first message was not understood",
            Unreached::Other,
        )
    };
    let hello: Hello = serde_json::from_slice(&next_line(output)?).map_err(|_| not_understood())?;
    let theirs = semver::Version::parse(&hello.trunk).map_err(|_| not_understood())?;

    match theirs.cmp(ours) {
        std::cmp::Ordering::Less => Err(Failure::needing_a_change(
            format!(
                "it runs Trunk {theirs}, older than this Mac's {ours}, so open Trunk there to update it"
            ),
            Unreached::OtherVersion,
        )),
        std::cmp::Ordering::Greater => Err(Failure::needing_a_change(
            format!(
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Hello {
    trunk: String,
    beat_ms: NonZeroU64,
    max_request_bytes: usize,
}

#[cfg(test)]
mod tests;
