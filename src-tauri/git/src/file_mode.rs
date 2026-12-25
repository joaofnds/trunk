use cap_std::fs::Permissions;
use git2::{Config, ErrorCode, FileMode};

/// Whether an entry with this mode is a file, whatever its permissions.
#[must_use]
pub const fn is_regular_file(mode: u32) -> bool {
    mode & 0o170_000 == 0o100_000
}

#[must_use]
pub fn is_link(mode: u32) -> bool {
    mode == u32::from(FileMode::Link)
}

#[must_use]
pub fn is_submodule(mode: u32) -> bool {
    mode == u32::from(FileMode::Commit)
}

/// The mode Git records for a file with these permissions.
#[cfg(unix)]
#[must_use]
pub fn of_a_file(permissions: &Permissions) -> FileMode {
    use cap_std::fs::PermissionsExt;

    if permissions.mode() & 0o100 == 0 {
        FileMode::Blob
    } else {
        FileMode::BlobExecutable
    }
}

#[cfg(not(unix))]
#[must_use]
pub const fn of_a_file(_: &Permissions) -> FileMode {
    FileMode::Blob
}

/// What `core.fileMode` says, which Git takes as true where it is unset.
///
/// # Errors
///
/// Fails when the setting holds something other than a boolean.
pub fn disk_keeps_executable_bits(config: &Config) -> Result<bool, git2::Error> {
    on_unless_set_off(config, "core.filemode")
}

/// What `core.symlinks` says, which Git takes as true where it is unset. Where it is off,
/// a link is checked out as a plain file holding its target.
///
/// # Errors
///
/// Fails when the setting holds something other than a boolean.
pub fn disk_keeps_links(config: &Config) -> Result<bool, git2::Error> {
    on_unless_set_off(config, "core.symlinks")
}

fn on_unless_set_off(config: &Config, name: &str) -> Result<bool, git2::Error> {
    match config.get_bool(name) {
        Err(error) if error.code() == ErrorCode::NotFound => Ok(true),
        read => read,
    }
}

#[cfg(test)]
mod tests;
