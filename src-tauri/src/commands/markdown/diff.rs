use super::super::on_repository;
use super::block_diff::{MarkdownDiff, diff_markdown_blocks};
use super::diff_cache::MarkdownDiffCache;
use super::diff_request::MarkdownDiffRequest;
use super::files::read_file_at_from_state;
use crate::state::{OpenRepos, RepoState};
use tauri::State;
use trunk_git::blob_reader::RevSpec;
use trunk_git::error::{Code, TrunkError};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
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
) -> Result<MarkdownDiff, TrunkError> {
    let request = MarkdownDiffRequest {
        repo_path: path,
        asset_repo,
        file_path,
        old_path,
        before_rev,
        after_rev,
        ignore_whitespace,
        context_lines,
    };
    if let Some(kept) = cache.get(&request) {
        return Ok(kept);
    }

    let state_map = state.snapshot();
    let asked = request.clone();
    let diff = on_repository::blocking(&activity, move || {
        render_markdown_diff_from_state(&asked, &state_map)
    })
    .await?;
    cache.keep(request, &diff);

    Ok(diff)
}

/// The block-aligned diff of a Markdown file's two versions. A side the file is
/// absent from reads as empty, so the other side still renders.
///
/// # Errors
///
/// Returns `not_open` when the request names no open repository, and whatever
/// reading either side at its revision returns.
pub fn render_markdown_diff_from_state(
    request: &MarkdownDiffRequest,
    state_map: &OpenRepos,
) -> Result<MarkdownDiff, TrunkError> {
    let read = |file_path: &str, rev: &RevSpec| match read_file_at_from_state(
        &request.repo_path,
        file_path,
        rev,
        state_map,
    ) {
        Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
        Err(error) if error.code == Code::NotFound => Ok(String::new()),
        Err(error) => Err(error),
    };
    let before = read(request.before_path(), &request.before_rev)?;
    let after = read(&request.file_path, &request.after_rev)?;

    Ok(diff_markdown_blocks(&before, &after, request))
}
