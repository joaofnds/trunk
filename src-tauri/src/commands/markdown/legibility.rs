use super::tokens::{Token, tag_name, tokenize};
use crate::markup::{FOLD_NOTE_CLASS, MD_TINT_CLASSES, MD_WORD_CLASSES};
use std::ops::Range;

/// Whether a fragment marks one of its items or rows as changed.
pub(super) fn tinted(html: &str) -> bool {
    MD_TINT_CLASSES
        .iter()
        .any(|class| html.contains(&format!("class=\"{class}\"")))
}

/// Whether a fragment marks one of its words as changed. It looks for the attribute, since
/// a document may name the classes as prose.
pub(super) fn has_word_mark(html: &str) -> bool {
    MD_WORD_CLASSES
        .iter()
        .any(|class| html.contains(&format!("class=\"{class}\">")))
}

/// Whether the marks of a changed pair show the reader what changed. A mark can wrap
/// content the sanitizer took out, and then paints nothing. A mark can also cover the whole
/// block, as when a heading changes its level, and then leaves no text to read it against.
pub(super) fn marks_point_at_words(before: &str, after: &str) -> bool {
    let before = MarkedWords::of(before);
    let after = MarkedWords::of(after);

    let marks_a_word = before.marked || after.marked;
    let leaves_text_to_read_it_against = before.unmarked && after.unmarked;

    marks_a_word && leaves_text_to_read_it_against
}

/// Whether a fragment has a word or an image inside its marks, and outside them.
struct MarkedWords {
    marked: bool,
    unmarked: bool,
}

impl MarkedWords {
    /// An author's own `<del>` may sit inside a mark, so a mark ends at the close that
    /// matches it rather than at the first.
    fn of(html: &str) -> Self {
        let mut found = Self {
            marked: false,
            unmarked: false,
        };
        let mut depth = 0_usize;

        for token in tokenize(html) {
            let shown = match &token {
                Token::Tag(tag) if opens_a_mark(tag, depth) => {
                    depth += 1;
                    false
                }
                Token::Tag(tag) if matches!(tag.as_str(), "</del>" | "</ins>") => {
                    depth = depth.saturating_sub(1);
                    false
                }
                Token::Tag(tag) => tag_name(tag) == "img",
                Token::Word(_) => true,
                Token::Space(_) => false,
            };
            found.marked |= shown && depth > 0;
            found.unmarked |= shown && depth == 0;
        }

        found
    }
}

fn opens_a_mark(tag: &str, depth: usize) -> bool {
    let is_edit = tag.starts_with("<del") || tag.starts_with("<ins");

    is_edit && (depth > 0 || has_word_mark(tag))
}

/// Whether a fragment puts nothing in front of the reader. An image, a rule and a checkbox
/// draw with no text at all, so a fragment that holds one shows something.
pub(super) fn shows_nothing(html: &str) -> bool {
    visible(html).is_empty() && !VISUAL_TAGS.iter().any(|tag| html.contains(tag))
}

/// The elements that draw something with no text in them. `<input>` is the checkbox of a
/// task, the one form control `Markup::sanitized` lets through.
const VISUAL_TAGS: &[&str] = &["<img", "<hr", "<input"];

/// The words a fragment puts on screen, without the notes a fold leaves in its gaps.
pub(super) fn visible(html: &str) -> Vec<String> {
    let mut text = String::new();
    let mut in_tag = false;
    for c in without_fold_notes(html).chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => text.push(c),
            _ => {}
        }
    }

    text.split_whitespace().map(str::to_string).collect()
}

fn without_fold_notes(html: &str) -> String {
    let mut kept = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(note) = first_fold_note(rest) {
        kept.push_str(&rest[..note.start]);
        rest = &rest[note.end..];
    }
    kept.push_str(rest);

    kept
}

/// Where the first fold note sits, the `<li>` or `<tr>` that carries its class.
fn first_fold_note(html: &str) -> Option<Range<usize>> {
    ["li", "tr"]
        .iter()
        .filter_map(|tag| {
            let start = html.find(&format!("<{tag} class=\"{FOLD_NOTE_CLASS}\""))?;
            let close = format!("</{tag}>");
            let end = start + html[start..].find(&close)? + close.len();

            Some(start..end)
        })
        .min_by_key(|note| note.start)
}
