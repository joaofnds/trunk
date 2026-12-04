//! One hunk of a file's diff as the text of a patch that applies that hunk alone, as the
//! GUI's `build_partial_patch_text` writes it for a whole hunk.
//!
//! See `src-tauri/src/commands/staging.rs` in the trunk repository at 259699f.

use git2::{Delta, DiffFile, Patch};

use crate::detail::RepoPath;

/// Which way a patch takes a hunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// From the hunk's old side to its new side.
    Apply,
    /// Back from the hunk's new side to its old side.
    Revert,
}

/// The text of a patch that takes hunk `hunk_index` of `patch`, the patch of the file at
/// `file_path`, alone in `direction`.
///
/// # Errors
///
/// Returns the git error when the hunk or one of its lines will not load.
pub fn hunk_patch(
    file_path: &RepoPath,
    patch: &Patch<'_>,
    hunk_index: usize,
    direction: Direction,
) -> Result<Vec<u8>, git2::Error> {
    let (hunk, line_count) = patch.hunk(hunk_index)?;
    let mut body = HunkBody::default();
    for line_index in 0..line_count {
        let line = patch.line_in_hunk(hunk_index, line_index)?;
        match (line.origin(), direction) {
            ('+', Direction::Apply) | ('-', Direction::Revert) => body.add(line.content()),
            ('-', Direction::Apply) | ('+', Direction::Revert) => body.delete(line.content()),
            ('<' | '>' | '=', _) => {}
            _ => body.keep(line.content()),
        }
    }
    body.end_run();

    let old_start = match direction {
        Direction::Apply => hunk.old_start(),
        Direction::Revert => hunk.new_start(),
    };
    let new_start = body.lone_new_start(old_start);
    let mut text = header(file_path, patch, direction);
    text.extend(
        format!(
            "@@ -{old_start},{} +{new_start},{} @@\n",
            body.old_count, body.new_count
        )
        .into_bytes(),
    );
    text.extend(body.lines);

    Ok(text)
}

/// A hunk's lines as a patch spells them, with the line count of each side.
#[derive(Default)]
struct HunkBody {
    lines: Vec<u8>,
    /// The deletions and additions since the last line both sides keep, held apart, as
    /// git writes a run's deletions before its additions and libgit2 reads an end of file
    /// only on the last line of a side's run. Reverting a hunk swaps its sides, which would
    /// otherwise leave the additions first.
    deletions: Vec<u8>,
    additions: Vec<u8>,
    old_count: u32,
    new_count: u32,
}

impl HunkBody {
    /// Where the hunk starts on its new side in a patch that holds it alone. libgit2
    /// applies a hunk at its new start without searching for it, and the hunk's own new
    /// start counts what the file's other hunks add or remove above it, so it is derived
    /// from the old side, as the same lines precede the hunk on both. A side with no lines
    /// names the line before the hunk, as git writes it.
    const fn lone_new_start(&self, old_start: u32) -> u32 {
        let preceding = if self.old_count == 0 {
            old_start
        } else {
            old_start - 1
        };

        if self.new_count == 0 {
            preceding
        } else {
            preceding + 1
        }
    }

    fn add(&mut self, content: &[u8]) {
        self.additions.extend(patch_line(b'+', content));
        self.new_count += 1;
    }

    fn delete(&mut self, content: &[u8]) {
        self.deletions.extend(patch_line(b'-', content));
        self.old_count += 1;
    }

    fn keep(&mut self, content: &[u8]) {
        self.end_run();
        self.lines.extend(patch_line(b' ', content));
        self.old_count += 1;
        self.new_count += 1;
    }

    fn end_run(&mut self) {
        self.lines.append(&mut self.deletions);
        self.lines.append(&mut self.additions);
    }
}

/// One line of a hunk, its bytes as the file holds them after `marker`. A line without
/// a newline is the last of its side, which git spells as the marker on its own line
/// after it.
fn patch_line(marker: u8, content: &[u8]) -> Vec<u8> {
    let mut line = [&[marker], content].concat();
    if !content.ends_with(b"\n") {
        line.extend_from_slice(b"\n\\ No newline at end of file\n");
    }

    line
}

