//! Which worktree holds a branch, and what removing a linked one would lose.

mod removal;
mod risk;
mod uses;

use std::path::{Path, PathBuf};

use git2::Repository;
use serde::Serialize;
use ts_rs::TS;

pub use removal::WorktreeRemoval;
pub use removal::remove;
pub use risk::RemovalRisk;
use risk::risks;
pub(crate) use uses::branches_used;
use uses::{BranchUse, LinkedWorktree, User, Worktree, points_back, users};

use crate::branch_name::BranchName;
use crate::error::{Code, TrunkError};

/// What deleting a local branch would have to do about the worktree holding it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BranchHold {
    NotHeld,
    Offer {
        name: String,
        path: String,
    },
    Warn {
        name: String,
        path: String,
        reasons: Vec<RemovalRisk>,
    },
    /// Removing would be wrong whatever the user agrees to, so nothing is offered.
    Refuse {
        paths: Vec<String>,
        reason: Refusal,
    },
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, TS)]
#[ts(rename = "HoldRefusal")]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// The worktree's `.git` file does not point back at its admin entry, so the
    /// directory is not this worktree. Git refuses this even with `--force --force`.
    Mismatched,
    SeveralHolders,
    /// The tab's watcher and any remote operation it runs live on this directory.
    OpenInTab,
    /// The main worktree has it checked out, and Trunk never removes the main worktree.
    CheckedOut,
    /// Deleting the branch under a rebase makes `git rebase --continue` fail.
    Rebasing,
    /// `git bisect reset` checks the branch out again when the bisect ends.
    Bisecting,
    /// Git still counts the branch as used by a worktree whose directory is gone, as when
    /// it sits on an unmounted drive.
    Missing,
}

impl Refusal {
    fn explain(self, paths: &str) -> String {
        match self {
            Self::Mismatched => {
                format!("the worktree at {paths} does not point back at this repository")
            }
            Self::SeveralHolders => {
                format!("the worktrees at {paths} all use the branch")
            }
            Self::OpenInTab => {
                format!("the worktree at {paths} is open in a tab: close it, then delete again")
            }
            Self::CheckedOut => format!("the worktree at {paths} has the branch checked out"),
            Self::Rebasing => format!("the worktree at {paths} is rebasing the branch"),
            Self::Bisecting => format!("the worktree at {paths} is bisecting from the branch"),
            Self::Missing => format!("the worktree at {paths}, which uses the branch, is missing"),
        }
    }
}

/// Find which worktrees use `branch`, the tab's own included.
///
/// When one linked worktree has it checked out, also find whether removing that worktree
/// would free it, and what removing it would lose. `open_tabs` are the locations of the
/// repositories open in Trunk.
///
/// # Errors
///
/// Returns the git error when the repository's worktrees will not list.
pub fn assess(
    repo: &Repository,
    branch: &BranchName,
    open_tabs: &[PathBuf],
) -> Result<BranchHold, TrunkError> {
    let mut users = users(repo, &branch.ref_name())?;
    if users.len() > 1 {
        let mut paths: Vec<String> = users
            .iter()
            .map(|user| user.worktree.root().display().to_string())
            .collect();
        paths.sort();
        return Ok(BranchHold::Refuse {
            paths,
            reason: Refusal::SeveralHolders,
        });
    }
    let Some(user) = users.pop() else {
        return Ok(BranchHold::NotHeld);
    };

    let path = user.worktree.root().display().to_string();
    let holder = match removable(&user, open_tabs) {
        Ok(holder) => holder,
        Err(reason) => {
            return Ok(BranchHold::Refuse {
                paths: vec![path],
                reason,
            });
        }
    };

    let reasons = risks(holder);
    let name = holder.name.clone();
    if reasons.is_empty() {
        Ok(BranchHold::Offer { name, path })
    } else {
        Ok(BranchHold::Warn {
            name,
            path,
            reasons,
        })
    }
}

/// The linked worktree whose removal would free the branch `user` holds, or why
/// removing it would be wrong whatever the user agrees to.
fn removable<'a>(user: &'a User, open_tabs: &[PathBuf]) -> Result<&'a LinkedWorktree, Refusal> {
    let rebasing = user
        .uses
        .iter()
        .any(|how| matches!(how, BranchUse::Rebasing | BranchUse::MovedByRebase));
    if rebasing {
        return Err(Refusal::Rebasing);
    }
    if user.uses.contains(&BranchUse::Bisecting) {
        return Err(Refusal::Bisecting);
    }

    let Worktree::Linked(holder) = &user.worktree else {
        return Err(Refusal::CheckedOut);
    };
    if holder.missing {
        Err(Refusal::Missing)
    } else if !points_back(holder) {
        Err(Refusal::Mismatched)
    } else if open_tabs.iter().any(|tab| tab.starts_with(&holder.root)) {
        Err(Refusal::OpenInTab)
    } else {
        Ok(holder)
    }
}

/// The worktree, other than `repo`'s own, that has `branch` checked out, under a
/// rebase or under a bisect, since git will not check out a branch another worktree
/// uses in any of those ways.
///
/// # Errors
///
/// Returns the git error when the repository's worktrees will not list.
pub(crate) fn held_elsewhere(
    repo: &Repository,
    branch: &BranchName,
) -> Result<Option<PathBuf>, TrunkError> {
    let own = repo.path().canonicalize().ok();

    Ok(users(repo, &branch.ref_name())?
        .into_iter()
        .find(|user| user.worktree.git_dir().canonicalize().ok() != own)
        .map(|user| user.worktree.root().to_path_buf()))
}

/// Check that no worktree uses `branch`, as when the user was asked to delete it.
///
/// # Errors
///
/// Returns `worktree_changed` when a worktree uses the branch, so the user is asked
/// again, and the git error when the repository's worktrees will not list.
pub(crate) fn ensure_not_held(
    repo: &Repository,
    branch: &BranchName,
    open_tabs: &[PathBuf],
) -> Result<(), TrunkError> {
    match assess(repo, branch, open_tabs)? {
        BranchHold::NotHeld => Ok(()),
        _ => Err(TrunkError::new(
            Code::WorktreeChanged,
            format!("a worktree now uses {branch}, so nothing was deleted"),
        )),
    }
}

fn read_lossy(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}
