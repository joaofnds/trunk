use std::os::unix::process::ExitStatusExt;

use super::*;

const fn silent(status: ExitStatus) -> Output {
    Output {
        status,
        stdout: Vec::new(),
        stderr: Vec::new(),
    }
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
fn stderr_wins_over_stdout_and_is_trimmed() {
    let output = Output {
        status: ExitStatus::from_raw(1 << 8),
        stdout: b"nothing to commit\n".to_vec(),
        stderr: b"\n  error: refused\n".to_vec(),
    };

    assert_eq!(refusal(&output), "error: refused");
}
