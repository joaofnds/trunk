//! Development-time performance instrumentation sink.
//!
//! The frontend buffers timing samples and hands them over in batches; this
//! appends them as JSON lines to a fixed path an agent can read while the app
//! is still running. Fixed rather than caller-supplied on purpose: the command
//! takes no path, so nothing on the frontend can direct a write elsewhere.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use trunk_git::error::{Code, TrunkError};

#[must_use]
pub fn samples_path() -> PathBuf {
    PathBuf::from("/tmp/trunk-perf/samples.jsonl")
}

fn append_samples(path: &Path, lines: &[String]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }

    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    for line in lines {
        writeln!(file, "{line}")?;
    }

    Ok(())
}

fn truncate_samples(path: &Path) -> std::io::Result<()> {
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

/// Inert outside a debug build: the frontend gate keeps it unreachable in a
/// release, and this makes that structural rather than a matter of trust.
///
/// # Errors
///
/// Returns the filesystem error's text when the samples file will not append.
#[tauri::command]
pub fn perf_append(
    _activity: crate::activity::Activity,
    lines: Vec<String>,
) -> Result<(), TrunkError> {
    if !cfg!(debug_assertions) {
        return Ok(());
    }

    append_samples(&samples_path(), &lines)
        .map_err(|e| TrunkError::new(Code::Samples, e.to_string()))
}

/// Starts a fresh measurement session and answers where to read it.
///
/// # Errors
///
/// Returns the filesystem error's text when the samples file will not truncate.
#[tauri::command]
pub fn perf_reset(_activity: crate::activity::Activity) -> Result<String, TrunkError> {
    if !cfg!(debug_assertions) {
        return Ok(String::new());
    }

    let path = samples_path();
    truncate_samples(&path).map_err(|e| TrunkError::new(Code::Samples, e.to_string()))?;

    Ok(path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests;
