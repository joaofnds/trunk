use tauri::State;
use trunk_git::environment::Environment;
use trunk_git::error::{Code, TrunkError};

use crate::folder::Folder;

#[tauri::command]
pub(crate) async fn folder_entries(
    activity: crate::activity::Activity,
    folder: String,
    environment: State<'_, Environment>,
) -> Result<Folder, TrunkError> {
    let home = environment
        .path("HOME")
        .ok_or_else(|| TrunkError::new(Code::NoHome, "This Mac has no home folder"))?;

    activity
        .run_blocking(move || Folder::at(&folder, &home))
        .await
}
