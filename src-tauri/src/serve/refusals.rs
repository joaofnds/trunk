//! The lines a sharing listener keeps saying why it refused a connection.
//!
//! launchd sends the listener's standard error nowhere, so these lines are what is
//! left on the sharing Mac to tell why another Mac was turned away. Each line is the
//! time it was written and a reason, oldest first.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// The file's name in the released build's data directory, beside the last-exit line.
const NAME: &str = "sharing-refusals";

/// How many lines the log keeps.
const KEPT: usize = 100;

/// The most bytes of a reason a line keeps, so the log stays under 52 KB whatever
/// Tailscale writes on its standard error.
const MOST: usize = 500;

/// Where the log is kept in the data folder `data`.
#[must_use]
pub fn within(data: &Path) -> PathBuf {
    data.join(NAME)
}

/// The refusal log at one path, which a listener's connections write in turn.
#[derive(Debug)]
pub struct Refusals {
    path: PathBuf,
    writing: Mutex<()>,
}

impl Refusals {
    /// The log at `path`, which need not exist yet.
    #[must_use]
    pub const fn at(path: PathBuf) -> Self {
        Self {
            path,
            writing: Mutex::new(()),
        }
    }

    /// Say `reason` on standard error and keep it as the log's newest line, or say
    /// there why it could not be kept.
    pub fn record(&self, reason: &str) {
        eprintln!("trunk serve: {reason}");
        let _writing = self
            .writing
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Err(error) = write(&self.path, SystemTime::now(), reason) {
            eprintln!("trunk serve: why it refused could not be written down: {error}");
        }
    }
}

/// Add `reason`, written at `at`, as the newest line of the log at `path`, and let
/// the oldest go past the latest [`KEPT`]. The new log replaces the old one whole,
/// so a listener ended mid-write leaves the old one.
fn write(path: &Path, at: SystemTime, reason: &str) -> io::Result<()> {
    let log = match std::fs::read(path) {
        Ok(log) => String::from_utf8_lossy(&log).into_owned(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error),
    };
    let at = at.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let newest = format!("{at} {}", cut(&reason.replace('\n', " ")));
    let lines: Vec<&str> = log.lines().chain([newest.as_str()]).collect();
    let kept = &lines[lines.len().saturating_sub(KEPT)..];

    let directory = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(directory)?;
    let mut next = tempfile::NamedTempFile::new_in(directory)?;
    next.write_all((kept.join("\n") + "\n").as_bytes())?;
    next.persist(path)?;
    Ok(())
}

/// `reason`, or its first [`MOST`] bytes up to a whole character and a mark that
/// says the rest was cut.
fn cut(reason: &str) -> String {
    if reason.len() <= MOST {
        return reason.to_owned();
    }
    format!("{}…", &reason[..reason.floor_char_boundary(MOST)])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reasons(path: &Path) -> Vec<String> {
        std::fs::read_to_string(path)
            .unwrap()
            .lines()
            .map(|line| line.split_once(' ').unwrap().1.to_owned())
            .collect()
    }

    fn unix_seconds() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
    }

    #[test]
    fn each_line_is_the_unix_time_it_was_written_and_then_the_reason() {
        let directory = tempfile::tempdir().unwrap();
        let path = within(directory.path());

        let before = unix_seconds();
        Refusals::at(path.clone()).record("Tailscale failed");
        let after = unix_seconds();

        let log = std::fs::read_to_string(&path).unwrap();
        let (at, reason) = log.strip_suffix('\n').unwrap().split_once(' ').unwrap();
        let at: u64 = at.parse().unwrap();
        assert!(
            (before..=after).contains(&at),
            "{at} is not in {before}..={after}"
        );
        assert_eq!(reason, "Tailscale failed");
    }

    #[test]
    fn the_log_keeps_the_latest_hundred_lines_and_lets_older_ones_go() {
        let directory = tempfile::tempdir().unwrap();
        let path = within(directory.path());
        let refusals = Refusals::at(path.clone());

        for reason in 0..=100 {
            refusals.record(&reason.to_string());
        }

        let latest: Vec<String> = (1..=100).map(|reason| reason.to_string()).collect();
        assert_eq!(reasons(&path), latest);
    }

    #[test]
    fn a_reason_over_several_lines_is_kept_on_one() {
        let directory = tempfile::tempdir().unwrap();
        let path = within(directory.path());

        Refusals::at(path.clone()).record("Tailscale failed\nexit status: 1");

        assert_eq!(reasons(&path), vec!["Tailscale failed exit status: 1"]);
    }

    #[test]
    fn a_long_reason_is_cut_to_its_first_five_hundred_bytes_on_a_character() {
        let directory = tempfile::tempdir().unwrap();
        let path = within(directory.path());

        Refusals::at(path.clone()).record(&format!("a{}", "é".repeat(300)));

        assert_eq!(reasons(&path), vec![format!("a{}…", "é".repeat(249))]);
    }

    #[test]
    fn a_log_that_is_not_utf8_still_takes_the_next_reason() {
        let directory = tempfile::tempdir().unwrap();
        let path = within(directory.path());
        std::fs::write(&path, b"1 garbled \xff\n").unwrap();

        Refusals::at(path.clone()).record("Tailscale failed");

        assert_eq!(reasons(&path), vec!["garbled \u{fffd}", "Tailscale failed"]);
    }

    #[test]
    fn writing_a_reason_leaves_nothing_but_the_log_in_its_folder() {
        let directory = tempfile::tempdir().unwrap();

        Refusals::at(within(directory.path())).record("Tailscale failed");

        let names: Vec<_> = std::fs::read_dir(directory.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![NAME]);
    }
}
