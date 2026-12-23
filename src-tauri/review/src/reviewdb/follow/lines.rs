//! Carrying a thread's lines from one commit to another.

use crate::reviewdb::anchor;
use crate::types::Side;
use git2::{Commit, Repository, Tree};
use std::path::Path;
use trunk_git::error::TrunkError;

/// The first and last line of a range, both in it, numbered from one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LineRange {
    pub(super) start: u32,
    pub(super) end: u32,
}

/// Where a diff thread sits within one commit.
#[derive(Clone)]
pub(super) struct Lines {
    pub(super) file_path: String,
    pub(super) side: Side,
    pub(super) whole_file: bool,
    pub(super) range: LineRange,
}

impl Lines {
    /// A thread on a commit as a whole has none.
    pub(super) fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<Option<Self>> {
        let kind: String = row.get("anchor_kind")?;
        if kind != anchor::DIFF {
            return Ok(None);
        }

        Ok(Some(Self {
            file_path: row.get("file_path")?,
            side: row.get("side")?,
            whole_file: row.get("whole_file")?,
            range: LineRange {
                start: row.get("start_line")?,
                end: row.get("end_line")?,
            },
        }))
    }
}

/// Where lines land in another commit, and whether any of them changed there.
pub(super) struct Landed {
    pub(super) range: LineRange,
    pub(super) changed: bool,
}

/// Carry `lines` from `basis` to `replacement`.
pub(super) fn carry(
    repo: &Repository,
    basis: &Commit<'_>,
    replacement: &Commit<'_>,
    lines: &Lines,
) -> Result<Landed, TrunkError> {
    let before = side_tree(basis, &lines.side)?;
    let after = side_tree(replacement, &lines.side)?;
    let path = Path::new(&lines.file_path);

    let Some(after_blob) = blob_at(repo, after.as_ref(), path)? else {
        return Ok(Landed {
            range: lines.range,
            changed: true,
        });
    };

    if lines.whole_file {
        let before_blob = blob_at(repo, before.as_ref(), path)?.map(|blob| blob.id());

        return Ok(Landed {
            range: lines.range,
            changed: before_blob != Some(after_blob.id()),
        });
    }

    let hunks = hunks(repo, before.as_ref(), after.as_ref(), &lines.file_path)?;

    Ok(Landed {
        range: map_range(&hunks, lines.range, line_count(after_blob.content())),
        changed: hunks.iter().any(|hunk| overlaps(hunk, lines.range)),
    })
}

/// The tree a thread's side reads: the commit's own, or its first parent's.
fn side_tree<'r>(commit: &Commit<'r>, side: &Side) -> Result<Option<Tree<'r>>, TrunkError> {
    match side {
        Side::New => Ok(Some(commit.tree()?)),
        Side::Old => first_parent_tree(commit),
    }
}

pub(super) fn first_parent_tree<'r>(commit: &Commit<'r>) -> Result<Option<Tree<'r>>, TrunkError> {
    if commit.parent_count() == 0 {
        return Ok(None);
    }

    Ok(Some(commit.parent(0)?.tree()?))
}

/// The file at `path` in `tree`, or none where the tree holds no file there,
/// including a submodule, whose commit the repository need not hold.
fn blob_at<'r>(
    repo: &'r Repository,
    tree: Option<&Tree<'r>>,
    path: &Path,
) -> Result<Option<git2::Blob<'r>>, TrunkError> {
    let Some(tree) = tree else {
        return Ok(None);
    };

    match tree.get_path(path) {
        Ok(entry) if entry.kind() == Some(git2::ObjectType::Blob) => {
            Ok(Some(repo.find_blob(entry.id())?))
        }
        Ok(_) => Ok(None),
        Err(absent) if absent.code() == git2::ErrorCode::NotFound => Ok(None),
        Err(unreadable) => Err(unreadable.into()),
    }
}

/// A diff hunk with no context, in the 1-based numbering libgit2 reports.
struct Hunk {
    old_start: u32,
    old_lines: u32,
    new_start: u32,
    new_lines: u32,
}

fn hunks(
    repo: &Repository,
    before: Option<&Tree<'_>>,
    after: Option<&Tree<'_>>,
    file_path: &str,
) -> Result<Vec<Hunk>, TrunkError> {
    let mut options = git2::DiffOptions::new();
    options
        .pathspec(file_path)
        .disable_pathspec_match(true)
        .context_lines(0);
    let diff = repo.diff_tree_to_tree(before, after, Some(&mut options))?;
    let mut hunks = Vec::new();

    for index in 0..diff.deltas().len() {
        let Some(patch) = git2::Patch::from_diff(&diff, index)? else {
            continue;
        };

        for hunk in 0..patch.num_hunks() {
            let (header, _) = patch.hunk(hunk)?;
            hunks.push(Hunk {
                old_start: header.old_start(),
                old_lines: header.old_lines(),
                new_start: header.new_start(),
                new_lines: header.new_lines(),
            });
        }
    }

    Ok(hunks)
}

/// Whether a hunk touches the range. An insertion between two of its lines
/// does; one at either boundary does not.
const fn overlaps(hunk: &Hunk, range: LineRange) -> bool {
    if hunk.old_lines == 0 {
        return range.start <= hunk.old_start && hunk.old_start < range.end;
    }

    hunk.old_start <= range.end && hunk.old_start + hunk.old_lines > range.start
}

/// Where the range lands, kept inside a file of `length` lines.
fn map_range(hunks: &[Hunk], range: LineRange, length: u32) -> LineRange {
    let start = clamp(map_line(hunks, range.start, End::Start), 1, length);
    let end = clamp(
        map_line(hunks, range.end, End::End),
        start,
        length.max(start),
    );

    LineRange { start, end }
}

#[derive(Clone, Copy)]
enum End {
    Start,
    End,
}

/// Where one end of a range lands. A line no hunk touches shifts by the lines
/// the hunks above it added. A line inside a hunk lands on the matching end of
/// the hunk's new span, or, for a pure deletion, on the line after the gap.
fn map_line(hunks: &[Hunk], line: u32, end: End) -> u32 {
    let mut shift = i64::from(line);
    for hunk in hunks {
        if hunk.old_lines == 0 {
            if line <= hunk.old_start {
                break;
            }
            shift += i64::from(hunk.new_lines);
            continue;
        }

        if line < hunk.old_start {
            break;
        }

        if line < hunk.old_start + hunk.old_lines {
            return match (hunk.new_lines, end) {
                (0, _) => hunk.new_start + 1,
                (_, End::Start) => hunk.new_start,
                (added, End::End) => hunk.new_start + added - 1,
            };
        }

        shift += i64::from(hunk.new_lines) - i64::from(hunk.old_lines);
    }

    u32::try_from(shift).unwrap_or(1)
}

fn line_count(content: &[u8]) -> u32 {
    let text = String::from_utf8_lossy(content);

    u32::try_from(text.lines().count()).unwrap_or(u32::MAX)
}

fn clamp(line: u32, low: u32, high: u32) -> u32 {
    line.max(low).min(high.max(low))
}

#[cfg(test)]
mod tests;
