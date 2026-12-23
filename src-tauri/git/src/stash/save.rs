mod cleaning;
mod step;

use std::io;

use crate::commit::summary;
use crate::error::{Code, TrunkError};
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
/// could not be cleaned, and the git error when the signature is unset or the stash will
/// not write.
pub fn save_staged(repo: &git2::Repository, message: &str) -> Result<(), TrunkError> {
    write_gate::hold(repo, |repo| save_what_is_staged(repo, message))
}

/// The entry is written before the worktree is cleaned, so a failure while cleaning leaves
/// the staged work in the entry as well as in the index. Writing the entry last would
/// instead leave it only in the index, over a worktree already reverted, where one ordinary
/// unstage destroys it.
fn save_what_is_staged(repo: &git2::Repository, message: &str) -> Result<(), TrunkError> {
    let workdir = repo
        .workdir()
        .ok_or_else(|| TrunkError::new(Code::BareRepo, "Cannot stash in a bare repository"))?;
    let head = born_head(repo)?;
    let head_tree = head.peel_to_tree()?;
    let mut index = repo.index()?;
    let staged_tree = staged_tree(repo, &mut index, &head_tree)?;

    let cleaning = Cleaning {
        repo,
        workdir,
        index: &index,
        head_tree: &head_tree,
    };
    let steps = cleaning.plan()?;
    write_entry(repo, &head, &staged_tree, message)?;
    for step in steps {
        step.carry_out(workdir)
            .map_err(|cause| TrunkError::new(Code::StashIncomplete, incomplete_message(&cause)))?;
    }

    index.read_tree(&head_tree)?;
    Ok(index.write()?)
}

fn born_head(repo: &git2::Repository) -> Result<git2::Reference<'_>, TrunkError> {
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
    repo: &'repo git2::Repository,
    index: &mut git2::Index,
    head_tree: &git2::Tree,
) -> Result<git2::Tree<'repo>, TrunkError> {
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
    repo: &git2::Repository,
    head: &git2::Reference,
    staged_tree: &git2::Tree,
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
        "{branch}: {:.7} {}",
        head_commit.id().to_string(),
        summary(&head_commit)
    );
    let title = entry_title(message, branch, &base);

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

fn entry_title(message: &str, branch: &str, base: &str) -> String {
    let message = message.trim();
    if message.is_empty() {
        format!("WIP on {base}")
    } else if message.starts_with("On ") || message.starts_with("WIP on ") {
        message.to_owned()
    } else {
        format!("On {branch}: {message}")
    }
}

/// The remedy is deliberately only "fix the cause and stash again": by the time this
/// fires, earlier files in the plan may already be reverted, and their staged content
/// then lives only in the index and this entry. Dropping the entry would put that
/// content one unstage from loss.
fn incomplete_message(cause: &io::Error) -> String {
    format!(
        "The stash was created and holds your staged changes, but the working tree could not be cleaned: {cause}. Your changes are still staged. Fix the cause, then stash again."
    )
}
