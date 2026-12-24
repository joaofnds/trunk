use std::path::{Path, PathBuf};

use git2::Repository;

use super::read_lossy;
use crate::error::{Code, TrunkError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BranchUse {
    CheckedOut,
    Rebasing,
    /// Named in a `rebase --update-refs` todo, which moves it when the rebase finishes.
    MovedByRebase,
    Bisecting,
}

/// # Errors
///
/// Returns `io_error` when a file that would name one is there and will not read.
pub(crate) fn branches_used(git_dir: &Path) -> Result<Vec<(BranchUse, Vec<u8>)>, TrunkError> {
    let mut used = Vec::new();

    if let Some(name) = read_trimmed(&git_dir.join("HEAD"))?.and_then(|head| {
        head.strip_prefix(b"ref:")
            .map(|name| name.trim_ascii().to_vec())
    }) {
        used.push((BranchUse::CheckedOut, name));
    }

    for rebase in ["rebase-merge", "rebase-apply"] {
        if let Some(name) = read_trimmed(&git_dir.join(rebase).join("head-name"))?
            .filter(|name| name.starts_with(b"refs/"))
        {
            used.push((BranchUse::Rebasing, name));
        }
    }

    if let Some(update_refs) = read_trimmed(&git_dir.join("rebase-merge").join("update-refs"))? {
        // Each ref takes three lines: its name, then its oid before and after the rebase.
        for name in update_refs.split(|byte| *byte == b'\n').step_by(3) {
            used.push((BranchUse::MovedByRebase, name.trim_ascii().to_vec()));
        }
    }

    if let Some(start) = read_trimmed(&git_dir.join("BISECT_START"))? {
        used.push((BranchUse::Bisecting, [b"refs/heads/", &start[..]].concat()));
    }

    Ok(used)
}

fn read_trimmed(path: &Path) -> Result<Option<Vec<u8>>, TrunkError> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes.trim_ascii().to_vec())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(TrunkError::new(
            Code::IoError,
            format!(
                "{}, which says what a worktree uses, will not read: {error}",
                path.display()
            ),
        )),
    }
}

pub(crate) struct LinkedWorktree {
    pub name: String,
    pub admin: PathBuf,
    /// Prune deletes this path's parent.
    gitfile: PathBuf,
    pub root: PathBuf,
    pub missing: bool,
}

pub(super) struct User {
    pub worktree: Worktree,
    pub uses: Vec<BranchUse>,
}

pub(super) enum Worktree {
    Main { git_dir: PathBuf, root: PathBuf },
    Linked(LinkedWorktree),
}

impl Worktree {
    pub(super) fn git_dir(&self) -> &Path {
        match self {
            Self::Main { git_dir, .. } => git_dir,
            Self::Linked(linked) => &linked.admin,
        }
    }

    pub(super) fn root(&self) -> &Path {
        match self {
            Self::Main { root, .. } => root,
            Self::Linked(linked) => &linked.root,
        }
    }
}

pub(super) fn users(repo: &Repository, target: &str) -> Result<Vec<User>, TrunkError> {
    let common = repo.commondir();
    let mut found = Vec::new();

    let uses = uses_of(common, target)?;
    if !uses.is_empty()
        && let Some(workdir) = Repository::open(common)?.workdir()
    {
        found.push(User {
            worktree: Worktree::Main {
                git_dir: common.to_path_buf(),
                root: resolve_what_exists(workdir),
            },
            uses,
        });
    }

    for name in repo
        .worktrees()?
        .iter()
        .filter_map(|name| name.ok().flatten())
    {
        let admin = common.join("worktrees").join(name);
        let uses = uses_of(&admin, target)?;
        if uses.is_empty() {
            continue;
        }

        if let Some(linked) = linked(name, admin)? {
            found.push(User {
                worktree: Worktree::Linked(linked),
                uses,
            });
        }
    }

    Ok(found)
}

fn uses_of(git_dir: &Path, target: &str) -> Result<Vec<BranchUse>, TrunkError> {
    let uses = branches_used(git_dir)?
        .into_iter()
        .filter(|(_, name)| name.as_slice() == target.as_bytes())
        .map(|(how, _)| how)
        .collect();

    Ok(uses)
}

fn linked(name: &str, admin: PathBuf) -> Result<Option<LinkedWorktree>, TrunkError> {
    let Some(gitfile) = recorded_gitfile(&admin)? else {
        return Ok(None);
    };
    let Some(recorded) = gitfile.parent() else {
        return Ok(None);
    };

    let resolved = recorded.canonicalize();
    let missing = resolved.is_err();
    let root = resolved.unwrap_or_else(|_| resolve_what_exists(recorded));

    Ok(Some(LinkedWorktree {
        name: name.to_owned(),
        admin,
        gitfile,
        root,
        missing,
    }))
}

/// Git names a worktree whose directory is gone by its longest existing prefix,
/// resolved.
fn resolve_what_exists(path: &Path) -> PathBuf {
    for existing in path.ancestors() {
        if let (Ok(resolved), Ok(rest)) = (existing.canonicalize(), path.strip_prefix(existing)) {
            return resolved.components().chain(rest.components()).collect();
        }
    }
    path.to_path_buf()
}

fn recorded_gitfile(admin: &Path) -> Result<Option<PathBuf>, TrunkError> {
    let recorded = read_trimmed(&admin.join("gitdir"))?;

    Ok(recorded.map(|path| admin.join(&*String::from_utf8_lossy(&path))))
}

/// Git checks this before it removes a worktree. libgit2 checks only that the paths
/// exist.
pub(crate) fn points_back(holder: &LinkedWorktree) -> bool {
    if holder.gitfile.file_name() != Some(".git".as_ref()) {
        return false;
    }
    let Some(contents) = read_lossy(&holder.gitfile) else {
        return false;
    };
    let Some(target) = contents.strip_prefix("gitdir:") else {
        return false;
    };

    let target = holder.root.join(target.trim());
    match (target.canonicalize(), holder.admin.canonicalize()) {
        (Ok(target), Ok(admin)) => target == admin,
        _ => false,
    }
}
