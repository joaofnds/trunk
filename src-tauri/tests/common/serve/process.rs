pub(super) fn end(pid: u32, signal: libc::c_int) {
    let pid = libc::pid_t::try_from(pid).expect("a process id fits pid_t");
    unsafe { libc::kill(pid, signal) };
}

/// Send `signal` to every process in the group `leader` leads, and say whether there
/// was one to send it to. Signal 0 only asks.
pub(super) fn signal_group(leader: u32, signal: libc::c_int) -> bool {
    let group = libc::pid_t::try_from(leader).expect("a process id fits pid_t");
    unsafe { libc::kill(-group, signal) == 0 }
}
