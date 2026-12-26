use std::path::Path;

use socket2::{Domain, SockAddr, Socket, Type};

const MORE_THAN_A_QUEUE_HOLDS: usize = 10_000;

pub(crate) struct FullQueue {
    _pending: Vec<Socket>,
}

impl FullQueue {
    pub(crate) fn at(socket: &Path) -> Self {
        let pending: Vec<Socket> = std::iter::from_fn(|| connect_without_waiting(socket).ok())
            .take(MORE_THAN_A_QUEUE_HOLDS)
            .collect();

        assert!(
            pending.len() > 1,
            "nothing queued behind the first, silent peer"
        );
        assert!(
            pending.len() < MORE_THAN_A_QUEUE_HOLDS,
            "the accept queue never filled"
        );

        Self { _pending: pending }
    }
}

/// `UnixStream::connect` waits for room in a full accept queue on Linux, where this one is
/// refused on every system.
fn connect_without_waiting(path: &Path) -> std::io::Result<Socket> {
    let socket = Socket::new(Domain::UNIX, Type::STREAM, None)?;
    socket.set_nonblocking(true)?;
    socket.connect(&SockAddr::unix(path)?)?;

    Ok(socket)
}
