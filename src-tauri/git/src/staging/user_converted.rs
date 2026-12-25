//! Staging the files only the user's git can convert: those a filter driver such as
//! Git LFS or git-crypt handles, and those kept in another encoding. libgit2 stores
//! their bytes as they are, which puts a file git-crypt hides in the commit in the
//! clear.

use std::ffi::OsStr;
use std::io::{Seek as _, Write as _};
use std::path::Path;
use std::process::Stdio;

use git2::{Index, IndexEntry, Repository};

use crate::error::{Code, TrunkError};
use crate::git_path::{display_git_path, git_path};
use crate::users_git::{self, UsersGit};
use crate::working_text;

/// Whether the working tree holds a file at `path` that only the user's git can convert.
pub(super) fn is_at(repo: &Repository, path: &Path) -> Result<bool, TrunkError> {
    let holds_a_file = repo.workdir().is_some_and(|workdir| {
        workdir
            .join(path)
            .symlink_metadata()
            .is_ok_and(|found| found.is_file())
    });

    Ok(holds_a_file && working_text::needs_users_git(repo, path)?)
}

/// The refusal of an action on some lines of a file the diff shows as the working tree
/// holds it, which are not the lines git would store.
pub(super) fn refuse_lines(repo: &Repository, file_path: &[u8]) -> Result<(), TrunkError> {
    if working_text::needs_users_git(repo, git_path(file_path)?)? {
        return Err(TrunkError::new(
            Code::ConvertedByGit,
            format!(
                "Git converts {} on its way into a commit, so its lines cannot be staged or discarded on their own.",
                display_git_path(file_path).0
            ),
        ));
    }

    Ok(())
}

/// Adds the files at `paths` to `index` as the user's git converts them, or fails when
/// it refuses one. `index` is not written.
///
/// Git writes an index of its own, so what `index` does with every other file, and with
/// a file and a directory at one path, does not depend on which files are converted.
pub(super) fn add(
    repo: &Repository,
    index: &mut Index,
    paths: &[impl AsRef<Path>],
    users_git: UsersGit,
) -> Result<(), TrunkError> {
    for entry in converted(repo, index, paths, users_git)? {
        index.add(&entry)?;
    }

    Ok(())
}

/// What the user's git makes of each file at `paths` as `git add` would, in their order.
/// Each is in the object database and `index` is left as it is.
///
/// It has no deadline, since a large file's filter runs for as long as it needs, as it
/// does in a terminal.
///
/// # Errors
///
/// Returns `stage_failed` when git refuses a file, and the git error when an index will
/// not read or write.
pub fn converted(
    repo: &Repository,
    index: &Index,
    paths: &[impl AsRef<Path>],
    users_git: UsersGit,
) -> Result<Vec<IndexEntry>, TrunkError> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }

    let scratch = tempfile::tempdir().map_err(stage_failed)?;
    let own_index = scratch.path().join("index");
    write_what_conversion_reads(index, &own_index, paths)?;
    update(repo, &own_index, paths, users_git)?;

    let updated = Index::open(&own_index)?;

    paths
        .iter()
        .map(|path| {
            updated
                .get_path(path.as_ref(), 0)
                .ok_or_else(|| stage_failed("git left a file out without saying why"))
        })
        .collect()
}

/// Git reads an attributes file missing from the working tree out of the index, and
/// normalizes no line ending of a file the index already holds with carriage returns. For
/// a conflicted file it looks at our side.
fn write_what_conversion_reads(
    index: &Index,
    own_index: &Path,
    paths: &[impl AsRef<Path>],
) -> Result<(), TrunkError> {
    let mut own = Index::open(own_index)?;
    for entry in index.iter().filter(is_attributes_file) {
        own.add(&entry)?;
    }
    for path in paths {
        for entry in (0..=3).filter_map(|stage| index.get_path(path.as_ref(), stage)) {
            own.add(&entry)?;
        }
    }

    Ok(own.write()?)
}

fn is_attributes_file(entry: &IndexEntry) -> bool {
    entry.path.rsplit(|&byte| byte == b'/').next() == Some(b".gitattributes")
}

fn update(
    repo: &Repository,
    own_index: &Path,
    paths: &[impl AsRef<Path>],
    users_git: UsersGit,
) -> Result<(), TrunkError> {
    let mut list = tempfile::tempfile().map_err(stage_failed)?;
    for path in paths {
        let path: &OsStr = path.as_ref().as_os_str();
        list.write_all(path.as_encoded_bytes())
            .and_then(|()| list.write_all(b"\0"))
            .map_err(stage_failed)?;
    }
    list.rewind().map_err(stage_failed)?;

    let mut git = users_git(repo);
    git.args(["-c", "core.splitIndex=false"])
        .args(["update-index", "--add", "-z", "--stdin"])
        .env("GIT_INDEX_FILE", own_index);
    #[cfg(unix)]
    crate::child::lead_own_session(&mut git);

    let output = users_git::output(&mut git, Stdio::from(list)).map_err(stage_failed)?;
    if output.status.success() {
        Ok(())
    } else {
        Err(stage_failed(users_git::refusal(&output)))
    }
}

fn stage_failed(reason: impl std::fmt::Display) -> TrunkError {
    TrunkError::new(Code::StageFailed, reason.to_string())
}

#[cfg(all(test, unix))]
mod tests;
