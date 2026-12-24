use std::os::fd::FromRawFd;
use std::os::unix::net::UnixStream;
use std::path::Path;

/// Far more connections than any accept queue holds.
const MORE_THAN_A_QUEUE_HOLDS: usize = 10_000;

/// A listener kept busy with a peer that says nothing, behind which connections queued until
/// the next was refused. Dropping this lets them all go.
pub(crate) struct FullQueue {
    _pending: Vec<UnixStream>,
    _silent_peer: UnixStream,
}

impl FullQueue {
    pub(crate) fn at(socket: &Path) -> Self {
        let silent_peer = UnixStream::connect(socket).unwrap();
        let pending: Vec<UnixStream> = std::iter::from_fn(|| connect_without_waiting(socket).ok())
            .take(MORE_THAN_A_QUEUE_HOLDS)
            .collect();

        assert!(!pending.is_empty(), "nothing queued behind the silent peer");
        assert!(
            pending.len() < MORE_THAN_A_QUEUE_HOLDS,
            "the accept queue never filled"
        );

        Self {
            _pending: pending,
            _silent_peer: silent_peer,
        }
    }
}

/// `UnixStream::connect` waits for room in a full accept queue on Linux, where this one is
/// refused on every system.
fn connect_without_waiting(path: &Path) -> std::io::Result<UnixStream> {
    // SAFETY: `socket` returns a descriptor nothing else owns, or -1.
    let fd = unsafe { libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }

    // SAFETY: `fd` was just created and has no other owner, so the stream may close it.
    let stream = unsafe { UnixStream::from_raw_fd(fd) };
    stream.set_nonblocking(true)?;

    let address = address_of(path);
    let size = libc::socklen_t::try_from(size_of_val(&address)).unwrap();
    // SAFETY: `address` is initialised and outlives the call, and `stream` keeps `fd` open.
    let refused = unsafe { libc::connect(fd, std::ptr::from_ref(&address).cast(), size) };
    if refused != 0 {
        return Err(std::io::Error::last_os_error());
    }

    Ok(stream)
}

fn address_of(path: &Path) -> libc::sockaddr_un {
    // SAFETY: all zeroes is a valid `sockaddr_un`, one with an empty path.
    let mut address: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    address.sun_family = libc::sa_family_t::try_from(libc::AF_UNIX).unwrap();

    let bytes = path.as_os_str().as_encoded_bytes();
    assert!(
        bytes.len() < address.sun_path.len(),
        "the socket's path is too long"
    );
    for (slot, byte) in address.sun_path.iter_mut().zip(bytes) {
        *slot = byte.cast_signed();
    }

    address
}
