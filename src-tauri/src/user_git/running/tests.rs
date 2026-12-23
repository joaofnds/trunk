use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::Command;

use super::*;
use crate::user_git::UserGit;

#[tokio::test(start_paused = true)]
async fn a_blocked_git_process_is_reaped_at_its_deadline() {
    let (input, _held_open) = UnixStream::pair().unwrap();
    let mut git = UserGit(Command::new("cat"));
    git.stdin(OwnedFd::from(input).into());
    let child = git.spawn().unwrap();
    let pid = i32::try_from(child.id().unwrap()).unwrap();

    let error = child
        .wait_bounded(Duration::from_secs(1))
        .await
        .unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    // Git must be reaped, and nothing in its group alive, when the caller receives
    // its timeout. The errno for the group is left unread: macOS answers EPERM, not
    // ESRCH, while the entry that git's exec replaced is still being torn down.
    assert_eq!(
        unsafe { libc::waitpid(pid, std::ptr::null_mut(), libc::WNOHANG) },
        -1
    );
    assert_eq!(
        io::Error::last_os_error().raw_os_error(),
        Some(libc::ECHILD)
    );
    assert_eq!(unsafe { libc::kill(-pid, 0) }, -1);
}
