use tauri::State;

use crate::file_labels::{FileLabels, Style};

#[tauri::command]
pub(crate) fn get_file_label_style(
    _activity: crate::activity::Activity,
    labels: State<'_, FileLabels>,
) -> Style {
    labels.style()
}
