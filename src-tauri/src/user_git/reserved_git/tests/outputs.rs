use std::os::unix::process::ExitStatusExt;
use std::process::{ExitStatus, Output};

pub(super) fn failed(stdout: &str, stderr: &str) -> Output {
    Output {
        status: ExitStatus::from_raw(1 << 8),
        stdout: stdout.as_bytes().to_vec(),
        stderr: stderr.as_bytes().to_vec(),
    }
}
