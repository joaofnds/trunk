//! The text of a patch that takes some lines of one hunk of a file's diff, as git writes
//! one, for libgit2 to apply to the index or the working tree.

use std::collections::HashSet;

use crate::error::TrunkError;

/// Which way a patch takes the lines it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// From the hunk's old side to its new side.
    Apply,
    /// Back from the hunk's new side to its old side.
    Revert,
}

/// Build a partial unified diff patch from selected line indices.
///
/// Applying (staging) builds a forward patch from the source diff.
///   - Selected `+` lines: kept as `+` (staged)
///   - Selected `-` lines: kept as `-` (staged)
///   - Unselected `+` lines: skipped (not staged)
///   - Unselected `-` lines: converted to context (not staged)
///
/// Reverting (unstaging or discarding) builds a reverse patch from a forward diff.
///   - Selected `+` lines: become `-` (undo the add)
///   - Selected `-` lines: become `+` (undo the delete)
///   - Unselected `+` lines: become context (keep the add)
///   - Unselected `-` lines: skipped (absent from the side the patch starts from)
///   - `old_start/new_start` are swapped (old=new side of original, new=old side)
///
/// # Errors
///
/// Returns the git error when the hunk or one of its lines will not load.
pub fn partial_patch_text(
    file_path: &[u8],
    patch: &git2::Patch<'_>,
    hunk_idx: usize,
    selected_indices: &[u32],
    direction: Direction,
) -> Result<Vec<u8>, TrunkError> {
    let reverse = direction == Direction::Revert;
    let (hunk, _) = patch.hunk(hunk_idx)?;
    let body = rewrite_hunk_lines(patch, hunk_idx, selected_indices, reverse)?;

    let old_start = if reverse {
        hunk.new_start()
    } else {
        hunk.old_start()
    };

    let new_start = body.lone_new_start(old_start);
    let HunkBody {
        lines,
        old_count,
        new_count,
    } = body;

    let mut text = patch_header(file_path, patch, reverse, new_count == 0);
    text.extend_from_slice(
        format!("@@ -{old_start},{old_count} +{new_start},{new_count} @@\n").as_bytes(),
    );
    text.extend(lines.concat());

    Ok(text)
}

/// One hunk's rewritten lines, with the line counts its header must declare.
struct HunkBody {
    lines: Vec<Vec<u8>>,
    old_count: u32,
    new_count: u32,
}

impl HunkBody {
    /// Where this hunk starts on its new side when it is a patch's only hunk.
    ///
    /// libgit2 places each hunk at its new-side start in the file as patched so far
    /// and does not search for it (probed, git2 0.21). The hunk's own new start
    /// counts every line the file's other hunks add or remove above it, which a
    /// one-hunk patch does not carry, so it is derived from the old side instead:
    /// the same lines precede the hunk on both sides. A side with no lines names the
    /// line before the hunk rather than its first, as git writes it.
    const fn lone_new_start(&self, old_start: u32) -> u32 {
        let preceding = if self.old_count == 0 {
            old_start
        } else {
            old_start.saturating_sub(1)
        };
        if self.new_count == 0 {
            preceding
        } else {
            preceding + 1
        }
    }
}

/// Whether libgit2 gave this origin to a no-newline-at-end-of-file marker.
///
/// It marks one side or the other (probed, git2 0.21): '>' the old side, '<' the
/// new side, '=' both. Which side it names does not matter here, because the
/// marker follows the line it annotates either way.
const fn is_no_newline_marker(origin: char) -> bool {
    matches!(origin, '<' | '>' | '=')
}

