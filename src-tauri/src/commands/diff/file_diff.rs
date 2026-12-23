use trunk_git::diff::{Hunk, Line, Origin, file_index};
use trunk_git::error::TrunkError;

use super::highlighting::enrich_file_diffs;
use super::side_content::{SideContent, highlighting_sources};
use crate::file_diff::{DiffHunk, DiffLine, DiffStatus, FileDiff, LinePairing};
use crate::shown_hunk::hunk_fingerprint;
use trunk_git::repository::display_git_path;

/// The delta → hunkless `FileDiff` mapping every diff walk starts from. It is
/// the one place a `git2::Delta` becomes a `DiffStatus`, so rename detection
/// reaches the file list, the hunk views, and the metadata-only listings from a
/// single definition rather than three that can drift.
///
/// `path` is the new-side path, falling back to the old side for a deletion.
/// `old_path` is set only when the two sides name different paths, which is
/// exactly the renamed and copied deltas `paired_diff` pairs.
pub(super) fn file_diff_of(delta: &git2::DiffDelta<'_>) -> FileDiff {
    let old = delta.old_file().path_bytes();
    let new = delta.new_file().path_bytes();
    let (path, path_bytes) = display_git_path(new.or(old).unwrap_or_default());
    let renamed_from = old.filter(|old| Some(*old) != new);
    let (old_path, old_path_bytes) = renamed_from.map_or((None, None), |bytes| {
        let (label, raw) = display_git_path(bytes);
        (Some(label), raw)
    });

    let status = match delta.status() {
        git2::Delta::Added => DiffStatus::Added,
        git2::Delta::Deleted => DiffStatus::Deleted,
        git2::Delta::Modified => DiffStatus::Modified,
        git2::Delta::Renamed => DiffStatus::Renamed,
        git2::Delta::Copied => DiffStatus::Copied,
        git2::Delta::Untracked => DiffStatus::Untracked,
        _ => DiffStatus::Unknown,
    };

    FileDiff {
        path,
        path_bytes,
        old_path,
        old_path_bytes,
        status,
        is_binary: delta.old_file().is_binary() || delta.new_file().is_binary(),
        old_size: None,
        new_size: None,
        old_id: None,
        new_id: None,
        hunks: Vec::new(),
    }
}

/// libgit2 fills a delta's sizes, and a working-tree side's id, only once it
/// has read the content, so a delta read straight from the diff's list reports
/// 0 bytes for a file that is not empty.
pub(super) fn read_sides(
    file_diff: &mut FileDiff,
    delta: &git2::DiffDelta<'_>,
    repo: &git2::Repository,
) {
    file_diff.old_size = side_size(&delta.old_file(), repo);
    file_diff.new_size = side_size(&delta.new_file(), repo);
    file_diff.old_id = side_id(&delta.old_file());
    file_diff.new_id = side_id(&delta.new_file());
}

/// A file the attributes mark binary is never loaded, so libgit2 leaves its
/// size at 0 on a side read from a tree. The object database knows it.
fn side_size(file: &git2::DiffFile<'_>, repo: &git2::Repository) -> Option<u64> {
    if !file.exists() {
        return None;
    }
    if file.size() > 0 || file.id().is_zero() {
        return Some(file.size());
    }
    let stored = repo.odb().and_then(|odb| odb.read_header(file.id()));
    Some(stored.map_or(0, |(length, _)| length as u64))
}

fn side_id(file: &git2::DiffFile<'_>) -> Option<String> {
    (file.exists() && !file.id().is_zero()).then(|| file.id().to_string())
}

#[derive(Clone, Copy)]
pub(super) enum DiffSource {
    Unstaged,
    Staged,
    Commit,
}

