//! The lines a sharing listener keeps saying why it refused a connection.
//!
//! launchd sends the listener's standard error nowhere, so these lines are what is
//! left on the sharing Mac to tell why another Mac was turned away. Each line is the
//! time it was written and a reason, oldest first.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// The file's name in the released build's data directory, beside the last-exit line.
const NAME: &str = "sharing-refusals";

/// How many lines the log keeps. A hundred lines of a reason each stay under 16 KB.
const KEPT: usize = 100;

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
/// the oldest go past the latest [`KEPT`].
fn write(path: &Path, at: SystemTime, reason: &str) -> io::Result<()> {
    let log = match std::fs::read_to_string(path) {
        Ok(log) => log,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error),
    };
    let at = at.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let newest = format!("{at} {}", reason.replace('\n', " "));
    let lines: Vec<&str> = log.lines().chain([newest.as_str()]).collect();
    let kept = &lines[lines.len().saturating_sub(KEPT)..];

    if let Some(directory) = path.parent() {
        std::fs::create_dir_all(directory)?;
    }
    std::fs::write(path, kept.join("\n") + "\n")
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

    #[test]
    fn the_log_keeps_the_latest_lines_and_lets_older_ones_go() {
        let directory = tempfile::tempdir().unwrap();
        let path = within(directory.path());

        for reason in 0..=KEPT {
            write(&path, UNIX_EPOCH, &reason.to_string()).unwrap();
        }

        let kept = reasons(&path);
        assert_eq!(kept.len(), KEPT);
        assert_eq!((kept[0].as_str(), kept[KEPT - 1].as_str()), ("1", "100"));
    }

    #[test]
    fn a_reason_over_several_lines_is_kept_on_one() {
        let directory = tempfile::tempdir().unwrap();
        let path = within(directory.path());

        write(&path, UNIX_EPOCH, "Tailscale failed\nexit status: 1").unwrap();

        assert_eq!(reasons(&path), vec!["Tailscale failed exit status: 1"]);
    }
}