/// Rewrite one hunk's lines, keeping only what the selection stages.
///
/// Each line becomes an addition, a deletion, context, or nothing, per the origin
/// and selection table on `partial_patch_text`.
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn rewrite_hunk_lines(
    patch: &git2::Patch<'_>,
    hunk_idx: usize,
    selected_indices: &[u32],
    reverse: bool,
) -> Result<HunkBody, TrunkError> {
    let selected_set: HashSet<u32> = selected_indices.iter().copied().collect();
    let num_lines = patch.num_lines_in_hunk(hunk_idx)?;
    let is_selected =
        |line_idx: usize| selected_set.contains(&u32::try_from(line_idx).unwrap_or(u32::MAX));
    let origins = (0..num_lines)
        .map(|line_idx| patch.line_in_hunk(hunk_idx, line_idx).map(|l| l.origin()))
        .collect::<Result<Vec<char>, _>>()?;
    let stages_an_addition_after = |line_idx: usize| {
        (line_idx + 1..num_lines).any(|later| origins[later] == '+' && is_selected(later))
    };

    let mut body = HunkBody {
        lines: Vec::new(),
        old_count: 0,
        new_count: 0,
    };
    let mut run = ChangeRun::default();
    // The text of an unterminated old last line this patch terminates. The working
    // tree spells that line terminated as the first addition after it, and only
    // there: a later addition of the same text is a line of its own.
    let mut terminated: Option<Vec<u8>> = None;

    for line_idx in 0..num_lines {
        let line = patch.line_in_hunk(hunk_idx, line_idx)?;
        let origin = line.origin();
        let content = line.content();

        if is_no_newline_marker(origin) {
            continue;
        }

        // An unterminated old last line stays last only if nothing is staged
        // after it. A staged addition below it needs its newline, which the
        // working tree spells as the same text, terminated, among the additions.
        if origin == '-'
            && !reverse
            && !is_selected(line_idx)
            && !content.ends_with(b"\n")
            && stages_an_addition_after(line_idx)
        {
            let copy = [content, b"\n"].concat();
            run.deletions.push(patch_line(b'-', content));
            run.additions.push(patch_line(b'+', &copy));
            body.old_count += 1;
            body.new_count += 1;
            terminated = Some(copy);
            continue;
        }
        if origin == '+' && !reverse && terminated.take().is_some_and(|copy| copy == content) {
            continue;
        }

        let selected = is_selected(line_idx);

        match (origin, selected, reverse) {
            // A selected line is staged onto one side. Reversing swaps which one,
            // so an add undone reads as a delete and a delete undone as an add.
            ('+', true, false) | ('-', true, true) => {
                run.additions.push(patch_line(b'+', content));
                body.new_count += 1;
            }
            ('+', true, true) | ('-', true, false) => {
                run.deletions.push(patch_line(b'-', content));
                body.old_count += 1;
            }
            // Contributes nothing: an unselected add is not staged, and an
            // unselected delete is already absent from the reversed old side.
            ('+', false, false) | ('-', false, true) => {}
            // Everything else survives on both sides, so it becomes context.
            _ => {
                run.flush_into(&mut body.lines);
                body.lines.push(patch_line(b' ', content));
                body.old_count += 1;
                body.new_count += 1;
            }
        }
    }
    run.flush_into(&mut body.lines);

    Ok(body)
}

/// The changed lines between two pieces of context, held apart by side.
///
/// Reversing a patch turns each add into a delete and each delete into an add,
/// which leaves them interleaved in libgit2's original order. git writes a run's
/// deletions before its additions, and libgit2's own parser only accepts an
/// end-of-file marker on the last line of a side's run, so a patch built in the
/// interleaved order is rejected outright (probed, git2 0.21).
#[derive(Default)]
struct ChangeRun {
    deletions: Vec<Vec<u8>>,
    additions: Vec<Vec<u8>>,
}

impl ChangeRun {
    fn flush_into(&mut self, lines: &mut Vec<Vec<u8>>) {
        lines.append(&mut self.deletions);
        lines.append(&mut self.additions);
    }
}

/// One line of a hunk's body, its byte content as the file holds it after `marker`.
///
/// A line libgit2 hands over without a newline is the file's last, and git spells
/// that as the marker on its own line straight after. The marker counts toward
/// neither side's line count.
fn patch_line(marker: u8, content: &[u8]) -> Vec<u8> {
    let mut line = vec![marker];
    line.extend_from_slice(content);
    if !content.ends_with(b"\n") {
        line.extend_from_slice(b"\n\\ No newline at end of file\n");
    }
    line
}

