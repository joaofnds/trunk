use comrak::nodes::NodeValue;

use super::rendering::{build_options, render_html};
use crate::markup::Markup;

/// A comment has no file or revision, so a relative image has nothing to resolve against
/// and the sanitizer drops it.
#[must_use]
pub(crate) fn render_comment_text(text: &str) -> Markup {
    render_html(text, &comment_options())
}

/// Leaves out a block of code, unless the comment holds nothing else.
#[must_use]
pub(crate) fn comment_on_one_line(text: &str) -> String {
    let arena = comrak::Arena::new();
    let root = comrak::parse_document(&arena, text, &comment_options());

    let mut words = String::new();
    let mut code = String::new();
    for node in root.descendants() {
        match &node.data.borrow().value {
            NodeValue::Text(literal) => words.push_str(literal),
            NodeValue::Code(span) => words.push_str(&span.literal),
            NodeValue::CodeBlock(block) => code.push_str(&block.literal),
            NodeValue::SoftBreak | NodeValue::LineBreak => words.push(' '),
            value if value.block() => words.push(' '),
            _ => {}
        }
    }

    let words = single_spaced(&words);
    if words.is_empty() {
        return single_spaced(&code);
    }

    words
}

/// As on GitHub, each line break the writer typed stays one, and a leading `---` is a
/// rule rather than front matter, which would hide the text under it.
fn comment_options() -> comrak::Options<'static> {
    let mut options = build_options();
    options.render.hardbreaks = true;
    options.extension.front_matter_delimiter = None;

    options
}

fn single_spaced(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
