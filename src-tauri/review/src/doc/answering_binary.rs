use std::path::{Path, PathBuf};

use trunk_git::environment::Environment;

/// The binary an agent runs the review verbs through, at a path that outlives
/// this process.
///
/// An `AppImage` runs from a mount that vanishes when it exits, and its
/// runtime names the stable outer file in `APPIMAGE` and the mount in `APPDIR`.
///
/// # Errors
///
/// When the running binary's own path cannot be read.
pub fn answering_binary(environment: &Environment) -> std::io::Result<PathBuf> {
    let running = std::env::current_exe()?;
    let image = AppImage {
        file: environment.path("APPIMAGE"),
        mount: environment.path("APPDIR"),
    };

    Ok(image.outer_file_of(&running).unwrap_or(running))
}

/// What the environment says about an `AppImage`. A child process inherits
/// both variables, so they describe this process only when it runs inside
/// that mount.
struct AppImage {
    file: Option<PathBuf>,
    mount: Option<PathBuf>,
}

impl AppImage {
    fn outer_file_of(self, running: &Path) -> Option<PathBuf> {
        let (file, mount) = (self.file?, self.mount?);
        let ours = mount.is_absolute() && running.starts_with(&mount);

        (ours && file.is_absolute() && file.is_file()).then_some(file)
    }
}

#[cfg(test)]
mod tests;
