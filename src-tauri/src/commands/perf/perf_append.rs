use trunk_git::error::{Code, TrunkError};

use crate::perf_samples;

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

    perf_samples::append(&perf_samples::path(), &lines)
        .map_err(|e| TrunkError::new(Code::Samples, e.to_string()))
}
