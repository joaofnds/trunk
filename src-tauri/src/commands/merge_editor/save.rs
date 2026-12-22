use std::path::Path;

use tauri::{AppHandle, Runtime};
use trunk_git::blob_reader::WorkingTreeEdit;
use trunk_git::error::{Code, TrunkError};

use super::clean::{CleanConversions, clean_blob};
use super::conflict::{
    check_text_sides, conflict_marker_size, git_merges_text, merge_revision, sides_with_text,
};
use super::index::{index_lock, index_workspace, stage_entry, stage_error, write_index};
use super::on_repository;
use crate::state::OpenRepos;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn save_merge_result<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    content: String,
    expected_revision: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change_files(&activity, &app, path, move |repos, path| {
        save_merge_result_inner(path, &file_path, &content, &expected_revision, repos)
    })
    .await
}

/// Write the resolved content over the file and stage it, clearing the conflict.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `no_workdir` for a
/// bare repository, `not_conflicted` when the index holds no conflict for
/// `file_path`, `delete_conflict` when a side deleted it, `link_conflict` when a side
/// is a link or submodule, `write_error` when the file will not write or sits inside
/// a linked directory, and the git error when the index will not stage.
pub fn save_merge_result_inner(
    path: &str,
    file_path: &str,
    content: &str,
    expected_revision: &str,
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    let repo = state_map.open(path)?;
    let workdir = repo
        .workdir()
        .ok_or_else(|| TrunkError::new(Code::NoWorkdir, "Bare repository"))?;
    let index_path = conflicted_index(&repo, file_path)?;
    let approved = content.as_bytes();

    let (written, workspace) = trunk_git::write_gate::hold(&repo, |repo| {
        let _lock = index_lock(repo, &index_path)?;
        let (working, conflict, revision) = snapshot(repo, file_path)?;
        if revision != expected_revision {
            return Err(WorkingTreeEdit::changed());
        }

        let workspace = index_workspace(&index_path)?;
        working.replace(repo, approved)?;
        Ok((
            revision_of(repo, file_path, approved, &conflict)?,
            workspace,
        ))
    })?;

    let file = WrittenFile {
        path: file_path,
        content: approved,
        revision: &written,
    };
    file.stage(&repo, &index_path, workspace.as_ref())
        .map_err(|error| file.explain(workdir, error))
}

fn conflicted_index(repo: &git2::Repository, path: &str) -> Result<std::path::PathBuf, TrunkError> {
    let index = repo
        .index()?
        .path()
        .ok_or_else(|| stage_error("The repository index has no path."))?
        .to_owned();

    if index.exists() {
        Ok(index)
    } else {
        Err(TrunkError::new(
            Code::NotConflicted,
            format!("File not in conflict: {path}"),
        ))
    }
}

/// The resolution as it now stands in the working tree, still conflicted in the index.
struct WrittenFile<'a> {
    path: &'a str,
    content: &'a [u8],
    revision: &'a str,
}

impl WrittenFile<'_> {
    fn stage(
        &self,
        repo: &git2::Repository,
        index_path: &Path,
        workspace: &Path,
    ) -> Result<(), TrunkError> {
        let conversions = CleanConversions::read(repo, index_path, [self.path])?;
        let id = clean_blob(repo, index_path, self.path, self.content)?;

        trunk_git::write_gate::hold(repo, |repo| {
            let _lock = index_lock(repo, index_path)?;
            conversions.validate(repo, index_path, &[self.path])?;
            let (working, conflict, revision) = snapshot(repo, self.path)?;
            if revision != self.revision {
                return Err(WorkingTreeEdit::changed());
            }

            let mode = mode_to_stage(repo, &working, &conflict, self.path)?;
            write_index(repo, index_path, workspace, |index| {
                stage_entry(index, self.path, Some((id, mode)))
            })
        })
    }

    /// Tells a retry apart from a file that moved on: `error` carries the revision on
    /// disk while the file is still the one written here.
    fn explain(&self, workdir: &Path, mut error: TrunkError) -> TrunkError {
        if error.code == Code::ConflictChanged || error.code == Code::NotConflicted {
            return error;
        }

        let current = git2::Repository::open(workdir)
            .map_err(TrunkError::from)
            .and_then(|repo| snapshot(&repo, self.path).map(|(_, _, revision)| revision));
        match current {
            Ok(revision) if revision == self.revision => {
                error.working_revision = Some(revision);
                error
            }
            Ok(_) => WorkingTreeEdit::changed(),
            Err(current) => current,
        }
    }
}

fn mode_to_stage(
    repo: &git2::Repository,
    working: &WorkingTreeEdit<'_>,
    conflict: &git2::IndexConflict,
    path: &str,
) -> Result<u32, TrunkError> {
    let (ours, _) = sides_with_text(conflict, path)?;
    let tracks_executable_bit = repo.config()?.get_bool("core.filemode").unwrap_or(true);

    Ok(match (tracks_executable_bit, working.executable()) {
        (false, _) => ours.mode,
        (true, true) => 0o100_755,
        (true, false) => 0o100_644,
    })
}

fn revision_of(
    repo: &git2::Repository,
    path: &str,
    working: &[u8],
    conflict: &git2::IndexConflict,
) -> Result<String, TrunkError> {
    Ok(merge_revision(
        working,
        conflict,
        conflict_marker_size(repo, path)?,
        git_merges_text(repo, path)?,
    )?)
}

fn snapshot<'a>(
    repo: &git2::Repository,
    path: &'a str,
) -> Result<(WorkingTreeEdit<'a>, git2::IndexConflict, String), TrunkError> {
    let conflict = check_text_sides(repo, path)?;
    let working = WorkingTreeEdit::open(repo, path).map_err(|_| WorkingTreeEdit::changed())?;
    let revision = revision_of(repo, path, working.bytes(), &conflict)?;
    Ok((working, conflict, revision))
}
