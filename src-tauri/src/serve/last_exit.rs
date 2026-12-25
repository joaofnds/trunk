#[cfg(unix)]
use std::io;
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::time::{SystemTime, UNIX_EPOCH};

/// The file's name in the released build's data directory, which every build that
/// turns sharing on or off reads, since only the released build shares.
const NAME: &str = "sharing-last-exit";

#[must_use]
pub(crate) fn within(data: &Path) -> PathBuf {
    data.join(NAME)
}

#[cfg(unix)]
pub(crate) fn write(path: &Path, at: SystemTime, reason: &str) -> io::Result<()> {
    if let Some(directory) = path.parent() {
        std::fs::create_dir_all(directory)?;
    }
    let at = at.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let reason = reason.replace('\n', " ");

    std::fs::write(path, format!("{at} {reason}\n"))
}

#[cfg(unix)]
pub(crate) fn record(path: &Path, at: SystemTime, reason: &str) {
    if let Err(error) = write(path, at, reason) {
        eprintln!("trunk serve: why it exited could not be written down: {error}");
    }
}

#[must_use]
pub(crate) fn read(path: &Path) -> Option<String> {
    let line = std::fs::read_to_string(path).ok()?;
    let (_at, reason) = line.trim_end().split_once(' ')?;

    Some(reason.to_owned())
}

#[cfg(test)]
mod tests;
