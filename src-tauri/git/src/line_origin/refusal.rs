use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, TS)]
#[ts(rename = "OriginRefusal")]
#[serde(rename_all = "camelCase")]
pub enum Refusal {
    Binary,
    Submodule,
    Symlink,
    PathNotUtf8,
    TooLarge,
    Conflicted,
    /// libgit2 does not run a `filter=` driver, Git LFS among them.
    FilterDriver,
    /// libgit2 does not decode a `working-tree-encoding`.
    WorkingTreeEncoding,
    /// libgit2 collapses only the first `$Id` in a file, through the next `$` on any
    /// line, and skips a file it guesses is binary. Git collapses every `$Id: … $` that
    /// closes on its own line.
    IdentCleanedDifferently,
    /// A working-tree file whose checkout form holds another count of lines than the
    /// form Git stores, so a line of one is not the same line of the other.
    CheckoutLinesDiffer,
}

/// A working-tree file of 64 MiB with 1.95 million lines walked in about 0.8 s and peaked
/// near 600 MB.
pub(crate) const MAX_TEXT_BYTES: u64 = 64 * 1024 * 1024;

/// A file of 2 million short lines walks in about 140 MB, where 64 MiB of two-byte lines
/// would take over 2 GB.
pub(crate) const MAX_LINES: u32 = 2_000_000;
