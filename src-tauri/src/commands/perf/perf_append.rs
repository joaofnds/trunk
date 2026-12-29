use trunk_git::error::{Code, TrunkError};

use crate::perf_samples;

/// Inert outside a debug build: the frontend gate keeps it unreachable in a
/// release, and this makes that structural rather than a matter of trust.
#[tauri::command]
pub(crate) async fn perf_append(
    activity: crate::activity::Activity,
    lines: Vec<String>,
) -> Result<(), TrunkError> {
    if !cfg!(debug_assertions) {
        return Ok(());
    }

    activity
        .run_blocking(move || {
            perf_samples::append(&perf_samples::path(), &lines)
                .map_err(|error| TrunkError::new(Code::Samples, error.to_string()))
        })
        .await
}
