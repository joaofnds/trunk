use trunk_git::diff::{Hunk, hidden_whitespace_changes};
use trunk_git::widen;
use trunk_git::working_tree_file;

use crate::syntax;

#[derive(Clone, Copy)]
pub(super) enum DiffSource {
    Unstaged,
    Staged,
    Commit,
}

pub(super) fn can_highlight(file_path: &str, hunks: &[Hunk]) -> bool {
    !hunks.is_empty() && syntax::FileName::of(file_path).has_highlighter()
}

pub(super) fn side_content(
    repo: &git2::Repository,
    hunks: &[Hunk],
    delta: &git2::DiffDelta<'_>,
    source: DiffSource,
) -> SideContent {
    let old = blob_content(repo, delta.old_file().id());
    let new_file = delta.new_file();
    let new = match source {
        DiffSource::Staged | DiffSource::Commit => blob_content(repo, new_file.id()),
        DiffSource::Unstaged => unstaged_source(repo, &new_file, old.as_deref(), hunks),
    };

    SideContent { old, new }
}

/// Only omitted changes (such as ignored whitespace) need a second read of the working
/// tree, and that read must match Git's blob id.
fn unstaged_source(
    repo: &git2::Repository,
    file: &git2::DiffFile<'_>,
    old: Option<&[u8]>,
    hunks: &[Hunk],
) -> Option<Vec<u8>> {
    if file.id().is_zero()
        || !matches!(
            file.mode(),
            git2::FileMode::Blob | git2::FileMode::BlobExecutable
        )
    {
        return None;
    }

    let old = old.unwrap_or_default();
    let mut bytes = Vec::with_capacity(old.len());
    let mut original = old
        .split_inclusive(|byte| *byte == b'\n')
        .enumerate()
        .peekable();
    for hunk in hunks {
        // An insertion with zero context names the line before the insertion.
        let preceding = hunk
            .old_start
            .saturating_sub(u32::from(hunk.old_lines != 0));
        let preceding = widen::index(preceding);
        while let Some((_, line)) = original.next_if(|(index, _)| *index < preceding) {
            bytes.extend_from_slice(line);
        }
        for line in &hunk.lines {
            if line.old_lineno.is_some() {
                original.next();
            }
            if line.new_lineno.is_some() {
                bytes.extend_from_slice(&line.content);
            }
        }
    }
    for (_, line) in original {
        bytes.extend_from_slice(line);
    }
    if git2::Oid::hash_object(git2::ObjectType::Blob, &bytes).ok()? == file.id() {
        return Some(bytes);
    }

    working_tree_file::working_tree_diff_source(repo, file.path()?.to_str()?, file.id())
}

fn blob_content(repo: &git2::Repository, oid: git2::Oid) -> Option<Vec<u8>> {
    if oid.is_zero() {
        return None;
    }

    Some(repo.find_blob(oid).ok()?.content().to_vec())
}

/// Keyed by the same index as the `FileDiff` it enriches.
#[derive(Debug, Default, Clone)]
pub struct SideContent {
    pub old: Option<Vec<u8>>,
    pub new: Option<Vec<u8>>,
}

impl SideContent {
    #[must_use]
    pub(crate) fn none() -> Self {
        Self::default()
    }

    pub(super) fn hidden_whitespace_changes(&self, hunks: &[Hunk]) -> usize {
        match (&self.old, &self.new) {
            (Some(old), Some(new)) => hidden_whitespace_changes(old, new, hunks),
            _ => 0,
        }
    }
}
