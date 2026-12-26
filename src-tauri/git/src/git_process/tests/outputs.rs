use std::process::{ExitStatus, Output};

pub(super) const fn silent(status: ExitStatus) -> Output {
    Output {
        status,
        stdout: Vec::new(),
        stderr: Vec::new(),
    }
}
