use super::rendering::{build_options, render_html};
use crate::markup::Markup;

/// A comment has no file or revision, so a relative image has nothing to resolve against
/// and the sanitizer drops it.
///
/// As on GitHub, each line break the writer typed stays one, and a leading `---` is a
/// rule rather than front matter, which would hide the text under it.
#[must_use]
pub(crate) fn render_comment_text(text: &str) -> Markup {
    let mut options = build_options();
    options.render.hardbreaks = true;
    options.extension.front_matter_delimiter = None;
    render_html(text, &options)
}
