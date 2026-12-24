mod merged_spans;
mod theme;

use std::path::Path;
use std::sync::LazyLock;

use syntect::easy::HighlightLines;
use syntect::parsing::{SyntaxReference, SyntaxSet};

pub use self::merged_spans::MergedSpan;
pub(crate) use self::merged_spans::{merge_spans, merged_spans_to_utf16};
use self::theme::{THEME, color_to_css_class};
use serde::Serialize;

#[derive(Debug, Serialize, Clone, Default, PartialEq, Eq)]
pub(crate) struct SyntaxToken {
    pub start: u32,
    pub end: u32,
    pub scope: &'static str,
}

static SYNTAX_SET: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_newlines);

/// syntect's Markdown grammar backtracks for up to about 250 ms on a line that mixes
/// `**bold**` and `` `inline code` ``, so no highlighter is ever built from it.
///
/// These are syntect's own `Markdown.file_extensions`, not the Rendered view's set in
/// `src/lib/markdown.ts`: `mkd` has no grammar, and `markdn` has one and would stall.
const MARKDOWN_GRAMMAR_NAMES: [&str; 4] = ["md", "mdown", "markdown", "markdn"];

/// What follows the last dot of a file's name, empty for a name without one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Extension<'a>(&'a str);

impl<'a> Extension<'a> {
    #[must_use]
    pub(crate) fn of(path: &'a str) -> Self {
        let extension = Path::new(path)
            .extension()
            .and_then(|extension| extension.to_str());

        Self(extension.unwrap_or(""))
    }

    #[must_use]
    pub(crate) fn is_one_of(self, extensions: &[&str]) -> bool {
        extensions.contains(&self.0)
    }

    /// Whether [`Self::highlighter`] would build one.
    #[must_use]
    pub(crate) fn has_highlighter(self) -> bool {
        syntax_for_extension(self.0).is_some()
    }

    /// A highlighter for the files with this extension, or `None` when no grammar covers
    /// them.
    #[must_use]
    pub(crate) fn highlighter(self) -> Option<HighlightLines<'static>> {
        syntax_for_extension(self.0).map(|syntax| HighlightLines::new(syntax, &THEME))
    }
}

/// A highlighter for the language a fenced code block names, such as "rust", which syntect
/// resolves differently from a file extension.
pub(crate) fn create_highlighter_by_token(token: &str) -> Option<HighlightLines<'static>> {
    usable_grammar(token, SyntaxSet::find_syntax_by_token)
        .map(|syntax| HighlightLines::new(syntax, &THEME))
}

/// The tokens of one line. The highlighter carries its state from each line to the next, so
/// the lines of a file go through one highlighter in order.
pub(crate) fn highlight_line_with(
    highlighter: &mut HighlightLines<'_>,
    content: &str,
) -> Vec<SyntaxToken> {
    // The *_newlines syntax sets expect newline-terminated lines.
    let normalized = if content.ends_with('\n') {
        content.to_string()
    } else {
        format!("{content}\n")
    };
    let ranges = highlighter
        .highlight_line(&normalized, &SYNTAX_SET)
        .unwrap_or_default();

    let content_len = u32::try_from(content.len()).unwrap_or(u32::MAX);
    let mut tokens = Vec::new();
    let mut offset: u32 = 0;
    for (style, text) in &ranges {
        let start = offset;
        offset += u32::try_from(text.len()).unwrap_or(u32::MAX);
        let end = offset.min(content_len);
        let scope = color_to_css_class(style.foreground);
        if start < end && !scope.is_empty() {
            tokens.push(SyntaxToken { start, end, scope });
        }
    }

    tokens
}

fn syntax_for_extension(extension: &str) -> Option<&'static SyntaxReference> {
    usable_grammar(extension, SyntaxSet::find_syntax_by_extension)
}

/// The grammar `find` gives for `name`, unless it is plain text or the refused Markdown
/// one. syntect ignores case, so the refusal does too.
fn usable_grammar(
    name: &str,
    find: impl FnOnce(&'static SyntaxSet, &str) -> Option<&'static SyntaxReference>,
) -> Option<&'static SyntaxReference> {
    if MARKDOWN_GRAMMAR_NAMES.contains(&name.to_lowercase().as_str()) {
        return None;
    }

    find(&SYNTAX_SET, name).filter(|syntax| syntax.name != "Plain Text")
}

#[cfg(test)]
mod tests;
