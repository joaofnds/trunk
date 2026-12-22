use std::collections::HashMap;
use ts_rs::TS;

use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::status::{Change, WorkingTree, working_tree};

use super::on_repository;
use crate::state::{OpenRepos, RepoState};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn get_dirty_counts(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<DirtyCounts, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        get_dirty_counts_inner(&path, repos)
    })
    .await
}

/// How many entries are staged, unstaged and untracked.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when the status
/// walk fails, which includes a bare repository having no working tree.
pub fn get_dirty_counts_inner(
    path: &str,
    state_map: &OpenRepos,
) -> Result<DirtyCounts, TrunkError> {
    let repo = state_map.open(path)?;

    Ok(DirtyCounts::of(&working_tree(&repo)?))
}

#[derive(Debug, Clone, serde::Serialize, TS)]
pub struct DirtyCounts {
    pub staged: usize,
    pub unstaged: usize,
    pub conflicted: usize,
    // Per-status file counts, combined across staged + unstaged with each path
    // counted once (priority: conflicted > new > deleted > renamed > typechange > modified).
    pub modified: usize,
    pub new: usize,
    pub deleted: usize,
    pub renamed: usize,
    pub typechange: usize,
}

impl DirtyCounts {
    fn of(tree: &WorkingTree) -> Self {
        let mut counts = Self {
            staged: tree.staged.len(),
            unstaged: tree.unstaged.len(),
            conflicted: 0,
            modified: 0,
            new: 0,
            deleted: 0,
            renamed: 0,
            typechange: 0,
        };

        let mut changes: HashMap<&[u8], Change> = HashMap::new();
        for file in [&tree.staged, &tree.unstaged, &tree.conflicted]
            .into_iter()
            .flatten()
        {
            changes
                .entry(&file.path)
                .and_modify(|change| *change = shown_change(*change, file.change))
                .or_insert(file.change);
        }
        for change in changes.into_values() {
            *counts.bucket(change) += 1;
        }
        counts
    }

    const fn bucket(&mut self, change: Change) -> &mut usize {
        match change {
            Change::Conflicted => &mut self.conflicted,
            Change::New => &mut self.new,
            Change::Deleted => &mut self.deleted,
            Change::Renamed => &mut self.renamed,
            Change::Typechange => &mut self.typechange,
            Change::Modified => &mut self.modified,
        }
    }
}

/// Which of a file's staged and unstaged changes it is counted under.
fn shown_change(staged: Change, unstaged: Change) -> Change {
    [
        Change::Conflicted,
        Change::New,
        Change::Deleted,
        Change::Renamed,
        Change::Typechange,
    ]
    .into_iter()
    .find(|change| [staged, unstaged].contains(change))
    .unwrap_or(Change::Modified)
}
