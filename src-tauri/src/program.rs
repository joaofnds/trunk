use std::os::unix::process::CommandExt;
use std::path::Path;

/// Returns only when `program` could not be started.
pub(crate) fn replace_this_process(program: &Path) -> std::io::Error {
    std::process::Command::new(program)
        .args(std::env::args_os().skip(1))
        .exec()
}
