//! The line a sharing listener leaves saying when and why it last exited.
//!
//! The Sharing section shows it when sharing is on and nothing answers. One line,
//! overwritten at each exit and removed when sharing is turned off, so it never
//! grows.

#[cfg(unix)]
use std::io;
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::time::{SystemTime, UNIX_EPOCH};

/// The file's name in the released build's data directory, which every build that
/// turns sharing on or off reads, since only the released build shares.
const NAME: &str = "sharing-last-exit";

/// Where the line is kept in the data folder `data`.
#[must_use]
pub(crate) fn within(data: &Path) -> PathBuf {
    data.join(NAME)
}

/// Overwrite the line at `path` with `reason` and the time now.
///
/// # Errors
///
/// Returns why when the line cannot be written.
#[cfg(unix)]
pub(crate) fn write(path: &Path, reason: &str) -> io::Result<()> {
    if let Some(directory) = path.parent() {
        std::fs::create_dir_all(directory)?;
    }
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let reason = reason.replace('\n', " ");

    std::fs::write(path, format!("{at} {reason}\n"))
}

/// Overwrite the line at `path` with `reason` and the time now, or say on standard
/// error why it could not be, since a listener that is exiting tells nobody else.
#[cfg(unix)]
pub(crate) fn record(path: &Path, reason: &str) {
    if let Err(error) = write(path, reason) {
        eprintln!("trunk serve: why it exited could not be written down: {error}");
    }
}

/// Why the listener last exited, as the line at `path` says after the time, or
/// `None` when there is no line.
#[must_use]
pub(crate) fn read(path: &Path) -> Option<String> {
    let line = std::fs::read_to_string(path).ok()?;
    let (_at, reason) = line.trim_end().split_once(' ')?;

    Some(reason.to_owned())
}

#[cfg(test)]
mod tests;
