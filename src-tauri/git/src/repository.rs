use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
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

/// Whether the worktree holds conflicted paths.
///
/// A pull whose autostash restore conflicts exits 0, leaves no rebase directory, and
/// reads `repo.state() == Clean`, so the unmerged paths are the only evidence the pull
/// did not finish the job.
///
/// # Errors
///
/// Returns the git error when the index will not read.
pub fn has_unmerged_paths(repo: &git2::Repository) -> Result<bool, TrunkError> {
    let mut index = repo.index()?;
    index.read(false)?;

    Ok(index.has_conflicts())
}

/// HEAD's commit, when it is still `expected`, the commit the user acted on.
///
/// An action that waited its turn behind another writer runs on whatever that
/// writer left, so an action aimed at HEAD itself checks here, under its hold,
/// that HEAD is still the commit the user saw.
///
/// # Errors
///
/// Returns the git error when HEAD will not read, which is not the same as HEAD having moved.
pub fn head_if_still(
    repo: &git2::Repository,
    expected: CommitId,
) -> Result<Option<git2::Commit<'_>>, TrunkError> {
    let head = repo.head()?.peel_to_commit()?;

    Ok((head.id() == expected.oid()).then_some(head))
}

/// The name the repository's commits are signed with, `user.name` read
/// through its whole config chain, or `None` when no level sets it. The review
/// shows the reviewer's initials from it.
///
/// # Errors
///
/// Returns the git error when the config will not load.
pub fn user_name(repo: &git2::Repository) -> Result<Option<String>, TrunkError> {
    let config = repo.config()?.snapshot()?;
    match config.get_str("user.name") {
        Ok(name) => Ok(Some(name.to_owned())),
        Err(error) if error.code() == git2::ErrorCode::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// HEAD's commit as a full id, or `None` when HEAD cannot be read as a commit, an unborn
/// one included.
///
/// A pending redo names the position it belongs on. Comparing it against this is
/// what stops the redo being replayed onto history it does not describe.
#[must_use]
pub fn head_commit(repo: &git2::Repository) -> Option<CommitId> {
    repo.head()
        .and_then(|head| head.peel_to_commit())
        .ok()
        .map(|commit| commit.id().into())
}

/// Where HEAD points, or `None` while it names a branch with no commit yet.
pub(crate) fn head_target(repo: &git2::Repository) -> Result<Option<CommitId>, TrunkError> {
    match repo.head() {
        Ok(head) => Ok(head.target().map(CommitId::from)),
        Err(error) if error.code() == git2::ErrorCode::UnbornBranch => Ok(None),
        Err(error) => Err(error.into()),
    }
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
        .map_err(|e| TrunkError::new(Code::NotAGitRepo, e.message().to_owned()))?;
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
