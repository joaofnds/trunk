use std::path::Path;

use trunk_git::error::TrunkError;
use trunk_git::repository;

use super::super::on_repository;

#[tauri::command]
pub(crate) async fn enclosing_repository(
    activity: crate::activity::Activity,
    path: String,
) -> Result<Option<String>, TrunkError> {
    on_repository::blocking(&activity, move || {
        let root = repository::enclosing_repository(Path::new(&path));

        Ok(root.map(|root| root.display().to_string()))
    })
    .await
}
