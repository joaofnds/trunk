//! What a highlighter has to read before it starts partway down a file.
//!
//! A line's colours depend on what it is inside of, a class body or a block comment, and the
//! lines that opened those can be anywhere above. Reading only them puts the highlighter in the
//! state a parse from the top would leave it in, for a few lines' work.

use std::ops::Range;

use crate::syntax::Extension;

/// Files that begin as markup and hold another language only after the tag that opens it.
const MARKUP_FIRST: [&str; 7] = ["astro", "htm", "html", "php", "svelte", "vue", "xhtml"];

/// The strings and comments that run over several lines, as the text that starts one and the
/// text that ends it. One list serves every language, because a file that uses a marker for
/// something else mostly writes it in pairs.
const BLOCKS: [(&str, &str); 5] = [
    ("/*", "*/"),
    ("`", "`"),
    (r#"""""#, r#"""""#),
    ("'''", "'''"),
    ("<!--", "-->"),
];

/// One side's lines, read down to the last window's start for where each string and comment
/// that spans lines begins.
pub(super) struct Source<'lines, 'text> {
    lines: &'lines [&'text str],
    ext: Extension<'lines>,
    /// For each line that starts inside a string or comment, the line that opened it.
    opened_at: Vec<Option<usize>>,
}

impl<'lines, 'text> Source<'lines, 'text> {
    pub(super) fn new(
        lines: &'lines [&'text str],
        ext: Extension<'lines>,
        last_start: usize,
    ) -> Self {
        let read = lines.len().min(last_start + 1);
        Self {
            lines,
            ext,
            opened_at: block_openings(&lines[..read]),
        }
    }

    /// The lines above `start`, the index a window starts at, that opened what it is inside of,
    /// outermost first.
    pub(super) fn openings_of(&self, start: usize) -> Vec<&'text str> {
        let tag = self.language_tag(start);
        let mut openings = self.lines[tag.clone()].to_vec();

        let block = self
            .opened_at
            .get(start)
            .copied()
            .flatten()
            .filter(|&line| line >= tag.end);
        openings.extend(self.enclosing(tag.end..block.unwrap_or(start)));
        openings.extend(block.map(|line| self.lines[line]));
        openings
    }

    /// The tag that opened the language `start` is in. It is empty when that is markup, or when
    /// the file never embeds another language, and ends where the language begins.
    fn language_tag(&self, start: usize) -> Range<usize> {
        if !self.ext.is_one_of(&MARKUP_FIRST) {
            return 0..0;
        }

        let opens = |line: &str| starts_with_any(line, &["<script", "<style", "<?php"]);
        let closes = |line: &str| starts_with_any(line, &["</script", "</style", "?>"]);
        let above = &self.lines[..start];
        let Some(tag) = above.iter().rposition(|line| opens(line) || closes(line)) else {
            return 0..0;
        };
        if closes(above[tag]) {
            return tag + 1..tag + 1;
        }

        let length = above[tag..]
            .iter()
            .position(|line| line.contains('>') || line.starts_with("<?php"))
            .map_or(1, |last| last + 1);
        tag..tag + length
    }

    /// The lines `above` that the line after them is nested in, by indentation. A line that closes
    /// one part of a construct and opens the next, `} else {` or the `): Result {` that ends a
    /// parameter list, brings the line its construct began on. So does a closing tag.
    fn enclosing(&self, above: Range<usize>) -> Vec<&'text str> {
        let Some(first) = self.lines[above.end..].iter().find(|line| !is_blank(line)) else {
            return Vec::new();
        };
        let mut indent = indent_of(first);
        let mut continues = is_continuation(first);

        let mut enclosing = Vec::new();
        for index in above.rev() {
            if indent == 0 && !continues {
                break;
            }

            let line = self.lines[index];
            if is_blank(line) || self.opened_at[index].is_some() {
                continue;
            }

            let outer = indent_of(line) < indent;
            let begins = continues && indent_of(line) == indent && !is_continuation(line);
            if outer || begins {
                enclosing.push(line);
                indent = indent_of(line);
                continues = is_continuation(line);
            }
        }
        enclosing.reverse();
        enclosing
    }
}

fn starts_with_any(line: &str, prefixes: &[&str]) -> bool {
    let line = line.trim_start();
    prefixes.iter().any(|prefix| line.starts_with(prefix))
}

fn is_blank(line: &str) -> bool {
    line.trim_start().is_empty()
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn is_continuation(line: &str) -> bool {
    starts_with_any(line, &[")", "]", "}", ">", "/>", "</"])
}

/// For each line that starts inside one of [`BLOCKS`], the line that opened it.
fn block_openings(lines: &[&str]) -> Vec<Option<usize>> {
    let mut open: Option<(&str, usize)> = None;
    let mut openings = Vec::with_capacity(lines.len());
    for (index, line) in lines.iter().enumerate() {
        openings.push(open.map(|(_, opened_at)| opened_at));

        let mut rest = line.as_bytes();
        while let Some(at) = rest.iter().position(|&byte| MARKS[usize::from(byte)]) {
            rest = &rest[at..];
            let skipped = if rest[0] == b'\\' {
                2
            } else if let Some((end, _)) = open {
                if rest.starts_with(end.as_bytes()) {
                    open = None;
                    end.len()
                } else {
                    1
                }
            } else if let Some((start, end)) = BLOCKS
                .iter()
                .find(|(start, _)| rest.starts_with(start.as_bytes()))
            {
                open = Some((end, index));
                start.len()
            } else if rest.starts_with(b"//") {
                break;
            } else {
                quoted_length(rest).unwrap_or(1)
            };
            rest = rest.get(skipped..).unwrap_or_default();
        }
    }
    openings
}

/// The bytes [`block_openings`] stops at: the first of every marker, a quote, and a backslash.
static MARKS: [bool; 256] = {
    let mut marks = [false; 256];
    let bytes = b"/*`\"'<-\\";
    let mut index = 0;
    while index < bytes.len() {
        marks[bytes[index] as usize] = true;
        index += 1;
    }
    marks
};

/// The length of the quoted text `rest` starts with, or nothing when it starts with none or
/// the quote does not close on its line.
fn quoted_length(rest: &[u8]) -> Option<usize> {
    let quote = *rest
        .first()
        .filter(|&&byte| byte == b'"' || byte == b'\'')?;
    let mut index = 1;
    while index < rest.len() {
        match rest[index] {
            b'\\' => index += 2,
            byte if byte == quote => return Some(index + 1),
            _ => index += 1,
        }
    }
    None
}
