use crate::error::TrunkError;
use crate::types::{RefLabel, RefType};
use std::collections::HashMap;

/// The readable label for a path git holds and, when the label needs escapes, the
/// original name.
#[must_use]
pub fn display_git_path(bytes: &[u8]) -> (String, Option<Vec<u8>>) {
    std::str::from_utf8(bytes).map_or_else(
        |_| (bytes.escape_ascii().to_string(), Some(bytes.to_vec())),
        |text| (text.to_owned(), None),
    )
}

/// An object recorded from Git has no worktree stat information.
#[must_use]
pub fn index_entry(path: &[u8], id: git2::Oid, mode: u32) -> git2::IndexEntry {
    git2::IndexEntry {
        id,
        mode,
        path: path.to_vec(),
        ctime: git2::IndexTime::new(0, 0),
        mtime: git2::IndexTime::new(0, 0),
        dev: 0,
        ino: 0,
        uid: 0,
        gid: 0,
        file_size: 0,
        flags: 0,
        flags_extended: 0,
    }
}

/// Returns true if the repo has any tracked modifications that would block checkout.
/// Untracked files (`WT_NEW`) are deliberately excluded — git allows checkout with untracked files.
///
/// # Errors
///
/// Returns the git error when the status walk fails.
pub fn is_repo_dirty(repo: &git2::Repository) -> Result<bool, git2::Error> {
    use git2::{Status, StatusOptions};
    let mut opts = StatusOptions::new();
    opts.include_untracked(false).include_ignored(false);

    let dirty_flags = Status::INDEX_NEW
        | Status::INDEX_MODIFIED
        | Status::INDEX_DELETED
        | Status::INDEX_RENAMED
        | Status::INDEX_TYPECHANGE
        | Status::WT_MODIFIED
        | Status::WT_DELETED
        | Status::WT_RENAMED
        | Status::WT_TYPECHANGE;

    let statuses = repo.statuses(Some(&mut opts))?;
    Ok(statuses.iter().any(|s| s.status().intersects(dirty_flags)))
}

/// Whether the worktree holds conflicted paths.
///
/// A pull whose autostash restore conflicts exits 0, leaves no rebase directory, and
/// reads `repo.state() == Clean`, so the unmerged paths are the only evidence the pull
/// did not finish the job.
///
/// # Errors
///
/// Returns the git error when the status walk fails.
pub fn has_unmerged_paths(repo: &git2::Repository) -> Result<bool, TrunkError> {
    let statuses = repo.statuses(None).map_err(TrunkError::from)?;
    Ok(statuses
        .iter()
        .any(|s| s.status().contains(git2::Status::CONFLICTED)))
}

/// Where the stash entry `oid` sits in the stash list now, or `None` when it is gone.
///
/// # Errors
///
/// Returns the git error when the stash list cannot be read.
pub fn stash_position(
    repo: &mut git2::Repository,
    oid: git2::Oid,
) -> Result<Option<usize>, git2::Error> {
    let mut found = None;
    repo.stash_foreach(|idx, _, stash_oid| {
        if *stash_oid == oid {
            found = Some(idx);
            return false;
        }
        true
    })?;
    Ok(found)
}

/// Whether the repository is mid-operation for the purposes of a guard that must not
/// let history be rewritten underneath it.
///
/// `repo.state()` alone is insufficient: a conflicted stash or autostash restore leaves
/// unmerged paths while it reads `Clean`.
///
/// # Errors
///
/// Returns the git error when the status walk fails.
pub fn is_mid_operation(repo: &git2::Repository) -> Result<bool, TrunkError> {
    Ok(repo.state() != git2::RepositoryState::Clean || has_unmerged_paths(repo)?)
}

/// Check that `path` is a repository this build can open.
///
/// # Errors
///
/// Returns `not_a_git_repo` carrying git's own message when it is not.
pub fn validate_and_open(path: &std::path::Path) -> Result<(), TrunkError> {
    git2::Repository::open(path)
        .map_err(|e| TrunkError::new("not_a_git_repo", e.message().to_owned()))?;
    Ok(())
}

/// The working tree a folder lies inside, found as git finds it from there, and
/// `None` when the folder is a repository's root itself or lies in no repository.
///
/// The tree is named through the folder's own path where one of its parents is the
/// tree, so a repository the user reached through a link opens under the path they
/// already know it by.
#[must_use]
pub fn enclosing_repository(path: &std::path::Path) -> Option<std::path::PathBuf> {
    let repo = git2::Repository::discover(path).ok()?;
    let root = std::fs::canonicalize(repo.workdir()?).ok()?;
    let folder = std::fs::canonicalize(path).ok()?;
    if root == folder {
        return None;
    }

    let as_reached = path
        .ancestors()
        .skip(1)
        .find(|parent| std::fs::canonicalize(parent).is_ok_and(|parent| parent == root));
    Some(as_reached.map_or(root, std::path::Path::to_path_buf))
}

pub fn build_ref_map(repo: &mut git2::Repository) -> HashMap<git2::Oid, Vec<RefLabel>> {
    let mut map: HashMap<git2::Oid, Vec<RefLabel>> = HashMap::new();

    // Use the symbolic HEAD ref name (e.g. "refs/heads/main") to identify the
    // checked-out branch. OID comparison alone is wrong when multiple branches
    // point to the same commit.
    let head_ref_name = repo
        .head()
        .ok()
        .and_then(|h| h.resolve().ok())
        .map(|r| r.name_bytes().to_vec());

    if let Ok(refs) = repo.references() {
        for reference in refs.flatten() {
            let Some(raw_oid) = reference.target() else {
                continue;
            };

            let ref_type = if reference.is_branch() && !reference.is_remote() {
                RefType::LocalBranch
            } else if reference.is_remote() {
                RefType::RemoteBranch
            } else if reference.is_tag() {
                RefType::Tag
            } else {
                continue;
            };

            // For annotated tags, peel to the underlying commit OID
            let oid = if matches!(ref_type, RefType::Tag) {
                reference.peel_to_commit().map_or(raw_oid, |c| c.id())
            } else {
                raw_oid
            };

            let name = String::from_utf8_lossy(reference.name_bytes()).into_owned();
            let short_name = String::from_utf8_lossy(reference.shorthand_bytes()).into_owned();
            let is_head = matches!(ref_type, RefType::LocalBranch)
                && head_ref_name.as_deref() == Some(reference.name_bytes());

            map.entry(oid).or_default().push(RefLabel {
                name,
                short_name,
                ref_type,
                is_head,
                color_index: 0,
            });
        }
    }

    let _ = repo.stash_foreach(|_idx, name, oid| {
        map.entry(*oid).or_default().push(RefLabel {
            name: name.to_owned(),
            short_name: "stash".to_owned(),
            ref_type: RefType::Stash,
            is_head: false,
            color_index: 0,
        });
        true
    });

    map
}
