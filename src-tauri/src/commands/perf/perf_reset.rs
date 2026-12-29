use trunk_git::error::{Code, TrunkError};

use crate::perf_samples;

#[tauri::command]
pub(crate) async fn perf_reset(activity: crate::activity::Activity) -> Result<String, TrunkError> {
    if !cfg!(debug_assertions) {
        return Ok(String::new());
    }

    activity
        .run_blocking(|| {
            let path = perf_samples::path();
            perf_samples::start_over(&path)
                .map_err(|error| TrunkError::new(Code::Samples, error.to_string()))?;

            Ok(path.to_string_lossy().into_owned())
        })
        .await
}
