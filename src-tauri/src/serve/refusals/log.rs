use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::off_the_runtime::off_the_runtime;

const KEPT: usize = 100;

/// The most bytes of a reason a line keeps, so the log stays under 52 KB whatever
/// Tailscale writes on its standard error.
const MOST: usize = 500;

#[derive(Debug)]
pub(crate) struct Refusals {
    path: PathBuf,
    now: fn() -> SystemTime,
    writing: Mutex<()>,
}

impl Refusals {
    #[must_use]
    pub(crate) const fn at(path: PathBuf, now: fn() -> SystemTime) -> Self {
        Self {
            path,
            now,
            writing: Mutex::new(()),
        }
    }

    pub(crate) async fn record(self: &Arc<Self>, reason: String) {
        let log = Arc::clone(self);
        let kept = off_the_runtime(move || {
            log.keep(&reason);
            Ok(())
        });

        if let Err(error) = kept.await {
            eprintln!("trunk serve: why it refused could not be written down: {error}");
        }
    }

    fn keep(&self, reason: &str) {
        eprintln!("trunk serve: {reason}");
        let _writing = self
            .writing
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Err(error) = write(&self.path, (self.now)(), reason) {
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

fn cut(reason: &str) -> String {
    if reason.len() <= MOST {
        return reason.to_owned();
    }

    format!("{}…", &reason[..reason.floor_char_boundary(MOST)])
}

#[cfg(test)]
mod tests;
