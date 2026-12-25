use trunk_git::diff::{Hunk, Line, Origin, file_indices};
use trunk_git::error::TrunkError;
use trunk_git::git_path::{display_git_path, display_old_git_path};
use trunk_git::intent_to_add;
use trunk_git::object_id::ObjectId;
use trunk_git::status::Change;

use super::highlighting::enrich_file_diff;
use super::side_content::{SideContent, highlighting_sources};
use super::{DiffHunk, DiffLine, FileDiff};
use crate::shown_hunk::hunk_fingerprint;
use crate::word_spans::LinePairing;

fn file_diff_of(delta: &git2::DiffDelta<'_>, repo: &git2::Repository) -> FileDiff {
    let (old, new) = (delta.old_file(), delta.new_file());
    let (before, after) = (old.path_bytes(), new.path_bytes());
    let (path, path_bytes) = display_git_path(after.or(before).unwrap_or_default());
    let (old_path, old_path_bytes) =
        display_old_git_path(before.filter(|before| Some(*before) != after));

    FileDiff {
        path,
        path_bytes,
        old_path,
        old_path_bytes,
        status: Change::of(delta.status()),
        untracked: delta.status() == git2::Delta::Untracked,
        is_binary: old.is_binary() || new.is_binary(),
        old_size: side_size(&old, repo),
        new_size: side_size(&new, repo),
        old_id: side_id(&old),
        new_id: side_id(&new),
        hunks: Vec::new(),
    }
}

/// A file the attributes mark binary is never loaded, so libgit2 leaves its size at 0
/// on a side read from a tree. The object database knows it.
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

fn side_id(file: &git2::DiffFile<'_>) -> Option<ObjectId> {
    (file.exists() && !file.id().is_zero()).then(|| file.id().into())
}

#[derive(Clone, Copy)]
pub(super) enum DiffSource {
    Unstaged,
    Staged,
    Commit,
}

/// libgit2's `pathspec` drops a rename's old path before `paired_diff` sees it, so this
/// diffs the whole tree and selects the delta afterwards. `Patch::from_diff` on that
/// delta, never `Diff::foreach`, which generates every delta's patch text before it
/// calls any callback.
pub(super) fn diff_one_file(
    diff: &git2::Diff<'_>,
    repo: &git2::Repository,
    file_path: &[u8],
    source: DiffSource,
) -> Result<Option<FileDiff>, TrunkError> {
    let Some((mut file, sides)) = diff_before_highlighting(diff, repo, file_path, source)? else {
        return Ok(None);
    };

    enrich_file_diff(&mut file, &sides);

    Ok(Some(file))
}

pub(super) fn diff_before_highlighting(
    diff: &git2::Diff<'_>,
    repo: &git2::Repository,
    file_path: &[u8],
    source: DiffSource,
) -> Result<Option<(FileDiff, SideContent)>, TrunkError> {
    let read = |index| entry_before_highlighting(diff, repo, index, source);

    match file_indices(diff, file_path).as_slice() {
        [] => Ok(None),
        [index] => read(*index).map(Some),
        [removed, added, ..] => {
            let (removed, before) = read(*removed)?;
            let (added, after) = read(*added)?;
            let file = FileDiff {
                status: Some(Change::Typechange),
                is_binary: removed.is_binary || added.is_binary,
                old_size: removed.old_size,
                old_id: removed.old_id,
                hunks: [removed.hunks, added.hunks].concat(),
                ..added
            };
            let sides = SideContent {
                old: before.old,
                new: after.new,
            };

            Ok(Some((file, sides)))
        }
    }
}

fn entry_before_highlighting(
    diff: &git2::Diff<'_>,
    repo: &git2::Repository,
    index: usize,
    source: DiffSource,
) -> Result<(FileDiff, SideContent), TrunkError> {
    // Loading the patch fills in binary flags, sizes and the worktree id.
    let patch = git2::Patch::from_diff(diff, index)?;
    let delta = diff.get_delta(index).expect("index in this diff");
    let mut file = file_diff_of(&delta, repo);
    if matches!(source, DiffSource::Unstaged)
        && let Some(path) = delta.old_file().path()
        && intent_to_add::marks(&repo.index()?, path)
    {
        file.status = Some(Change::New);
    }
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

pub(super) fn text_of(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes)
        .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
}

/// libgit2 puts the newline that closes the annotated line in front of the marker, and
/// a view rendering the content verbatim paints it as a blank row.
fn marker_text(content: &str) -> String {
    content.strip_prefix('\n').unwrap_or(content).to_string()
}

#[cfg(test)]
mod tests;
