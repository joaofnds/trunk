pub(crate) fn end(pid: u32, signal: libc::c_int) {
    let pid = libc::pid_t::try_from(pid).expect("a process id fits pid_t");
    unsafe { libc::kill(pid, signal) };
}

/// Send `signal` to every process in the group `leader` leads, and say whether there
/// was one to send it to. Signal 0 only asks.
pub(crate) fn signal_group(leader: u32, signal: libc::c_int) -> bool {
    let group = libc::pid_t::try_from(leader).expect("a process id fits pid_t");
    unsafe { libc::kill(-group, signal) == 0 }
}

/// Blocks until the child `pid` has exited, and leaves its exit status for whoever
/// started it to collect.
pub(crate) fn wait_for_exit(pid: u32) {
    let mut ended = std::mem::MaybeUninit::<libc::siginfo_t>::uninit();
    let waited = unsafe {
        libc::waitid(
            libc::P_PID,
            pid,
            ended.as_mut_ptr(),
            libc::WEXITED | libc::WNOWAIT,
        )
    };

    assert_eq!(waited, 0, "{}", std::io::Error::last_os_error());
}
