//! What removing a linked worktree may lose.

use std::path::Path;

use git2::{Repository, StatusOptions};
use serde::Serialize;
use ts_rs::TS;

use super::read_lossy;
use super::uses::LinkedWorktree;
use crate::git_path::git_path;
use crate::sparse_checkout;

/// Why removing a linked worktree may lose work.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RemovalRisk {
    /// Uncommitted, staged, conflicted or untracked changes.
    Changes,
    /// The status could not be read at all.
    Unchecked,
    Locked {
        reason: Option<String>,
    },
    /// Submodule commits may exist only inside this worktree or its admin entry.
    Submodules,
}

pub fn risks(holder: &LinkedWorktree) -> Vec<RemovalRisk> {
    let mut reasons = Vec::new();

    match Repository::open(&holder.root) {
        Ok(worktree) => {
            reasons.extend(status_risk(&worktree));
            reasons.extend(gitlink_risk(&worktree, &holder.root));
        }
        Err(_) => reasons.push(RemovalRisk::Unchecked),
    }

    let lock = holder.admin.join("locked");
    if lock.symlink_metadata().is_ok() {
        reasons.push(RemovalRisk::Locked {
            reason: read_lossy(&lock)
                .map(|reason| reason.trim().to_owned())
                .filter(|reason| !reason.is_empty()),
        });
    }

    if holder.admin.join("modules").exists() {
        reasons.push(RemovalRisk::Submodules);
    }

    let mut distinct = Vec::new();
    for reason in reasons {
        if !distinct.contains(&reason) {
            distinct.push(reason);
        }
    }
    distinct
}

fn status_risk(worktree: &Repository) -> Option<RemovalRisk> {
    let mut options = StatusOptions::new();
    options
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .include_ignored(false);

    let Ok(statuses) = worktree.statuses(Some(&mut options)) else {
        return Some(RemovalRisk::Unchecked);
    };
    let Ok(index) = worktree.index() else {
        return Some(RemovalRisk::Unchecked);
    };
    statuses
        .iter()
        .any(|entry| !outside_the_sparse_cone(&index, &entry))
        .then_some(RemovalRisk::Changes)
}

fn outside_the_sparse_cone(index: &git2::Index, entry: &git2::StatusEntry) -> bool {
    entry.status() == git2::Status::WT_DELETED
        && git_path(entry.path_bytes()).is_ok_and(|path| sparse_checkout::leaves_out(index, path))
}

/// A gitlink whose directory holds a `.git` keeps commits status reports as clean. An
/// unpopulated gitlink holds none, and git removes such a worktree without force.
fn gitlink_risk(worktree: &Repository, root: &Path) -> Option<RemovalRisk> {
    const GITLINK: u32 = 0o160_000;

    let Ok(index) = worktree.index() else {
        return Some(RemovalRisk::Unchecked);
    };
    let populated = index.iter().any(|entry| {
        entry.mode == GITLINK
            && std::str::from_utf8(&entry.path).map_or(true, |path| {
                root.join(path).join(".git").symlink_metadata().is_ok()
            })
    });
    populated.then_some(RemovalRisk::Submodules)
}
