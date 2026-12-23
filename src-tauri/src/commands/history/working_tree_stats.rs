use std::collections::HashSet;

use git2::{Delta, Patch};
use tauri::State;
use trunk_git::diff::{self, DiffRequestOptions};
use trunk_git::error::TrunkError;
use trunk_git::sparse_checkout;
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
/// beside it, which come from `trunk_git::status`.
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

    let index = repo.index()?;
    let mut changed_paths = HashSet::new();
    let mut insertions = 0;
    let mut deletions = 0;
    for diff in [&staged, &unstaged] {
        for (position, delta) in diff.deltas().enumerate() {
            let Some(path) = delta.new_file().path().or_else(|| delta.old_file().path()) else {
                continue;
            };
            if delta.status() == Delta::Deleted && sparse_checkout::leaves_out(&index, path) {
                continue;
            }

            changed_paths.insert(path.to_path_buf());
            if let Some(patch) = Patch::from_diff(diff, position)? {
                let (_context, inserted, deleted) = patch.line_stats()?;
                insertions += inserted;
                deletions += deleted;
            }
        }
    }

    Ok(DiffStat {
        insertions,
        deletions,
        files_changed: changed_paths.len(),
    })
}
