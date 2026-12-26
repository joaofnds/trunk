/// Runs `act` in a process that can grow no file past `bytes`.
pub(super) fn with_room_for<T>(bytes: libc::rlim_t, act: impl FnOnce() -> T) -> T {
    let mut before = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: the call only fills in `before`.
    assert_eq!(
        unsafe { libc::getrlimit(libc::RLIMIT_FSIZE, &raw mut before) },
        0
    );
    // A process past its limit is killed unless it ignores the signal that says so.
    // SAFETY: ignoring a signal runs no code.
    unsafe { libc::signal(libc::SIGXFSZ, libc::SIG_IGN) };

    set_file_limit(&libc::rlimit {
        rlim_cur: bytes,
        ..before
    });
    let done = act();
    set_file_limit(&before);

    done
}

fn set_file_limit(limit: &libc::rlimit) {
    // SAFETY: the call only reads `limit`.
    assert_eq!(unsafe { libc::setrlimit(libc::RLIMIT_FSIZE, limit) }, 0);
}
