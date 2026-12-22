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
mod tests;
