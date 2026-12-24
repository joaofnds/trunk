use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

/// Writes `script` to `path` as a program anyone can run.
pub(crate) fn write_program(path: &Path, script: &str) {
    std::fs::write(path, script).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}
