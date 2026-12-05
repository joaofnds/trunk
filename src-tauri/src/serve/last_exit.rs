//! The line a sharing listener leaves saying when and why it last exited.
//!
//! The Sharing section shows it when sharing is on and nothing answers. One line,
//! overwritten at each exit and removed when sharing is turned off, so it never
//! grows.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The file's name in the released build's data directory, which every build that
/// turns sharing on or off reads, since only the released build shares.
const NAME: &str = "sharing-last-exit";

/// Where the line is kept.
#[must_use]
pub fn path() -> PathBuf {
    within(&trunk_review::reviewdb::data_dir_for(
        crate::app_identity::RELEASED,
    ))
}

/// Where the line is kept in the data folder `data`.
#[must_use]
pub fn within(data: &Path) -> PathBuf {
    data.join(NAME)
}

/// Overwrite the line at `path` with `reason` and the time now.
///
/// # Errors
///
/// Returns why when the line cannot be written.
pub fn write(path: &Path, reason: &str) -> io::Result<()> {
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
pub fn record(path: &Path, reason: &str) {
    if let Err(error) = write(path, reason) {
        eprintln!("trunk serve: why it exited could not be written down: {error}");
    }
}

/// Why the listener last exited, as the line at `path` says after the time, or
/// `None` when there is no line.
#[must_use]
pub fn read(path: &Path) -> Option<String> {
    let line = std::fs::read_to_string(path).ok()?;
    let (_at, reason) = line.trim_end().split_once(' ')?;

    Some(reason.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_a_listener_writes_reads_back_as_its_reason_on_one_line() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("data").join(NAME);

        write(
            &path,
            "this Mac has more than one account\na person can sign in to",
        )
        .unwrap();

        assert_eq!(
            read(&path).as_deref(),
            Some("this Mac has more than one account a person can sign in to")
        );
    }

    #[test]
    fn the_line_starts_with_the_unix_time_it_was_written() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(NAME);
        let before = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();

        write(&path, "ended when told to").unwrap();

        let line = std::fs::read_to_string(&path).unwrap();
        let (at, _reason) = line.split_once(' ').unwrap();
        assert!(at.parse::<u64>().unwrap() >= before, "{line:?}");
    }

    #[test]
    fn a_later_exit_overwrites_the_line() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(NAME);

        write(&path, "first").unwrap();
        write(&path, "second").unwrap();

        assert_eq!(std::fs::read_to_string(&path).unwrap().lines().count(), 1);
        assert_eq!(read(&path).as_deref(), Some("second"));
    }

    #[test]
    fn no_line_reads_as_none() {
        let directory = tempfile::tempdir().unwrap();

        assert_eq!(read(&directory.path().join(NAME)), None);
    }
}
