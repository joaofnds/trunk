//! What the user's git stores for a file, which its clean filters and working-tree
//! encoding decide.

use std::io::{ErrorKind, Seek, Write};
use std::path::Path;
use std::process::Output;
use std::time::Duration;

use trunk_git::error::{Code, TrunkError};
use trunk_git::object_id::ObjectId;

use super::index::stage_error;
use crate::user_git::{UserGit, refusal};

mod conversions;

pub(super) use conversions::CleanConversions;

const DEADLINE: Duration = Duration::from_secs(30);

/// Configured clean filters and working-tree encodings belong to the user's Git.
pub(super) fn clean_blob(
    repo: &git2::Repository,
    index: &Path,
    path: &str,
    content: &[u8],
) -> Result<git2::Oid, TrunkError> {
    let mut input = tempfile::tempfile().map_err(stage_error)?;
    input.write_all(content).map_err(stage_error)?;
    input.rewind().map_err(stage_error)?;
    let mut git = path_git(repo, index)?;
    git.args(["hash-object", "-w", "--stdin", "--path", path])
        .stdin(input.into());
    let output = tauri::async_runtime::block_on(output_within(
        DEADLINE,
        git,
        "Git's clean filter timed out.",
    ))?;
    if !output.status.success() {
        return Err(stage_error(refusal(&output)));
    }

    let written: ObjectId = std::str::from_utf8(&output.stdout)
        .map_err(stage_error)?
        .trim()
        .parse()
        .map_err(stage_error)?;

    Ok(repo.find_blob(written.oid())?.id())
}

fn path_git(repo: &git2::Repository, index: &Path) -> Result<UserGit, TrunkError> {
    let workdir = repo
        .workdir()
        .ok_or_else(|| TrunkError::new(Code::NoWorkdir, "Bare repository"))?;
    let mut git = UserGit::in_dir(workdir);
    git.env("GIT_DIR", repo.path())
        .env("GIT_WORK_TREE", workdir)
        .env("GIT_INDEX_FILE", index);

    Ok(git)
}

/// What `git` printed, unless it runs past `deadline`, which stops it and fails with
/// `timed_out`.
async fn output_within(
    deadline: Duration,
    git: UserGit,
    timed_out: &str,
) -> Result<Output, TrunkError> {
    git.spawn()
        .map_err(stage_error)?
        .wait_bounded(deadline)
        .await
        .map_err(|error| match error.kind() {
            ErrorKind::TimedOut => stage_error(timed_out),
            _ => stage_error(error),
        })
}