/// The header a hunk's patch must carry, as git writes it, newline-terminated.
///
/// libgit2 takes everything but the lines themselves from here: each side's path,
/// the mode the file ends with, and whether the patch creates or deletes it. What a
/// header leaves out, the apply loses, so a file without a mode comes out 100644 and
/// one never declared new or deleted is refused for its `/dev/null` side.
///
/// Each side names its own path. They differ for a rename, and reversing the patch
/// swaps which side is which. A rename also says so, because libgit2 only takes the
/// old path out of the index for a patch it parsed as one, and otherwise leaves both
/// files staged, so the old one would come back with the next commit.
///
/// The patch changes lines only: a file that exists on both sides keeps the mode it
/// has where the patch applies.
fn patch_header(
    file_path: &[u8],
    patch: &git2::Patch<'_>,
    reverse: bool,
    leaves_no_lines: bool,
) -> Vec<u8> {
    let delta = patch.delta();
    let status = delta.status();
    let is_new = matches!(status, git2::Delta::Added | git2::Delta::Untracked);
    let is_gone = status == git2::Delta::Deleted;

    let (before, after) = if reverse {
        (delta.new_file(), delta.old_file())
    } else {
        (delta.old_file(), delta.new_file())
    };
    let creates = if reverse { is_gone } else { is_new };
    let deletes = leaves_no_lines && if reverse { is_new } else { is_gone };

    let path_of = |file: &git2::DiffFile<'_>| file.path_bytes().unwrap_or(file_path).to_vec();
    let (before_path, after_path) = (path_of(&before), path_of(&after));
    let old_side = header_path(b"a/", &before_path);
    let new_side = header_path(b"b/", &after_path);

    let mut header = [b"diff --git ", &old_side[..], b" ", &new_side[..], b"\n"].concat();
    if creates {
        header.extend(format!("new file mode {:o}\n", u32::from(after.mode())).into_bytes());
    } else if deletes {
        header.extend(format!("deleted file mode {:o}\n", u32::from(before.mode())).into_bytes());
    }
    if status == git2::Delta::Renamed {
        header.extend(format!("similarity index {RENAME_SIMILARITY}%\n").into_bytes());
        header.extend([b"rename from ", &header_path(b"", &before_path)[..], b"\n"].concat());
        header.extend([b"rename to ", &header_path(b"", &after_path)[..], b"\n"].concat());
    }
    header.extend(format!("index {}..{}", before.id(), after.id()).into_bytes());
    if !creates && !deletes {
        header.extend(format!(" {:o}", u32::from(before.mode())).into_bytes());
    }
    header.push(b'\n');
    header.extend(if creates {
        b"--- /dev/null".to_vec()
    } else {
        [b"--- ", &old_side[..]].concat()
    });
    header.push(b'\n');
    header.extend(if deletes {
        b"+++ /dev/null".to_vec()
    } else {
        [b"+++ ", &new_side[..]].concat()
    });
    header.push(b'\n');

    header
}

/// A path as a patch header spells it, after `prefix`, quoted as git quotes one.
///
/// libgit2 ends an unquoted path at whitespace, trims it at the end of a line, and
/// decodes any path that starts with a quote, so a path holding whitespace, a quote,
/// a backslash or a control byte goes in double quotes with its C escapes.
fn header_path(prefix: &[u8], path: &[u8]) -> Vec<u8> {
    let needs_quotes = path
        .iter()
        .any(|&byte| byte <= b' ' || byte == b'"' || byte == b'\\' || byte == 0x7f);
    if !needs_quotes {
        return [prefix, path].concat();
    }

    let mut quoted = vec![b'"'];
    quoted.extend_from_slice(prefix);
    for &byte in path {
        match byte {
            b'"' | b'\\' => quoted.extend([b'\\', byte]),
            _ if byte < b' ' || byte == 0x7f => {
                quoted.extend(format!("\\{byte:03o}").into_bytes());
            }
            _ => quoted.push(byte),
        }
    }
    quoted.push(b'"');

    quoted
}

/// The similarity a rename's patch declares. libgit2 parses a rename only after a
/// similarity line, while its apply never reads the figure (`patch_parse.c` and
/// `apply.c`, libgit2 1.9.7), so any percentage does.
const RENAME_SIMILARITY: u8 = 100;
