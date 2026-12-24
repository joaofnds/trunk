use trunk_git::error::{Code, TrunkError};

use crate::perf_samples;

/// Starts a fresh measurement session and answers where to read it.
#[tauri::command]
pub(crate) fn perf_reset(_activity: crate::activity::Activity) -> Result<String, TrunkError> {
    if !cfg!(debug_assertions) {
        return Ok(String::new());
    }

    let path = perf_samples::path();
    perf_samples::start_over(&path).map_err(|e| TrunkError::new(Code::Samples, e.to_string()))?;

    Ok(path.to_string_lossy().into_owned())
}
