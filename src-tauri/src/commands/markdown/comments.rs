use super::rendering::{build_options, render_html};
use crate::markup::Markup;

/// Render a review comment's markdown body to sanitized HTML.
///
/// Comment text has no file or rev, so scheme-less image URLs are not
/// rewritten. Relative images have nothing to resolve against and the sanitizer
/// drops them; remote `http(s)` images render.
///
/// A comment renders as GitHub renders one: each line break the writer typed
/// stays a line break, and a leading `---` is a rule rather than the start of
/// front matter, which would hide the text under it.
#[must_use]
pub(crate) fn render_comment_text(text: &str) -> Markup {
    let mut options = build_options();
    options.render.hardbreaks = true;
    options.extension.front_matter_delimiter = None;
    render_html(text, &options, &|_| None)
}

/// A comment's text as its card will show it, for the editor's preview.
#[tauri::command]
#[must_use]
pub(crate) fn render_comment_preview(_activity: crate::activity::Activity, text: &str) -> Markup {
    render_comment_text(text)
}
