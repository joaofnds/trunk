use std::path::Path;

use trunk_git::error::TrunkError;
use trunk_git::repository;

use super::super::on_repository;

/// The repository a chosen folder lies inside, when the folder is not its root, so
/// the user can be offered the repository instead of a refusal.
///
/// # Errors
///
/// Returns `spawn_error` when the blocking task cannot be joined.
#[tauri::command]
pub async fn enclosing_repository(
    activity: crate::activity::Activity,
    path: String,
) -> Result<Option<String>, TrunkError> {
    on_repository::blocking(&activity, move || {
        let root = repository::enclosing_repository(Path::new(&path));

        Ok(root.map(|root| root.display().to_string()))
    })
    .await
}
