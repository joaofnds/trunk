use super::tokens::tag_name;
use crate::markup::{FOLD_NOTE_CLASS, MD_TINT_CLASSES, MD_WORD_CLASSES};

/// Whether a shipped fragment actually carries a leaf tint.
pub(super) fn tinted(html: &str) -> bool {
    MD_TINT_CLASSES
        .iter()
        .any(|c| html.contains(&format!("class=\"{c}\"")))
}

/// Whether a shipped fragment actually carries a word mark. Keyed on the whole
/// opening tag the emission writes, never the bare class name: a document is
/// free to contain `md-word-delete` as prose.
pub(super) fn has_word_mark(html: &str) -> bool {
    MD_WORD_CLASSES
        .iter()
        .any(|c| html.contains(&format!("class=\"{c}\">")))
}

/// Stands for an image in the scan below. An `<img>` is content the reader
/// sees, so a mark wrapping one points at something even with no text inside
/// it, and a fragment whose only content is one is not blank.
const IMAGE_TOKEN: &str = " \u{fffc} ";

/// A fragment's visible content, split into what a word mark wraps and what it
/// does not, counted in words with each image as one. An author's own `<del>`
/// may sit inside a mark run, so the scan counts `del`/`ins` nesting rather
/// than stopping at the first close.
fn words_in_and_out_of_marks(html: &str) -> (Vec<String>, Vec<String>) {
    let (mut inside, mut outside) = (String::new(), String::new());
    let mut depth = 0usize;
    let mut rest = html;

    while let Some(open) = rest.find('<') {
        if depth > 0 {
            inside.push_str(&rest[..open]);
        } else {
            outside.push_str(&rest[..open]);
        }
        rest = &rest[open..];
        let Some(close) = rest.find('>') else {
            break;
        };
        let tag = &rest[..=close];
        rest = &rest[close + 1..];

        let name = tag_name(tag);
        if name == "img" {
            if depth > 0 {
                inside.push_str(IMAGE_TOKEN);
            } else {
                outside.push_str(IMAGE_TOKEN);
            }
            continue;
        }
        if !matches!(name.as_str(), "del" | "ins") {
            continue;
        }
        if tag.starts_with("</") {
            depth = depth.saturating_sub(1);
        } else if depth > 0 || MD_WORD_CLASSES.iter().any(|c| tag.contains(c)) {
            depth += 1;
        }
    }
    if depth > 0 {
        inside.push_str(rest);
    } else {
        outside.push_str(rest);
    }

    (words_of(&inside), words_of(&outside))
}

fn words_of(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_string).collect()
}

/// Whether a marked pair shows the reader what changed, asked of the shipped
/// fragments rather than of the merge's report. Both halves have been observed
/// failing. A mark can wrap content the sanitizer removed, a raw-HTML
/// placeholder among them, and then paint nothing at all. And a mark can
/// swallow the whole block, which is what a heading whose level changed does:
/// its `<h2>` tags pair as a changed run and the strike-through runs over every
/// word. Either way the plain renders and the block wash say more, so the pair
/// goes back.
pub(super) fn marks_point_at_words(before: &str, after: &str) -> bool {
    let (before_marked, before_plain) = words_in_and_out_of_marks(before);
    let (after_marked, after_plain) = words_in_and_out_of_marks(after);

    let marks_a_word = !before_marked.is_empty() || !after_marked.is_empty();
    let leaves_text_to_read_it_against = !before_plain.is_empty() && !after_plain.is_empty();

    marks_a_word && leaves_text_to_read_it_against
}

/// Whether a rendered fragment puts nothing at all in front of the reader.
///
/// The rendered view's recurring question, asked at every point where a block
/// could reach the screen blank: the oracle's two arms, the identical-render
/// claim, the fold, and the source fallback in `extract_blocks`.
///
/// Text is not the only thing a reader sees. An image, a horizontal rule and a
/// checkbox render from their markup alone and carry no text at all, so a
/// fragment holding one is showing something even when `visible` comes back
/// empty.
pub(super) fn shows_nothing(html: &str) -> bool {
    visible(html).is_empty() && !holds_visual_content(html)
}

/// The void elements that draw something on their own, with no text between
/// tags. `<input>` is here for a task-list checkbox, the one form control
/// `Markup::sanitized` allows through.
const VISUAL_TAGS: &[&str] = &["<img", "<hr", "<input"];

/// Whether a fragment renders an element the reader can see without text.
fn holds_visual_content(html: &str) -> bool {
    VISUAL_TAGS.iter().any(|tag| html.contains(tag))
}

/// The words a fragment puts on screen: tags stripped, whitespace runs
/// collapsed the way HTML collapses them when it displays them. This is the
/// reader's view of a fragment, and every check about what the reader can see
/// is expressed over it.
pub(super) fn visible(html: &str) -> Vec<String> {
    let html = strip_fold_notes(html);
    let mut text = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => text.push(c),
            _ => {}
        }
    }
    text.split_whitespace().map(str::to_string).collect()
}

/// Remove every `drop_leaves` gap-note element (a `<li>` or a `<tr>` tagged
/// `FOLD_NOTE_CLASS`) whole, so its own text never counts as content a reader
/// can read — `visible()`'s only caller that sees such a note is a check over
/// `hunk_*_html`, and every one of them means "does this fragment show real
/// content", never "is this fragment nonempty".
fn strip_fold_notes(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    loop {
        let Some((tag, start)) = ["li", "tr"]
            .iter()
            .filter_map(|tag| {
                rest.find(&format!("<{tag} class=\"{FOLD_NOTE_CLASS}\""))
                    .map(|i| (*tag, i))
            })
            .min_by_key(|&(_, i)| i)
        else {
            out.push_str(rest);
            return out;
        };
        out.push_str(&rest[..start]);
        let close = format!("</{tag}>");
        let Some(end) = rest[start..].find(&close) else {
            out.push_str(&rest[start..]);
            return out;
        };
        rest = &rest[start + end + close.len()..];
    }
}
