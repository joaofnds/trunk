use std::os::unix::process::CommandExt;
use std::path::Path;

/// Runs `program` in this process with the arguments this one was given, and returns only
/// when it could not be started.
pub(crate) fn replace_this_process(program: &Path) -> std::io::Error {
    std::process::Command::new(program)
        .args(std::env::args_os().skip(1))
        .exec()
}
