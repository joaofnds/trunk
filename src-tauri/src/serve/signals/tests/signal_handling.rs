pub(super) fn receive(signal: libc::c_int) {
    // SAFETY: `raise` takes a signal number and touches no memory of ours. The
    // signal is caught, since `Signals` holds each one these tests raise.
    assert_eq!(unsafe { libc::raise(signal) }, 0);
}

pub(super) fn handling(signal: libc::c_int) -> libc::sighandler_t {
    let mut action = std::mem::MaybeUninit::<libc::sigaction>::uninit();
    // SAFETY: with no new action, `sigaction` only writes the present one to
    // `action`, which is read once it has.
    unsafe {
        assert_eq!(
            libc::sigaction(signal, std::ptr::null(), action.as_mut_ptr()),
            0
        );
        action.assume_init().sa_sigaction
    }
}
