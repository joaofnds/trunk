use std::sync::{Arc, Mutex};

use tauri::State;
use trunk_git::blob_reader;
use trunk_git::error::TrunkError;

use super::highlighting::{MAX_SYNTAX_PARSE_LINES, enrich_file_diffs};
use super::side_content::SideContent;
use crate::state::RepoState;
use crate::syntax;
use crate::types::{DiffHunk, DiffLine, DiffOrigin, DiffStatus, FileDiff, LinePairing};

/// One tracked file's current working-tree content, for the full-file view.
///
/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn open_current_file(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    state: State<'_, RepoState>,
    cache: State<'_, CurrentSourceCache>,
) -> Result<Vec<FileDiff>, String> {
    let state_map = state.snapshot();
    let cache = cache.inner().clone();

    activity
        .spawn_blocking(move || {
            let repo = state_map.open(&path)?;
            cache
                .current_file_diff(&repo, &file_path)
                .map(|fd| vec![fd.as_ref().clone()])
        })
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

const MAX_CURRENT_SOURCE_RETAINED_BYTES: usize = 2 * 1024 * 1024;

/// The sole current-source entry is app-owned so reopen requests on different
/// blocking threads can share it. A hit still requires a fresh secure read.
#[derive(Clone, Default)]
pub struct CurrentSourceCache(Arc<Mutex<Option<CurrentSourceEntry>>>);

struct CurrentSourceEntry {
    path: String,
    bytes: Vec<u8>,
    result: Arc<FileDiff>,
}

/// Counts the owned capacity retained by an entry, including nested diff
/// collections and strings. The Arc control block is an approximate allowance.
fn current_source_retained_bytes(entry: &CurrentSourceEntry) -> usize {
    let mut size = std::mem::size_of::<CurrentSourceEntry>()
        .saturating_add(entry.path.capacity())
        .saturating_add(entry.bytes.capacity())
        .saturating_add(std::mem::size_of::<FileDiff>() + 2 * std::mem::size_of::<usize>());

    let result = entry.result.as_ref();

    size = size
        .saturating_add(result.path.capacity())
        .saturating_add(result.old_path.as_ref().map_or(0, String::capacity))
        .saturating_add(
            result
                .hunks
                .capacity()
                .saturating_mul(std::mem::size_of::<DiffHunk>()),
        );
    for hunk in &result.hunks {
        size = size.saturating_add(hunk.header.capacity()).saturating_add(
            hunk.lines
                .capacity()
                .saturating_mul(std::mem::size_of::<DiffLine>()),
        );
        for line in &hunk.lines {
            size = size.saturating_add(line.content.capacity()).saturating_add(
                line.spans
                    .capacity()
                    .saturating_mul(std::mem::size_of::<crate::types::MergedSpan>()),
            );
            for span in &line.spans {
                size = size.saturating_add(span.syntax_class.capacity());
            }
        }
    }

    size
}

impl CurrentSourceCache {
    /// Read and display one indexed working-tree file, reusing only the last
    /// matching text result after validating the current path and bytes.
    ///
    /// # Errors
    ///
    /// Returns the secure working-tree reader's error when the path is absent,
    /// no longer indexed, or cannot be read.
    ///
    /// # Panics
    ///
    /// Panics if the cache lock is poisoned.
    pub fn current_file_diff(
        &self,
        repo: &git2::Repository,
        file_path: &str,
    ) -> Result<Arc<FileDiff>, TrunkError> {
        let bytes = match blob_reader::read_tracked_working_tree_file(repo, file_path)? {
            blob_reader::WorkingTreeFile::Binary { size } => {
                let previous = self
                    .0
                    .lock()
                    .expect("current source cache lock poisoned")
                    .take();
                drop(previous);

                return Ok(Arc::new(binary_current_file_diff(file_path, size)));
            }
            blob_reader::WorkingTreeFile::Text(bytes) => bytes,
        };

        let id = working_tree_id(repo, file_path, &bytes);
        {
            let entry = self.0.lock().expect("current source cache lock poisoned");

            if let Some(entry) = entry.as_ref()
                && entry.path == file_path
                && entry.bytes == bytes
                && entry.result.new_id == id
            {
                return Ok(Arc::clone(&entry.result));
            }
        }

        // Parsing and token construction can take tens of milliseconds; neither
        // runs under the shared cache lock.
        let result = Arc::new(build_current_file_diff(file_path, bytes.clone(), id));
        let entry = CurrentSourceEntry {
            path: file_path.to_string(),
            bytes,
            result: Arc::clone(&result),
        };
        let retains_within_budget =
            current_source_retained_bytes(&entry) <= MAX_CURRENT_SOURCE_RETAINED_BYTES;
        let next = retains_within_budget.then_some(entry);

        let previous = {
            let mut slot = self.0.lock().expect("current source cache lock poisoned");

            std::mem::replace(&mut *slot, next)
        };
        drop(previous);

        Ok(result)
    }
}

/// The whole of a tracked file's current working-tree content, shaped as a
/// `FileDiff` the full-file view can render.
///
/// A file no pending change touches produces no deltas, so git's own diff
/// yields nothing for it however wide the context. The finder still has to open
/// it, so this builds the payload directly: one hunk of context lines covering
/// the file, which is what an unchanged file's full-file diff would look like if
/// git emitted one.
///
/// The read goes through `blob_reader`'s current-file path, which requires an
/// exact regular-file index entry and refuses links at every working-tree path
/// component.
///
/// # Errors
///
/// Returns `not_found` when the path is not an indexed regular file, is missing
/// from the working tree, or traverses a link. Other filesystem failures are
/// returned as `io_error`.
pub fn current_file_diff(repo: &git2::Repository, file_path: &str) -> Result<FileDiff, TrunkError> {
    let bytes = match blob_reader::read_tracked_working_tree_file(repo, file_path)? {
        blob_reader::WorkingTreeFile::Binary { size } => {
            return Ok(binary_current_file_diff(file_path, size));
        }
        blob_reader::WorkingTreeFile::Text(bytes) => bytes,
    };

    let id = working_tree_id(repo, file_path, &bytes);
    Ok(build_current_file_diff(file_path, bytes, id))
}

/// The id Git would give `bytes`, the working-tree file at `file_path`, once
/// cleaned, which the credit compares with the version it reads to tell the view
/// is current. It is `None` where libgit2 cannot clean the file as git does,
/// which the credit refuses anyway, and where the attributes or a filter fail,
/// since a view with no id still shows the file and only skips that comparison.
fn working_tree_id(repo: &git2::Repository, file_path: &str, bytes: &[u8]) -> Option<String> {
    let text = trunk_git::working_text::cleaned(repo, file_path, bytes)
        .ok()?
        .ok()?;
    git2::Oid::hash_object(git2::ObjectType::Blob, &text)
        .ok()
        .map(|id| id.to_string())
}

fn binary_current_file_diff(file_path: &str, size: u64) -> FileDiff {
    FileDiff {
        path: file_path.to_string(),
        path_bytes: None,
        old_path: None,
        old_path_bytes: None,
        status: DiffStatus::Unknown,
        is_binary: true,
        old_size: None,
        new_size: Some(size),
        old_id: None,
        new_id: None,
        hunks: vec![],
    }
}

/// Both sides carry `id`, since the view shows the one version on both.
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
pub(super) fn build_current_file_diff(
    file_path: &str,
    bytes: Vec<u8>,
    id: Option<String>,
) -> FileDiff {
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<DiffLine> = text
        .split_inclusive('\n')
        .enumerate()
        .map(|(i, content)| DiffLine {
            origin: DiffOrigin::Context,
            content: content.to_string(),
            old_lineno: Some(line_number(i)),
            new_lineno: Some(line_number(i)),
            spans: vec![],
            pairing: LinePairing::Unknown,
        })
        .collect();

    let count = u32::try_from(lines.len()).unwrap_or(u32::MAX);
    let hunks = if lines.is_empty() {
        vec![]
    } else {
        vec![DiffHunk {
            header: format!("@@ -1,{count} +1,{count} @@"),
            old_start: 1,
            old_lines: count,
            new_start: 1,
            new_lines: count,
            fingerprint: None,
            lines,
        }]
    };

    let mut file = FileDiff {
        path: file_path.to_string(),
        path_bytes: None,
        old_path: None,
        old_path_bytes: None,
        status: DiffStatus::Unknown,
        is_binary: false,
        old_size: None,
        new_size: None,
        old_id: id.clone(),
        new_id: id,
        hunks,
    };
    if count == 0
        || count > MAX_SYNTAX_PARSE_LINES
        || !syntax::can_highlight_extension(syntax::extension_from_path(file_path))
    {
        return file;
    }

    let side = SideContent {
        old: None,
        new: Some(bytes),
    };
    enrich_file_diffs(std::slice::from_mut(&mut file), &[side]);

    file
}

/// The 1-based line number for a 0-based index, saturating rather than wrapping
/// on a file longer than `u32` can count.
fn line_number(index: usize) -> u32 {
    u32::try_from(index + 1).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests;
