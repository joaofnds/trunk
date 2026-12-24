use tauri::State;
use trunk_git::environment::Environment;
use trunk_git::error::{Code, TrunkError};

use crate::folder::Folder;

/// The folder `folder` names here, home when it names none, with its subfolders, so a
/// window on another machine can find a repository this Trunk never opened.
#[tauri::command]
pub(crate) async fn folder_entries(
    activity: crate::activity::Activity,
    folder: Option<String>,
    environment: State<'_, Environment>,
) -> Result<Folder, TrunkError> {
    let home = environment
        .path("HOME")
        .ok_or_else(|| TrunkError::new(Code::NoHome, "This Mac has no home folder"))?;

    activity
        .run_blocking(move || Folder::at(folder.as_deref(), &home))
        .await
}
