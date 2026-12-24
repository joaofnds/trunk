//! The header of a patch, as git writes it.

use super::Direction;
use git2::{Delta, DiffDelta, FileMode, Oid};

/// The header a hunk's patch must carry.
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
pub(super) struct PatchHeader {
    before: Side,
    after: Side,
    change: FileChange,
}

struct Side {
    path: Vec<u8>,
    id: Oid,
    mode: FileMode,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FileChange {
    Created,
    Deleted,
    Renamed,
    Edited,
}

impl PatchHeader {
    /// `leaves_no_lines` is whether the patched file ends empty, without which a
    /// file's deletion is only an edit.
    pub(super) fn of(
        delta: &DiffDelta<'_>,
        file_path: &[u8],
        direction: Direction,
        leaves_no_lines: bool,
    ) -> Self {
        let side = |file: git2::DiffFile<'_>| Side {
            path: file.path_bytes().unwrap_or(file_path).to_vec(),
            id: file.id(),
            mode: file.mode(),
        };
        let (old, new) = (side(delta.old_file()), side(delta.new_file()));
        let (before, after) = match direction {
            Direction::Apply => (old, new),
            Direction::Revert => (new, old),
        };

        let change = match (delta.status(), direction) {
            (Delta::Added | Delta::Untracked, Direction::Apply)
            | (Delta::Deleted, Direction::Revert) => FileChange::Created,
            (Delta::Added | Delta::Untracked, Direction::Revert)
            | (Delta::Deleted, Direction::Apply)
                if leaves_no_lines =>
            {
                FileChange::Deleted
            }
            (Delta::Renamed, _) => FileChange::Renamed,
            _ => FileChange::Edited,
        };

        Self {
            before,
            after,
            change,
        }
    }

    /// The header, newline-terminated.
    pub(super) fn text(&self) -> Vec<u8> {
        let old_side = Spelled::Before.path(&self.before.path);
        let new_side = Spelled::After.path(&self.after.path);
        let from = match self.change {
            FileChange::Created => b"/dev/null",
            _ => &old_side[..],
        };
        let to = match self.change {
            FileChange::Deleted => b"/dev/null",
            _ => &new_side[..],
        };

        [
            &[b"diff --git ", &old_side[..], b" ", &new_side[..], b"\n"].concat()[..],
            &self.extended_lines(),
            &[b"--- ", from, b"\n"].concat(),
            &[b"+++ ", to, b"\n"].concat(),
        ]
        .concat()
    }

    /// The lines between the first and the two paths, which say what happens to the
    /// file as a whole.
    fn extended_lines(&self) -> Vec<u8> {
        let (before, after) = (&self.before, &self.after);
        let (before_mode, after_mode) = (u32::from(before.mode), u32::from(after.mode));
        let ids = format!("index {}..{}", before.id, after.id);

        match self.change {
            FileChange::Created => format!("new file mode {after_mode:o}\n{ids}\n").into_bytes(),
            FileChange::Deleted => {
                format!("deleted file mode {before_mode:o}\n{ids}\n").into_bytes()
            }
            FileChange::Edited => format!("{ids} {before_mode:o}\n").into_bytes(),
            FileChange::Renamed => [
                format!("similarity index {RENAME_SIMILARITY}%\nrename from ").as_bytes(),
                &Spelled::Bare.path(&before.path),
                b"\nrename to ",
                &Spelled::Bare.path(&after.path),
                format!("\n{ids} {before_mode:o}\n").as_bytes(),
            ]
            .concat(),
        }
    }
}

/// The similarity a rename's patch declares. libgit2 parses a rename only after a
/// similarity line, while its apply never reads the figure (`patch_parse.c` and
/// `apply.c`, libgit2 1.9.7), so any percentage does.
const RENAME_SIMILARITY: u8 = 100;

/// Where in a patch header a path stands, which decides what goes in front of it.
#[derive(Clone, Copy)]
enum Spelled {
    Before,
    After,
    Bare,
}

impl Spelled {
    const fn prefix(self) -> &'static [u8] {
        match self {
            Self::Before => b"a/",
            Self::After => b"b/",
            Self::Bare => b"",
        }
    }

    /// `path` as git quotes one in a patch header.
    ///
    /// libgit2 ends an unquoted path at whitespace, trims it at the end of a line, and
    /// decodes any path that starts with a quote, so a path holding whitespace, a quote,
    /// a backslash or a control byte goes in double quotes with its C escapes.
    fn path(self, path: &[u8]) -> Vec<u8> {
        let needs_quotes = path
            .iter()
            .any(|&byte| byte <= b' ' || byte == b'"' || byte == b'\\' || byte == 0x7f);
        if !needs_quotes {
            return [self.prefix(), path].concat();
        }

        let mut quoted = vec![b'"'];
        quoted.extend_from_slice(self.prefix());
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
}
