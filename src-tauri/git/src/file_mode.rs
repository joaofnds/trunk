use cap_std::fs::Permissions;
use git2::{Config, FileMode};

use crate::setting;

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

/// # Errors
///
/// Fails when the setting holds something other than a boolean.
pub fn disk_keeps_executable_bits(config: &Config) -> Result<bool, git2::Error> {
    Ok(setting::boolean(config, "core.filemode")?.unwrap_or(true))
}

/// # Errors
///
/// Fails when the setting holds something other than a boolean.
pub fn disk_keeps_links(config: &Config) -> Result<bool, git2::Error> {
    Ok(setting::boolean(config, "core.symlinks")?.unwrap_or(true))
}

#[cfg(test)]
mod tests;
