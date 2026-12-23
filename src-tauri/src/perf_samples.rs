//! Development-time performance instrumentation sink.
//!
//! The frontend buffers timing samples and hands them over in batches; this
//! appends them as JSON lines to a fixed path an agent can read while the app
//! is still running. Fixed rather than caller-supplied on purpose: the commands
//! take no path, so nothing on the frontend can direct a write elsewhere.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

pub(crate) fn path() -> PathBuf {
    PathBuf::from("/tmp/trunk-perf/samples.jsonl")
}

pub(crate) fn append(path: &Path, lines: &[String]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }

    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    for line in lines {
        writeln!(file, "{line}")?;
    }

    Ok(())
}

pub(crate) fn start_over(path: &Path) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }

    OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(path)?;

    Ok(())
}

#[cfg(test)]
mod tests;