/// One file's `FileDiff`, read straight from its own delta.
///
/// Rename detection needs both sides of a rename in the same diff to pair them,
/// and libgit2's `pathspec` drops the old path before `paired_diff` ever sees
/// it (probed, git2 0.21: a pathspec on the new path leaves the delta `Added`
/// no matter what find options follow). So a single-file request diffs the whole
/// tree and selects the delta afterwards, by either of its paths — the caller
/// names the new one, but a paired delta is also reachable by the old.
///
/// Selecting means `Patch::from_diff` on that one delta, never `Diff::foreach`.
/// libgit2 generates a delta's patch text before it calls any callback, so a
/// callback that skips unwanted files still pays for them: measured on a
/// 1000-file commit, `foreach` with do-nothing callbacks costs 127ms, while
/// building the diff, pairing renames and reading one delta's patch together
/// cost under 1ms.
pub(super) fn diff_one_file(
    diff: &git2::Diff<'_>,
    repo: &git2::Repository,
    file_path: &[u8],
    source: DiffSource,
) -> Result<Vec<FileDiff>, TrunkError> {
    let Some(index) = file_index(diff, file_path) else {
        return Ok(Vec::new());
    };
    let (file, sides) = diff_at_index(diff, index, repo, source)?;
    let mut files = vec![file];

    enrich_file_diffs(&mut files, &[sides]);

    Ok(files)
}

pub(super) fn diff_at_index(
    diff: &git2::Diff<'_>,
    index: usize,
    repo: &git2::Repository,
    source: DiffSource,
) -> Result<(FileDiff, SideContent), TrunkError> {
    // Loading the patch fills in binary flags, sizes and the worktree id.
    let patch = git2::Patch::from_diff(diff, index)?;
    let delta = diff.get_delta(index).expect("index in this diff");
    let mut file = file_diff_of(&delta);
    read_sides(&mut file, &delta, repo);
    let Some(patch) = patch else {
        return Ok((file, SideContent::none()));
    };

    let hunks = trunk_git::diff::hunks_of(&patch)?;
    let sides = highlighting_sources(repo, &file.path, &hunks, &delta, source);
    file.hunks = hunks
        .into_iter()
        .map(|hunk| diff_hunk_of(hunk, source))
        .collect();

    Ok((file, sides))
}

fn diff_hunk_of(hunk: Hunk, source: DiffSource) -> DiffHunk {
    let fingerprint = match source {
        DiffSource::Unstaged | DiffSource::Staged => Some(hunk_fingerprint(&hunk)),
        DiffSource::Commit => None,
    };

    DiffHunk {
        header: text_of(hunk.header),
        old_start: hunk.old_start,
        old_lines: hunk.old_lines,
        new_start: hunk.new_start,
        new_lines: hunk.new_lines,
        fingerprint,
        lines: hunk.lines.into_iter().map(diff_line_of).collect(),
    }
}

pub(super) fn diff_line_of(line: Line) -> DiffLine {
    let content = text_of(line.content);
    let content = if line.origin == Origin::NoNewline {
        marker_text(&content)
    } else {
        content
    };

    DiffLine {
        origin: line.origin.into(),
        content,
        old_lineno: line.old_lineno,
        new_lineno: line.new_lineno,
        spans: vec![],
        pairing: LinePairing::Unknown,
    }
}

/// `bytes` as text, each sequence that is not UTF-8 replaced with U+FFFD.
pub(super) fn text_of(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes)
        .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
}

/// The marker's own text, without the newline libgit2 puts in front of it.
///
/// That newline is the one closing the line the marker annotates, not part of
/// the marker, and a view rendering the content verbatim paints it as a blank
/// row above the marker's text.
fn marker_text(content: &str) -> String {
    content.strip_prefix('\n').unwrap_or(content).to_string()
}

/// The delta → metadata-only `FileDiff` mapping shared by the commit and
/// compare file listings.
pub(super) fn file_metadata_list(diff: &git2::Diff) -> Vec<FileDiff> {
    let mut files: Vec<_> = diff.deltas().map(|delta| file_diff_of(&delta)).collect();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files
}

#[cfg(test)]
mod tests;
