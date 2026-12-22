use super::*;
use std::os::unix::process::ExitStatusExt;

const fn silent(status: ExitStatus) -> Output {
    Output {
        status,
        stdout: Vec::new(),
        stderr: Vec::new(),
    }
}

#[tokio::test(start_paused = true)]
async fn a_blocked_git_process_is_reaped_at_its_deadline() {
    use std::os::fd::OwnedFd;
    use std::os::unix::net::UnixStream;

    let (input, _held_open) = UnixStream::pair().unwrap();
    let mut git = UserGit(Command::new("cat"));
    git.stdin(OwnedFd::from(input).into());
    let child = git.spawn().unwrap();
    let pid = i32::try_from(child.id().unwrap()).unwrap();

    let error = child
        .wait_bounded(std::time::Duration::from_secs(1))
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

#[test]
fn a_silent_exit_names_its_code_and_the_hook_that_may_have_refused() {
    let refused = silent(ExitStatus::from_raw(1 << 8));

    assert_eq!(
        refusal(&refused),
        "git exited with code 1 and printed no reason. A hook may have refused it."
    );
}

#[test]
fn a_silent_kill_says_a_signal_stopped_git() {
    let killed = silent(ExitStatus::from_raw(9));

    assert_eq!(
        refusal(&killed),
        "git was stopped by a signal and printed no reason."
    );
}

#[test]
fn the_last_value_set_is_the_one_git_uses() {
    let config = UserConfig::parse(b"pull.rebase\ntrue\0pull.rebase\nfalse\0");

    assert_eq!(config.get("pull.rebase"), Some(Some("false")));
}

#[test]
fn a_name_set_with_no_value_reads_as_set_without_one() {
    let config = UserConfig::parse(b"pull.rebase\0");

    assert_eq!(config.get("pull.rebase"), Some(None));
}

#[test]
fn a_value_keeps_its_own_line_breaks() {
    let config = UserConfig::parse(b"alias.two\nlog\n-1\0");

    assert_eq!(config.get("alias.two"), Some(Some("log\n-1")));
}

#[test]
fn stderr_wins_over_stdout_and_is_trimmed() {
    let output = Output {
        status: ExitStatus::from_raw(1 << 8),
        stdout: b"nothing to commit\n".to_vec(),
        stderr: b"\n  error: refused\n".to_vec(),
    };

    assert_eq!(refusal(&output), "error: refused");
}
