//! Removing the linked worktree that holds a branch.

use std::path::{Path, PathBuf};

use git2::{Repository, WorktreePruneOptions};
use serde::Deserialize;
use ts_rs::TS;

use super::{BranchHold, assess};
use crate::branch_name::BranchName;
use crate::error::{Code, TrunkError};

/// The linked worktree the user agreed to remove so its branch can be deleted.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq, TS)]
pub struct WorktreeRemoval {
    pub name: String,
    pub path: String,
    pub go_ahead: bool,
}

/// Remove the worktree the user agreed to remove, after checking it is still the one
/// holding `branch` and, without the go-ahead, that it still risks nothing.
///
/// # Errors
///
/// Returns `worktree_refused` when removing it would be wrong whatever the user agrees
/// to, `worktree_changed` when another worktree now holds the branch,
/// `worktree_at_risk` when the worktree may hold work and the user has not gone ahead,
/// `worktree_not_removed` when the worktree will not prune, and `worktree_partly_removed`
/// when it was unregistered but some of its files could not be deleted.
pub fn remove(
    repo: &Repository,
    branch: &BranchName,
    removal: &WorktreeRemoval,
    open_tabs: &[PathBuf],
) -> Result<(), TrunkError> {
    ensure_agreed(assess(repo, branch, open_tabs)?, branch, removal)?;
    prune(repo, removal)?;

    // libgit2 stops at the first entry it cannot delete, and deletes nothing at all when
    // the recorded path is a symlink to the checkout, so finish the job and report what
    // still cannot go.
    let root = Path::new(&removal.path);
    delete_what_can_be_deleted(root);
    if root.symlink_metadata().is_err() {
        return Ok(());
    }
    Err(TrunkError::new(
        Code::WorktreePartlyRemoved,
        format!(
            "the worktree at {} was unregistered but some files could not be deleted: {}",
            removal.path,
            left_behind(root).join(", ")
        ),
    ))
}

/// Check that `hold` is still what the user agreed to remove.
fn ensure_agreed(
    hold: BranchHold,
    branch: &BranchName,
    removal: &WorktreeRemoval,
) -> Result<(), TrunkError> {
    let agreed = |name: &str, path: &str| name == removal.name && path == removal.path;

    match hold {
        BranchHold::Offer { name, path } if agreed(&name, &path) => Ok(()),
        BranchHold::Warn { name, path, .. } if agreed(&name, &path) => {
            if removal.go_ahead {
                return Ok(());
            }

            Err(TrunkError::new(
                Code::WorktreeAtRisk,
                format!("the worktree at {path} may hold work that removing it would lose"),
            ))
        }
        BranchHold::Refuse { paths, reason } => Err(TrunkError::new(
            Code::WorktreeRefused,
            format!(
                "{}, so nothing was removed",
                reason.explain(&paths.join(" and "))
            ),
        )),
        _ => Err(TrunkError::new(
            Code::WorktreeChanged,
            format!("the worktree holding {branch} changed, so nothing was removed"),
        )),
    }
}

/// Unregister the worktree and delete what libgit2 can of it. A failure after it was
/// unregistered is not one here, since what is left of the files is still to be deleted.
fn prune(repo: &Repository, removal: &WorktreeRemoval) -> Result<(), TrunkError> {
    let admin = repo.commondir().join("worktrees").join(&removal.name);
    let pruned = repo.find_worktree(&removal.name).and_then(|worktree| {
        worktree.prune(Some(
            WorktreePruneOptions::new()
                .valid(true)
                .working_tree(true)
                .locked(removal.go_ahead),
        ))
    });

    match pruned {
        Err(error) if admin.exists() => Err(TrunkError::new(
            Code::WorktreeNotRemoved,
            format!(
                "the worktree at {} was not removed: {}",
                removal.path,
                error.message()
            ),
        )),
        _ => Ok(()),
    }
}

/// Delete every entry under `dir`, then `dir`, skipping what cannot be deleted. Symlinks
/// are deleted, never followed.
fn delete_what_can_be_deleted(dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                delete_what_can_be_deleted(&path);
            } else {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
    let _ = std::fs::remove_dir(dir);
}

/// Up to `SHOWN` of the files, and the directories that cannot be read, still under
/// `root`. The walk stops past `SHOWN`, since it runs while the repository's graph waits.
fn left_behind(root: &Path) -> Vec<String> {
    const SHOWN: usize = 10;

    let mut left = Vec::new();
    collect_left_behind(root, SHOWN + 1, &mut left);
    if left.len() > SHOWN {
        left.truncate(SHOWN);
        left.push("and more".to_owned());
    }
    left
}

fn collect_left_behind(dir: &Path, limit: usize, left: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        left.push(dir.display().to_string());
        return;
    };
    for entry in entries.flatten() {
        if left.len() >= limit {
            return;
        }
        let path = entry.path();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            collect_left_behind(&path, limit, left);
        } else {
            left.push(path.display().to_string());
        }
    }
}