/// The lines naming the file each side of the patch holds, and saying whether the patch
/// creates, deletes or moves it. A rename says so, as libgit2 takes the old path out of
/// the index only for a patch it parsed as one. The patch changes lines only, so a file
/// it edits keeps the mode it has where the patch lands, which libgit2 would otherwise
/// write as 100644.
fn header(file_path: &RepoPath, patch: &Patch<'_>, direction: Direction) -> Vec<u8> {
    let delta = patch.delta();
    let effect = Effect::of(delta.status(), direction);
    let (before, after) = match direction {
        Direction::Apply => (delta.old_file(), delta.new_file()),
        Direction::Revert => (delta.new_file(), delta.old_file()),
    };
    let path_of = |file: &DiffFile<'_>| file.path_bytes().unwrap_or(file_path.as_bytes()).to_vec();
    let (before_path, after_path) = (path_of(&before), path_of(&after));
    let old_side = header_path(b"a/", &before_path);
    let new_side = header_path(b"b/", &after_path);

    let mut header = [b"diff --git ", &old_side[..], b" ", &new_side[..], b"\n"].concat();
    match effect {
        Effect::Creates => header.extend(file_mode_line("new", &after)),
        Effect::Deletes => header.extend(file_mode_line("deleted", &before)),
        Effect::Edits => {}
    }
    if delta.status() == Delta::Renamed {
        header.extend(format!("similarity index {RENAME_SIMILARITY}%\n").into_bytes());
        header.extend([b"rename from ", &header_path(b"", &before_path)[..], b"\n"].concat());
        header.extend([b"rename to ", &header_path(b"", &after_path)[..], b"\n"].concat());
    }
    header.extend(format!("index {}..{}", before.id(), after.id()).into_bytes());
    if effect == Effect::Edits {
        header.extend(format!(" {:o}", u32::from(before.mode())).into_bytes());
    }
    header.push(b'\n');

    let (old_name, new_name) = match effect {
        Effect::Creates => (NO_FILE.to_vec(), new_side),
        Effect::Deletes => (old_side, NO_FILE.to_vec()),
        Effect::Edits => (old_side, new_side),
    };
    header.extend([b"--- ", &old_name[..], b"\n+++ ", &new_name[..], b"\n"].concat());

    header
}

/// What a patch does to its file as a whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Effect {
    Creates,
    Deletes,
    Edits,
}

impl Effect {
    /// What a patch taking a whole hunk in `direction` does to a file whose change has
    /// `status`. A file on one side only has a single hunk, every line of it.
    const fn of(status: Delta, direction: Direction) -> Self {
        match (status, direction) {
            (Delta::Untracked, Direction::Apply) | (Delta::Deleted, Direction::Revert) => {
                Self::Creates
            }
            (Delta::Deleted, Direction::Apply) | (Delta::Added, Direction::Revert) => Self::Deletes,
            _ => Self::Edits,
        }
    }
}

/// The side of a patch where the file does not exist.
const NO_FILE: &[u8] = b"/dev/null";

/// The line declaring the mode `file` is created with or deleted from, as
/// "new file mode 100644".
fn file_mode_line(kind: &str, file: &DiffFile<'_>) -> Vec<u8> {
    format!("{kind} file mode {:o}\n", u32::from(file.mode())).into_bytes()
}

/// A path as a patch header spells it after `prefix`, in double quotes with its C
/// escapes. libgit2 ends an unquoted path at whitespace and decodes any path that starts
/// with a quote, and reads a quoted path whatever it holds, so every path goes in quotes.
fn header_path(prefix: &[u8], path: &[u8]) -> Vec<u8> {
    let mut quoted = vec![b'"'];
    quoted.extend_from_slice(prefix);
    for &byte in path {
        match byte {
            b'"' | b'\\' => quoted.extend([b'\\', byte]),
            _ if byte < b' ' || byte == 0x7f => quoted.extend(format!("\\{byte:03o}").into_bytes()),
            _ => quoted.push(byte),
        }
    }
    quoted.push(b'"');

    quoted
}

/// The similarity a rename's patch declares. libgit2 parses a rename only after a
/// similarity line, while its apply never reads the figure (`patch_parse.c` and `apply.c`,
/// libgit2 1.9.7), so any percentage does.
const RENAME_SIMILARITY: u8 = 100;
