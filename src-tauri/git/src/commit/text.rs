use std::borrow::Cow;

use encoding_rs::{Encoding, UTF_8};
use git2::Commit;

/// `stored`, some of the commit's own bytes, as text. Git writes a commit in the encoding
/// its header names, and in UTF-8 where it names none.
pub(super) fn decoded<'text>(commit: &Commit<'_>, stored: &'text [u8]) -> Cow<'text, str> {
    let named = commit
        .message_encoding()
        .ok()
        .flatten()
        .and_then(|name| Encoding::for_label_no_replacement(name.as_bytes()));

    named.unwrap_or(UTF_8).decode_without_bom_handling(stored).0
}

/// A message's first paragraph, on one line as `git log --format=%s` shows it.
pub(super) fn summary_of(message: &str) -> String {
    let mut summary = String::new();
    for line in first_paragraph(message) {
        if !summary.is_empty() {
            summary.push(' ');
        }
        summary.push_str(line.trim());
    }

    summary
}

/// What a message says under its first paragraph.
pub(super) fn body_of(message: &str) -> Option<&str> {
    let above: usize = leading_blank_lines(message)
        .chain(first_paragraph(message))
        .map(str::len)
        .sum();
    let body = message[above..].trim();

    (!body.is_empty()).then_some(body)
}

fn leading_blank_lines(message: &str) -> impl Iterator<Item = &str> {
    message
        .split_inclusive('\n')
        .take_while(|line| line.trim().is_empty())
}

fn first_paragraph(message: &str) -> impl Iterator<Item = &str> {
    message
        .split_inclusive('\n')
        .skip_while(|line| line.trim().is_empty())
        .take_while(|line| !line.trim().is_empty())
}
