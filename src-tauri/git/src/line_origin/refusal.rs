use ts_rs::TS;

/// Why a shown file's lines have no origin Trunk can name, said instead of a guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, TS)]
#[ts(rename = "OriginRefusal")]
#[serde(rename_all = "camelCase")]
pub enum Refusal {
    /// Binary by the rule the diff views follow: libgit2's content check, or the
    /// `binary` and `-diff` attributes, with a set `diff` forcing text.
    Binary,
    /// A submodule, whose side is a commit and has no lines.
    Submodule,
    /// A symbolic link, whose own side has no lines. A view that follows the link
    /// asks for the target's path instead.
    Symlink,
    /// The shown path, or the path of a version below, is not UTF-8, which the
    /// line origin's paths cannot carry.
    PathNotUtf8,
    /// A version over [`MAX_TEXT_BYTES`] or [`MAX_LINES`].
    TooLarge,
    /// A conflicted path, whose lines only the merge editor draws.
    Conflicted,
    /// A working-tree file with a `filter=` driver, Git LFS among them, which
    /// libgit2 does not run.
    FilterDriver,
    /// A working-tree file with a `working-tree-encoding`, which libgit2 does not
    /// decode.
    WorkingTreeEncoding,
    /// An `ident` working-tree file libgit2 cleans differently from git. libgit2
    /// collapses only the first `$Id` in a file, through the next `$` on any line,
    /// and skips a file it guesses is binary. git collapses every `$Id: … $` that
    /// closes on its own line.
    IdentCleanedDifferently,
    /// A working-tree file whose checkout form holds another count of lines than the
    /// form Git stores, so a line of one is not the same line of the other.
    CheckoutLinesDiffer,
}

/// The largest version the line origin reads, 64 MiB.
///
/// A working-tree file that size with 1.95 million lines walked in about 0.8 s and peaked near 600 MB, the
/// measuring test's own copies of the text included.
pub(crate) const MAX_TEXT_BYTES: u64 = 64 * 1024 * 1024;

/// The most lines a version the line origin walks may have. A working-tree file of
/// 2 million short lines walks through its two diffs in about 140 MB, where 64 MiB of
/// two-byte lines would take over 2 GB.
pub(crate) const MAX_LINES: u32 = 2_000_000;
