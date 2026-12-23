use tauri::State;
use trunk_git::diff::{self, DiffRequestOptions};
use trunk_git::error::TrunkError;
use trunk_git::working_tree_diff::index_to_working_tree;

use super::on_repository;
use crate::diff_stat::DiffStat;
use crate::state::{OpenRepos, RepoState};

/// Uncached diff-stat for the synthetic WIP row. Recomputed on every refresh,
/// gated on column visibility by the caller.
///
/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn get_wip_diff_stats(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<DiffStat, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        wip_diff_stats_inner(&path, repos)
    })
    .await
}

/// The working tree's staged and unstaged changes together, an untracked file's lines
/// counted as insertions.
///
/// A file both staged and unstaged counts once, so the file count matches the badges
/// beside it, which come from `repo.statuses()`.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when either
/// diff will not build.
pub fn wip_diff_stats_inner(path: &str, state_map: &OpenRepos) -> Result<DiffStat, TrunkError> {
    let repo = state_map.open(path)?;

    let staged = diff::staged_diff(&repo, &DiffRequestOptions::default())?;

    let mut unstaged_opts = diff::new_diff_options();
    unstaged_opts.include_untracked(true);
    unstaged_opts.recurse_untracked_dirs(true);
    unstaged_opts.show_untracked_content(true);
    let unstaged = index_to_working_tree(&repo, &mut unstaged_opts)?;

    let mut changed_paths = std::collections::HashSet::new();
    for delta in staged.deltas().chain(unstaged.deltas()) {
        if let Some(p) = delta.new_file().path().or_else(|| delta.old_file().path()) {
            changed_paths.insert(p.to_path_buf());
        }
    }

    let staged_stats = staged.stats()?;
    let unstaged_stats = unstaged.stats()?;

    Ok(DiffStat {
        insertions: staged_stats.insertions() + unstaged_stats.insertions(),
        deletions: staged_stats.deletions() + unstaged_stats.deletions(),
        files_changed: changed_paths.len(),
    })
}
