mod cache;

use super::highlighting::{MAX_SYNTAX_PARSE_LINES, enrich_file_diffs};
use super::on_repository;
use super::side_content::SideContent;
use crate::file_diff::{DiffHunk, DiffLine, DiffOrigin, DiffStatus, FileDiff, LinePairing};
use crate::state::RepoState;
use crate::syntax;
use tauri::State;
use trunk_git::blob_reader;
use trunk_git::error::TrunkError;

pub use cache::CurrentSourceCache;

/// One tracked file's current working-tree content, for the full-file view.
///
/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn open_current_file(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    state: State<'_, RepoState>,
    cache: State<'_, CurrentSourceCache>,
) -> Result<Vec<FileDiff>, TrunkError> {
    let state_map = state.snapshot();
    let cache = cache.inner().clone();

    on_repository::blocking(&activity, move || {
        let repo = state_map.open(&path)?;
        cache
            .current_file_diff(&repo, &file_path)
            .map(|fd| vec![fd.as_ref().clone()])
    })
    .await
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
pub(super) fn build_current_file_diff(
    file_path: &str,
    bytes: Vec<u8>,
    id: Option<String>,
) -> FileDiff {
    let hunk = whole_file_hunk(&String::from_utf8_lossy(&bytes));
    let can_highlight = hunk.new_lines <= MAX_SYNTAX_PARSE_LINES
        && syntax::can_highlight_extension(syntax::extension_from_path(file_path));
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
        hunks: if hunk.lines.is_empty() {
            vec![]
        } else {
            vec![hunk]
        },
    };
    if can_highlight {
        let side = SideContent {
            old: None,
            new: Some(bytes),
        };
        enrich_file_diffs(std::slice::from_mut(&mut file), &[side]);
    }

    file
}

/// Every line of the file as context.
fn whole_file_hunk(text: &str) -> DiffHunk {
    let lines: Vec<DiffLine> = (1..)
        .zip(text.split_inclusive('\n'))
        .map(|(number, content)| DiffLine {
            origin: DiffOrigin::Context,
            content: content.to_string(),
            old_lineno: Some(number),
            new_lineno: Some(number),
            spans: vec![],
            pairing: LinePairing::Unknown,
        })
        .collect();
    let count = u32::try_from(lines.len()).unwrap_or(u32::MAX);

    DiffHunk {
        header: format!("@@ -1,{count} +1,{count} @@"),
        old_start: 1,
        old_lines: count,
        new_start: 1,
        new_lines: count,
        fingerprint: None,
        lines,
    }
}

#[cfg(test)]
mod tests;
