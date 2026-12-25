use socket2::{Domain, SockAddr, Socket, Type};
use std::path::{Path, PathBuf};

/// Socket directory under the store's data dir. Short on purpose: unix
/// socket paths cap near 104 bytes on macOS.
const RING_DIR: &str = "w";

pub(super) fn ring_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(RING_DIR)
}

/// Ring every subscriber of the store under `data_dir`.
///
/// Best effort, since no failure of a doorbell may fail the write that rang it. The
/// socket a dead subscriber left behind is removed here.
pub fn ring(data_dir: &Path) {
    let Ok(entries) = std::fs::read_dir(ring_dir(data_dir)) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("sock") {
            continue;
        }

        if knock(&path).is_err() && abandoned(&path) {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// On Linux a blocking connect waits for room in a full accept queue, so a suspended
/// `trunk review watch` would hold up every write to the store until it is resumed.
fn knock(path: &Path) -> std::io::Result<()> {
    let socket = Socket::new(Domain::UNIX, Type::STREAM, None)?;
    socket.set_nonblocking(true)?;

    socket.connect(&SockAddr::unix(path)?)
}

/// Whether a socket that refused a doorbell has no owner left.
///
/// The refusal does not say so by itself: a live subscriber whose accept queue is full
/// refuses with the same error as a file a crashed one left behind. Removing the socket
/// of a live one deafens it for good, since `ring` finds subscribers by listing this
/// directory. So the owner is asked for, by the pid in the file's name. A reused pid
/// errs toward keeping a stale file, which costs one failed `connect` a ring.
fn abandoned(path: &Path) -> bool {
    let Some(pid) = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .and_then(|stem| stem.split('-').next())
        .and_then(|pid| pid.parse::<i32>().ok())
    else {
        return false;
    };

    // SAFETY: `kill` with signal 0 performs the permission and existence
    // check without delivering anything.
    if unsafe { libc::kill(pid, 0) } == 0 {
        return false;
    }

    // EPERM means the process exists and belongs to someone else, which is
    // still alive; only ESRCH says there is nobody there.
    std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
}
