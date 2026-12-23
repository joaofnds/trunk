use std::io::Read;
use std::os::unix::net::UnixStream;
use std::time::Duration;

/// What a barrier writes. A writer's `ring` sends nothing and hangs up.
pub(super) const SYNC_BYTE: u8 = b's';

/// How long the listener waits for a connection to identify itself. Without it, a peer
/// that connects and says nothing keeps the listener from ever accepting again.
const IDENTIFY_TIMEOUT: Duration = Duration::from_millis(250);

/// What a peer turned out to be: a writer saying that the store moved, or a barrier
/// asking to be let through once everything before it is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Caller {
    Doorbell,
    Barrier,
}

/// Read one connection's opening move.
///
/// Whatever is not the mark is taken for a doorbell, because a doorbell misread as a
/// barrier drops a real change, while a barrier misread as a doorbell costs one check
/// of the revision.
///
/// `set_read_timeout` fails with `InvalidInput` on macOS once the peer has hung up,
/// while the read still reports the hangup or the byte, so its error is ignored.
pub(super) fn identify(stream: &mut UnixStream) -> Caller {
    let _ = stream.set_read_timeout(Some(IDENTIFY_TIMEOUT));
    let mut byte = [0u8; 1];
    match stream.read(&mut byte) {
        Ok(1) if byte[0] == SYNC_BYTE => Caller::Barrier,
        _ => Caller::Doorbell,
    }
}
