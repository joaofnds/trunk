use super::shown::{added, both_sides, deleted, highlighted, syntax_classes};
use crate::file_diff::DiffLine;

/// The deleted and the added line of a file whose one line was edited.
fn edited(path: &str, old: &str, new: &str) -> Vec<DiffLine> {
    highlighted(
        path,
        [vec![deleted(1, old), added(1, new)]],
        both_sides(old, new),
    )
}

/// The text the views read for a span, which they cut by UTF-16 units.
fn utf16_slice(content: &str, start: u32, end: u32) -> String {
    let units: Vec<u16> = content.encode_utf16().collect();
    String::from_utf16_lossy(&units[start as usize..end as usize])
}

fn emphasized(line: &DiffLine) -> Vec<String> {
    line.spans
        .iter()
        .filter(|span| span.emphasized)
        .map(|span| utf16_slice(&line.content, span.start, span.end))
        .collect()
}

#[test]
fn a_changed_word_after_accented_characters_is_emphasized() {
    let lines = edited("notes.txt", "ação já começou aqui", "ação já terminou aqui");

    assert_eq!(emphasized(&lines[0]), ["começou"]);
    assert_eq!(emphasized(&lines[1]), ["terminou"]);
}

#[test]
fn a_changed_word_after_an_emoji_is_emphasized() {
    let lines = edited("notes.txt", "🎉 muda velho agora", "🎉 muda novo agora");

    assert_eq!(emphasized(&lines[0]), ["velho"]);
    assert_eq!(emphasized(&lines[1]), ["novo"]);
}

#[test]
fn a_token_after_accented_characters_is_colored() {
    let lines = edited(
        "example.rs",
        "let saudação = 1; // nota",
        "let saudação = 2; // nota",
    );

    let comment: String = lines[1]
        .spans
        .iter()
        .filter(|span| span.syntax_class == "syn-comment")
        .map(|span| utf16_slice(&lines[1].content, span.start, span.end))
        .collect();
    assert_eq!(comment, "// nota");
}

/// The Markdown grammar backtracks without end on a line that mixes bold and code, so
/// Markdown is never parsed.
#[test]
fn markdown_is_emphasized_and_never_colored() {
    let lines = edited(
        "notes.md",
        "the value is plain here",
        "the value is **bold** `code` here",
    );

    assert_eq!(syntax_classes(&lines[1]), [] as [&str; 0]);
    assert_eq!(emphasized(&lines[1]).concat(), "**bold** `code`");
}
