//! How a watch of a worktree is set up: what its watcher is built with, and how its
//! paths are registered.

use std::path::PathBuf;

use notify::{Config, RecursiveMode, Watcher};

/// What a watch's watcher is built with. A symlinked directory is watched as the link
/// git tracks, and never followed into its target, which can lie anywhere and hold
/// anything.
#[must_use]
pub fn config() -> Config {
    Config::default().with_follow_symlinks(false)
}

/// Watches each of `paths` and everything under it, with one start of the platform's watch.
///
/// Each separate registration of notify's macOS watcher stops and restarts its stream, and
/// each of those waits on fseventsd.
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
mod tests {
    use super::config;

    #[test]
    fn a_watch_leaves_a_symlinked_directory_unfollowed() {
        assert!(!config().follow_symlinks());
    }
}
