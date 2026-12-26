use trunk_git::error::TrunkError;

use crate::markdown::render_comment_text;
use crate::markup::Markup;

#[tauri::command]
pub(crate) async fn render_comment_preview(
    activity: crate::activity::Activity,
    text: String,
) -> Result<Markup, TrunkError> {
    activity
        .run_blocking(move || Ok(render_comment_text(&text)))
        .await
}
