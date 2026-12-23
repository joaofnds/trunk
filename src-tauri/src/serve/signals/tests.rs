use super::Signals;

fn receive(signal: libc::c_int) {
    // SAFETY: `raise` takes a signal number and touches no memory of ours. The
    // signal is caught, since `Signals` holds each one these tests raise.
    assert_eq!(unsafe { libc::raise(signal) }, 0);
}

mod when_the_process_is_given_away {
    use super::*;

    #[test]
    fn says_so_of_a_signal_nothing_had_heard_yet() {
        let signals = Signals::listen().unwrap();
        receive(libc::SIGTERM);

        let told = signals.let_go();

        assert!(told);
    }

    #[test]
    fn says_so_when_no_signal_came() {
        let signals = Signals::listen().unwrap();

        let told = signals.let_go();

        assert!(!told);
    }

    #[test]
    fn leaves_the_next_signal_to_end_the_process() {
        let signals = Signals::listen().unwrap();

        signals.let_go();

        assert_eq!(handling(libc::SIGTERM), libc::SIG_DFL);
        assert_eq!(handling(libc::SIGINT), libc::SIG_DFL);
        assert_eq!(handling(libc::SIGHUP), libc::SIG_DFL);
    }
}

/// What the process does with `signal`.
fn handling(signal: libc::c_int) -> libc::sighandler_t {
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
