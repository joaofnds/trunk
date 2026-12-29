use trunk_git::widen;

use crate::syntax::merged_spans::spans_of;
use crate::syntax::{FileName, SyntaxToken, highlight_line_with};

const LINE: &str = r#"const style = { colors: { accent: "accent", fontSize: 15 }, [field]: source.value }; // accent"#;

pub(super) fn tokens_of(line: &str, extension: &str) -> Vec<SyntaxToken> {
    let mut highlighter = FileName(&format!("a.{extension}"))
        .highlighter()
        .expect("a grammar covers the extension");

    highlight_line_with(&mut highlighter, line)
}

pub(super) fn drawn_as<'line>(scope: &str, line: &'line str, extension: &str) -> Vec<&'line str> {
    tokens_of(line, extension)
        .iter()
        .filter(|token| token.scope == scope)
        .map(|token| &line[widen::indexes(token.start..token.end)])
        .collect()
}

pub(super) fn stand_out_from_strings(extension: &str) {
    assert_eq!(
        drawn_as("syn-property", LINE, extension),
        ["colors", "accent", "fontSize", "value"]
    );
    assert_eq!(drawn_as("syn-string", LINE, extension), ["accent"]);
}

pub(super) fn comment_of(length: usize) -> String {
    format!("/*{}", "x".repeat(length - 2))
}

pub(super) fn cover_each_line_of(snippet: &str, extension: &str) {
    let mut highlighter = FileName(&format!("a.{extension}"))
        .highlighter()
        .expect("a grammar covers the extension");
    for line in snippet.lines().filter(|line| !line.is_empty()) {
        let tokens = highlight_line_with(&mut highlighter, line);
        let length = u32::try_from(line.len()).expect("a short line");
        let merged = spans_of(line, &tokens, &[]);

        let edges: Vec<_> = merged.iter().map(|span| span.end).collect();
        let starts: Vec<_> = merged.iter().map(|span| span.start).collect();
        let expected: Vec<_> = std::iter::once(0)
            .chain(edges[..edges.len() - 1].iter().copied())
            .collect();

        assert_eq!(starts, expected, "{line:?} has a gap or an overlap");
        assert_eq!(edges.last(), Some(&length), "{line:?} is cut short");
    }
}
