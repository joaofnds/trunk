use super::what_git_said;
use std::os::unix::process::ExitStatusExt;
use std::process::{ExitStatus, Output};

fn failed(stdout: &str, stderr: &str) -> Output {
    Output {
        status: ExitStatus::from_raw(1 << 8),
        stdout: stdout.as_bytes().to_vec(),
        stderr: stderr.as_bytes().to_vec(),
    }
}

#[test]
fn what_git_said_puts_stderr_before_stdout() {
    let output = failed("CONFLICT in f\n", "From origin\n");

    assert_eq!(what_git_said(&output), "From origin\nCONFLICT in f");
}

#[test]
fn what_git_said_without_a_word_names_the_exit_code() {
    assert_eq!(
        what_git_said(&failed("", "\n")),
        "git exited with code 1 and printed no reason. A hook may have refused it."
    );
}
