//! Markdown files and comments as sanitized HTML, and a file's changes block by block.
//!
//! The rule for which files a render may read is `trunk_git::blob_reader`'s, and the asset
//! URL's form is `crate::asset`'s.

mod block_diff;
mod blocks;
mod comments;
mod files;
mod folding;
mod fragments;
mod front_matter;
mod legibility;
mod rendering;
mod tokens;
mod word_merge;

use std::collections::HashMap;
use std::sync::Mutex;

use tauri::State;
use trunk_git::blob_reader::RevSpec;
use trunk_git::error::TrunkError;

pub use block_diff::{DiffRow, MarkdownDiff, diff_markdown_blocks};
pub use comments::*;
pub use files::{read_file_at_from_state, resolve_trunk_asset};

use crate::state::{OpenRepos, RepoState};

/// Block-diff cache keyed `(repo, file, before-oid, after-oid)`.
///
/// Only commit-vs-commit diffs are cached (both revs immutable); any
/// working-tree/index side is recomputed on every `repo-changed`. `cache_put` bounds it
/// at cap-128, dropping the whole map on overflow. Registered as Tauri managed state in
/// lib.rs.
#[derive(Default)]
pub struct MarkdownDiffCache(pub Mutex<HashMap<String, MarkdownDiff>>);

const MARKDOWN_CACHE_CAP: usize = 128;

/// Insert into the render cache, bounding its size. Rendered HTML is cheap to
/// recompute, so on overflow we drop the whole cache rather than track LRU order
/// (no dependency, fewest elements) — a rare full miss beats unbounded growth.
fn cache_put<V>(map: &mut HashMap<String, V>, key: String, value: V) {
    if map.len() >= MARKDOWN_CACHE_CAP {
        map.clear();
    }
    map.insert(key, value);
}

/// Read one side of the diff as a string, mapping a `not_found` (the file is
/// absent at this rev — added or deleted) to `None` so the diff renders the present
/// side alone (every block added or removed). Other errors propagate.
fn read_side(
    repo_path: &str,
    file_path: &str,
    rev: &RevSpec,
    state_map: &OpenRepos,
) -> Result<Option<String>, TrunkError> {
    match read_file_at_from_state(repo_path, file_path, rev, state_map) {
        Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(e) if e.code == "not_found" => Ok(None),
        Err(e) => Err(e),
    }
}

/// The block-aligned markdown diff for two revisions of a file.
///
/// Resolves `repo_path`, reads `file_path` at both revs, and diffs their markdown
/// blocks. A renamed file is read at `old_path` on the before side, where it
/// lived at that rev. A `not_found` on one side (added/deleted file) is handled
/// by the caller so the present side still renders.
///
/// Each image the file refers to is written as an asset URL that names the
/// repository `asset_repo`, which is how the window that shows the rows names
/// it. That is `repo_path` for a window on this machine. A window on another
/// machine names the repository with the machine in front, and asks its own
/// Trunk for the image by that name.
///
/// # Errors
///
/// Returns `not_open` when `repo_path` names no open repository, and whatever
/// reading either side at its revision returns.
pub fn render_markdown_diff_from_state(
    repo_path: &str,
    asset_repo: &str,
    file_path: &str,
    old_path: Option<&str>,
    before_rev: &RevSpec,
    after_rev: &RevSpec,
    ignore_whitespace: bool,
    context_lines: u32,
    state_map: &OpenRepos,
) -> Result<MarkdownDiff, TrunkError> {
    let before_path = old_path.unwrap_or(file_path);
    let before = read_side(repo_path, before_path, before_rev, state_map)?;
    let after = read_side(repo_path, file_path, after_rev, state_map)?;
    Ok(diff_markdown_blocks(
        before.as_deref().unwrap_or(""),
        after.as_deref().unwrap_or(""),
        asset_repo,
        file_path,
        old_path,
        before_rev,
        after_rev,
        ignore_whitespace,
        context_lines,
    ))
}

/// Cache key for a block diff — `Some` only when both revs are immutable commits,
/// so working-tree/index diffs always recompute (they move on every `repo-changed`).
/// The old path is part of the key: one new path diffed from two different old
/// paths is two different diffs. `context_lines` is part of it too: it changes
/// which leaves the hunk-mode fold keeps, so a changed setting must miss the
/// cache rather than serve a fold computed under the old value. `asset_repo` is
/// part of it because every image URL in the rows carries it.
fn diff_cache_key(
    repo_path: &str,
    asset_repo: &str,
    file_path: &str,
    old_path: Option<&str>,
    before_rev: &RevSpec,
    after_rev: &RevSpec,
    ignore_whitespace: bool,
    context_lines: u32,
) -> Option<String> {
    let old_path = old_path.unwrap_or_default();
    match (before_rev, after_rev) {
        (RevSpec::Commit { oid: before }, RevSpec::Commit { oid: after }) => Some(format!(
            "{repo_path}\u{1f}{asset_repo}\u{1f}{file_path}\u{1f}{old_path}\u{1f}{before}\u{1f}{after}\u{1f}{ignore_whitespace}\u{1f}{context_lines}"
        )),
        _ => None,
    }
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn render_markdown_diff(
    activity: crate::activity::Activity,
    path: String,
    asset_repo: String,
    file_path: String,
    old_path: Option<String>,
    before_rev: RevSpec,
    after_rev: RevSpec,
    ignore_whitespace: bool,
    context_lines: u32,
    state: State<'_, RepoState>,
    cache: State<'_, MarkdownDiffCache>,
) -> Result<MarkdownDiff, String> {
    let cache_key = diff_cache_key(
        &path,
        &asset_repo,
        &file_path,
        old_path.as_deref(),
        &before_rev,
        &after_rev,
        ignore_whitespace,
        context_lines,
    );
    if let Some(ref key) = cache_key
        && let Some(hit) = cache.0.lock().unwrap().get(key).cloned()
    {
        return Ok(hit);
    }

    let state_map = state.snapshot();
    let diff = activity
        .spawn_blocking(move || {
            render_markdown_diff_from_state(
                &path,
                &asset_repo,
                &file_path,
                old_path.as_deref(),
                &before_rev,
                &after_rev,
                ignore_whitespace,
                context_lines,
                &state_map,
            )
        })
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())?;

    if let Some(key) = cache_key {
        cache_put(&mut cache.0.lock().unwrap(), key, diff.clone());
    }
    Ok(diff)
}

#[cfg(test)]
mod tests;
