//! The drive instance's socket files: the socket an agent's commands reach the
//! running app on, and the `listening` file that says it accepts connections.
//! They hold no `AppKit`, so the suite runs their tests without the drive build.

use std::io;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;

const SOCKET: &str = "drive.sock";
/// Created once the socket accepts connections. A socket's own creation raises
/// no file event the launcher's watcher sees, and a renamed file does.
const LISTENING: &str = "listening";

/// Binds the instance's socket in `dir`. A quit or crashed instance leaves its
/// socket file behind, which would refuse a relaunch into the same directory,
/// so a file nobody answers on is removed first. It also leaves its `listening`
/// announcement, which would tell a launcher the new instance is ready before
/// it binds, so that goes too. One a live instance answers on is refused, since
/// two instances would share a directory.
pub(crate) fn bind(dir: &Path) -> io::Result<UnixListener> {
    let path = &dir.join(SOCKET);
    if UnixStream::connect(path).is_ok() {
        return Err(io::Error::new(
            io::ErrorKind::AddrInUse,
            format!("another instance is listening on {}", path.display()),
        ));
    }

    remove_leftover(path)?;
    remove_leftover(&dir.join(LISTENING))?;

    UnixListener::bind(path).map_err(|e| while_doing("bind the drive socket", &e))
}

pub(crate) fn announce_listening(dir: &Path) -> io::Result<()> {
    let staged = dir.join(format!("{LISTENING}.tmp"));
    std::fs::write(&staged, std::process::id().to_string())
        .and_then(|()| std::fs::rename(&staged, dir.join(LISTENING)))
        .map_err(|e| while_doing("announce the drive socket", &e))
}

fn remove_leftover(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(while_doing(
            &format!("remove the leftover {}", path.display()),
            &e,
        )),
        _ => Ok(()),
    }
}

fn while_doing(what: &str, error: &io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{what}: {error}"))
}

#[cfg(test)]
mod tests;
