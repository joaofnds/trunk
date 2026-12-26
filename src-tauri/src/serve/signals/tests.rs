mod signal_handling;

use super::Signals;
use signal_handling::{handling, receive};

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
