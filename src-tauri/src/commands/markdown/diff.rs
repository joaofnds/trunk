use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::git_path::GitPath;
use trunk_git::rev_spec::RevSpec;

use crate::commands::on_repository;
use crate::markdown::{MarkdownDiff, MarkdownDiffCache, MarkdownDiffRequest, diff_markdown_file};
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn render_markdown_diff(
    activity: crate::activity::Activity,
    path: RepoPath,
    asset_repo: RepoPath,
    file_path: GitPath,
    old_path: Option<GitPath>,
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

    let asked = request.clone();
    let diff = on_repository::run(&activity, &state, request.repo_path.clone(), move |repo| {
        diff_markdown_file(repo, &asked)
    })
    .await?;
    cache.keep(request, &diff);

    Ok(diff)
}
