use std::path::PathBuf;

use notify::{Config, RecursiveMode, Watcher};

/// A symlinked directory is watched as the link git tracks, and never followed into its
/// target, which can lie anywhere and hold anything.
#[must_use]
pub(crate) fn config() -> Config {
    Config::default().with_follow_symlinks(false)
}

/// Each separate registration of notify's macOS watcher stops and restarts its stream,
/// and each of those waits on fseventsd.
///
/// # Errors
///
/// Returns notify's error when a path will not register.
pub fn register(watcher: &mut impl Watcher, paths: &[PathBuf]) -> notify::Result<()> {
    let mut batch = watcher.paths_mut();

    for path in paths {
        batch.add(path, RecursiveMode::Recursive)?;
    }

    batch.commit()
}

#[cfg(test)]
mod tests;
