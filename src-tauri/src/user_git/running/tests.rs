use std::io::{BufRead, BufReader, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::Command;

use super::*;
use crate::user_git::UserGit;
use crate::user_git::tests::late_child::starting_a_late_child;

#[tokio::test(start_paused = true)]
async fn a_blocked_git_process_is_reaped_at_its_deadline() {
    let (input, _held_open) = UnixStream::pair().unwrap();
    let mut git = UserGit(Command::new("cat"));
    git.0.stdin(OwnedFd::from(input));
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

#[tokio::test]
async fn a_git_past_its_deadline_is_asked_to_stop_before_it_is_killed() {
    let (input, mut ours) = UnixStream::pair().unwrap();
    ours.write_all(b"echoed by cat\n").unwrap();
    let mut heard = BufReader::new(ours).lines();
    let mut git = UserGit(Command::new("sh"));
    git.args(["-c", "trap 'echo asked >&0' TERM; cat >&0"]);
    git.0.stdin(OwnedFd::from(input));
    let child = git.spawn().unwrap();
    assert_eq!(heard.next().unwrap().unwrap(), "echoed by cat");

    let error = child.wait_bounded(Duration::ZERO).await.unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    assert_eq!(heard.next().unwrap().unwrap(), "asked");
}

#[tokio::test(start_paused = true)]
async fn a_git_that_will_not_stop_at_its_deadline_is_killed() {
    let (input, ours) = UnixStream::pair().unwrap();
    let mut git = UserGit(Command::new("sh"));
    git.args(["-c", "trap '' TERM; echo deaf >&0; exec cat"]);
    git.0.stdin(OwnedFd::from(input));
    let child = git.spawn().unwrap();
    BufReader::new(&ours).read_line(&mut String::new()).unwrap();

    let error = child
        .wait_bounded(Duration::from_secs(1))
        .await
        .unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
}

#[tokio::test]
async fn a_child_git_starts_as_it_is_stopped_ends_with_it() {
    let (git, mut held_open) = starting_a_late_child();
    let child = git.spawn().unwrap();
    held_open.wait_until_running();

    let error = child.wait_bounded(Duration::ZERO).await.unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    held_open.wait_until_all_ended();
}
