use trunk_git::error::{Code, TrunkError};

/// Runs `work`, which opens a repository or reads a file, where it holds up no other task.
pub(crate) async fn off_the_runtime<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, TrunkError> + Send + 'static,
) -> Result<T, TrunkError> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| TrunkError::new(Code::SpawnError, error.to_string()))?
}
