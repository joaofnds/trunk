use std::path::{Path, PathBuf};

use crate::environment::Environment;

/// A child process inherits `APPIMAGE` and `APPDIR`, so they describe a program only when
/// it runs inside the mount they name.
#[must_use]
pub fn file_of(running: &Path, environment: &Environment) -> Option<PathBuf> {
    let file = environment.path("APPIMAGE")?;
    let named_mount = environment.path("APPDIR")?;
    if !named_mount.is_absolute() {
        return None;
    }

    // The system names a running program by its real path, while `APPDIR` keeps a link in
    // the path of the temporary folder.
    let mount = named_mount.canonicalize().unwrap_or(named_mount);
    let ours = running.starts_with(mount);

    (ours && file.is_absolute() && file.is_file()).then_some(file)
}

#[cfg(all(test, unix))]
mod tests;
