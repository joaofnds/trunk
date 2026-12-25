//! Mending the excerpts older builds stored with a blank line after every line.

use crate::anchor::Anchor;

/// Every line of a diff excerpt carries a `+`, `-` or space prefix, so an empty
/// one belongs to no diff. Captures before 2026-10-06 kept libgit2's newline on
/// each line and joined them with another, which left one after every line;
/// dropping them here mends those rows for every reader without a migration.
pub(super) fn drop_empty_lines(excerpt: String) -> String {
    excerpt
        .split('\n')
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The full-file form of the same mend. An empty line here can be the file's
/// own, so the doubled shape is told apart by the range: undoubling is kept
/// only when it, and not the excerpt as stored, covers exactly the anchored
/// lines. Each code line of a doubled capture is followed by an empty one,
/// while a skipped-lines marker never carried a newline of its own.
pub(super) fn undouble_full_file(excerpt: String, anchor: &Anchor) -> String {
    let lines: Vec<&str> = excerpt.split('\n').collect();
    let Some(anchored) =
        (u64::from(anchor.lines.end_line) + 1).checked_sub(u64::from(anchor.lines.start_line))
    else {
        return excerpt;
    };

    if lines_covered(&lines) == anchored {
        return excerpt;
    }

    let mut undoubled = Vec::with_capacity(lines.len() / 2);
    let mut rest = lines.as_slice();
    while let Some((&line, after)) = rest.split_first() {
        undoubled.push(line);
        rest = match after.split_first() {
            _ if gap_length(line).is_some() => after,
            Some((&"", after_newline)) => after_newline,
            _ => return excerpt,
        };
    }

    if lines_covered(&undoubled) == anchored {
        undoubled.join("\n")
    } else {
        excerpt
    }
}

/// How many lines of the file an excerpt stands for.
fn lines_covered(lines: &[&str]) -> u64 {
    lines
        .iter()
        .map(|line| u64::from(gap_length(line).unwrap_or(1)))
        .sum()
}

/// The lines a full-file excerpt's skipped-lines marker stands for, in the form
/// `full-file-anchor.ts` writes it, or `None` for a line of code.
fn gap_length(line: &str) -> Option<u32> {
    line.strip_prefix("… ")?
        .strip_suffix(" lines unchanged …")?
        .parse()
        .ok()
}
