mod cleaning;

use std::collections::HashSet;

use git2::{Delta, Index, Repository, Tree};

use super::changed_paths;
use crate::commit::summary;
use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use crate::index_change::change_index_in_turn;
use crate::repository::writing_in_memory;
use crate::staging::restore_staged_paths;
use crate::tree_entry;
use crate::write_gate;
use cleaning::Cleaning;

/// Stash what the index stages over HEAD, then take those changes out of the working tree
/// and the index, leaving every unstaged edit in place.
///
/// # Errors
///
/// Returns `nothing_to_stash` when the index has no staged changes and
/// `cannot_separate_changes` when a file's staged and unstaged edits overlap, both with
/// nothing changed. Returns `stash_incomplete` when the entry was written but the worktree
/// or the index could not be cleaned, and the git error when the signature is unset or the stash will
/// not write.
pub fn save_staged(repo: &Repository, message: &str) -> Result<(), TrunkError> {
    write_gate::hold(repo, |repo| save_what_is_staged(repo, message))
}

/// The entry is written before the worktree is cleaned, so a failure while cleaning leaves
/// the staged work in the entry as well as in the index. Writing the entry last would
/// instead leave it only in the index, over a worktree already reverted, where one ordinary
/// unstage destroys it.
fn save_what_is_staged(repo: &Repository, message: &str) -> Result<(), TrunkError> {
    if repo.is_bare() {
        return Err(TrunkError::new(
            Code::BareRepo,
            "Cannot stash in a bare repository",
        ));
    }

    let head = born_head(repo)?;
    let head_tree = head.peel_to_tree()?;
    let staged_tree = staged_tree(repo, &head_tree)?;
    let staged = repo.diff_tree_to_tree(Some(&head_tree), Some(&staged_tree), None)?;
    let staged = changed_paths(&staged);

    let work = writing_in_memory(repo)?;
    let cleaning = Cleaning::plan(&work, &head_tree, &staged)?;
    write_entry(repo, &head, &staged_tree, message)?;
    cleaning
        .carry_out()
        .and_then(|()| {
            change_index_in_turn(repo, |index| {
                unstage_what_was_stashed(
                    repo,
                    index,
                    Stashed {
                        head: &head_tree,
                        staged: &staged_tree,
                    },
                )
            })
        })
        .map_err(|cause| TrunkError::new(Code::StashIncomplete, incomplete_message(&cause)))
}

/// The two trees a stash of what is staged was made from.
#[derive(Clone, Copy)]
struct Stashed<'a, 'repo> {
    head: &'a Tree<'repo>,
    staged: &'a Tree<'repo>,
}

/// Leaves staged what another git staged since the entry was made.
fn unstage_what_was_stashed(
    repo: &Repository,
    index: &mut Index,
    stashed: Stashed<'_, '_>,
) -> Result<(), TrunkError> {
    let staged = repo.diff_tree_to_index(Some(stashed.head), Some(index), None)?;
    let mut paths = HashSet::new();
    for delta in staged.deltas() {
        let now = delta.new_file();
        let Some(path) = now.path() else {
            continue;
        };

        let unchanged = match (delta.status(), tree_entry::at(stashed.staged, path)?) {
            (Delta::Deleted, stashed) => stashed.is_none(),
            (_, Some(entry)) => entry.id() == now.id() && entry.filemode() == i32::from(now.mode()),
            (_, None) => false,
        };
        if unchanged {
            paths.insert(path);
        }
    }

    restore_staged_paths(index, &staged, &paths)
}

fn born_head(repo: &Repository) -> Result<git2::Reference<'_>, TrunkError> {
    repo.head().map_err(|error| {
        if error.code() == git2::ErrorCode::UnbornBranch {
            return TrunkError::new(
                Code::UnbornBranch,
                "Cannot create a stash before the initial commit.",
            );
        }

        error.into()
    })
}

fn staged_tree<'repo>(
    repo: &'repo Repository,
    head_tree: &Tree,
) -> Result<Tree<'repo>, TrunkError> {
    let mut index = repo.index()?;
    if index.has_conflicts() {
        return Err(TrunkError::new(
            Code::ConflictedIndex,
            "Cannot stash while there are unresolved merge conflicts. Resolve conflicts first.",
        ));
    }

    let staged = index.write_tree()?;
    if staged == head_tree.id() {
        return Err(TrunkError::new(
            Code::NothingToStash,
            "Nothing to stash. Stage changes first.",
        ));
    }

    Ok(repo.find_tree(staged)?)
}

/// The entry git itself writes: a commit of the worktree over HEAD and a commit of the
/// index. Both hold the staged tree, since that is all this stash takes.
fn write_entry(
    repo: &Repository,
    head: &git2::Reference,
    staged_tree: &Tree,
    message: &str,
) -> Result<(), TrunkError> {
    let head_commit = head.peel_to_commit()?;
    let signature = repo.signature()?;
    let branch = if head.is_branch() {
        head.shorthand().unwrap_or("HEAD")
    } else {
        "HEAD"
    };
    let base = format!(
        "{branch}: {} {}",
        CommitId::from(head_commit.id()).short(),
        summary(&head_commit)
    );
    let title = entry_title(
        message,
        &StashedOn {
            branch,
            commit: &base,
        },
    );

    let commit = |message: String, parents: &[&git2::Commit]| {
        repo.commit(None, &signature, &signature, &message, staged_tree, parents)
    };
    let index_commit = commit(format!("index on {base}\n"), &[&head_commit])?;
    let index_commit = repo.find_commit(index_commit)?;
    let entry = commit(format!("{title}\n"), &[&head_commit, &index_commit])?;

    repo.reference_ensure_log("refs/stash")?;
    repo.reference("refs/stash", entry, true, &title)?;
    Ok(())
}

/// Where HEAD was when a stash was made, as git words it.
struct StashedOn<'a> {
    branch: &'a str,
    /// The branch, and the commit's short id and summary.
    commit: &'a str,
}

fn entry_title(message: &str, on: &StashedOn<'_>) -> String {
    let message = message.trim();
    if message.is_empty() {
        format!("WIP on {}", on.commit)
    } else if message.starts_with("On ") || message.starts_with("WIP on ") {
        message.to_owned()
    } else {
        format!("On {}: {message}", on.branch)
    }
}

/// The remedy is deliberately only "fix the cause and stash again": by the time this
/// fires, earlier files in the plan may already be reverted, and their staged content
/// then lives only in the index and this entry. Dropping the entry would put that
/// content one unstage from loss.
fn incomplete_message(cause: &TrunkError) -> String {
    format!(
        "The stash was created and holds your staged changes, but they could not all be taken out of the working tree: {}. Your changes are still staged. Fix the cause, then stash again.",
        cause.message.trim_end_matches('.')
    )
}

#[cfg(test)]
mod tests;
