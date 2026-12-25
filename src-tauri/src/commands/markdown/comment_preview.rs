use crate::markdown::render_comment_text;
use crate::markup::Markup;

#[tauri::command]
#[must_use]
pub(crate) fn render_comment_preview(_activity: crate::activity::Activity, text: &str) -> Markup {
    render_comment_text(text)
}
