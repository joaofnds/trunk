//! What the user's git stores for a file, which its clean filters and working-tree
//! encoding decide.

use std::io::{self, Seek, Write};
use std::path::Path;
use std::time::Duration;

use trunk_git::error::{Code, TrunkError};

use super::index::stage_error;
use crate::user_git::{UserGit, refusal};

mod conversions;

pub(super) use conversions::CleanConversions;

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
    let output = tauri::async_runtime::block_on(bounded_output(git)).map_err(stage_error)?;
    if !output.status.success() {
        return Err(stage_error(refusal(&output)));
    }

    let oid = git2::Oid::from_str(
        std::str::from_utf8(&output.stdout)
            .map_err(stage_error)?
            .trim(),
    )
    .map_err(stage_error)?;
    Ok(repo.find_blob(oid)?.id())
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

async fn bounded_output(git: UserGit) -> io::Result<std::process::Output> {
    git.spawn()?.wait_bounded(Duration::from_secs(30)).await
}
