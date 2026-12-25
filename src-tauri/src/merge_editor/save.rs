use std::path::Path;

use trunk_git::blob_reader::WorkingTreeEdit;
use trunk_git::error::{Code, TrunkError};
use trunk_git::{file_mode, staging};

use super::conflict::{MergeAttributes, check_text_sides, merge_revision};
use super::conversions::CleanConversions;
use super::index::{IndexWorkspace, index_lock, stage_entry, stage_error};
use super::mode::mode_to_stage;
use crate::user_git;

/// What the user settled on, tied to the working file and index stages it was built from.
#[derive(Clone, Copy)]
pub struct Draft<'a> {
    pub text: &'a str,
    pub revision: &'a str,
}

/// Write the resolved content over the file and stage it, clearing the conflict.
///
/// # Errors
///
/// Returns `no_workdir` for a bare repository, `not_conflicted` when the index holds
/// no conflict for `file_path`, `delete_conflict` when a side deleted it,
/// `link_conflict` when a side is a link or submodule, `write_error` when the file will
/// not write or sits inside a linked directory, and the git error when the index will
/// not stage.
pub fn save(repo: &git2::Repository, file_path: &str, draft: Draft<'_>) -> Result<(), TrunkError> {
    let workdir = repo
        .workdir()
        .ok_or_else(|| TrunkError::new(Code::NoWorkdir, "Bare repository"))?;
    let index_path = conflicted_index(repo, file_path)?;
    let approved = draft.text.as_bytes();

    let (written, workspace) = trunk_git::write_gate::hold(repo, |repo| {
        let _lock = index_lock(repo, &index_path)?;
        let (working, conflict, revision) = snapshot(repo, file_path)?;
        if revision != draft.revision {
            return Err(WorkingTreeEdit::changed());
        }

        let workspace = IndexWorkspace::beside(&index_path)?;
        working.replace(repo, approved)?;
        Ok((
            revision_of(repo, file_path, approved, &conflict)?,
            workspace,
        ))
    })?;

    let file = WrittenFile {
        path: file_path,
        revision: &written,
    };
    file.stage(repo, &workspace)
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
    revision: &'a str,
}

impl WrittenFile<'_> {
    fn stage(
        &self,
        repo: &git2::Repository,
        workspace: &IndexWorkspace<'_>,
    ) -> Result<(), TrunkError> {
        let index_path = workspace.index;
        let conversions = CleanConversions::read(repo, index_path, [self.path])?;
        let converted = staging::converted(repo, &repo.index()?, &[self.path], user_git::command)?;

        trunk_git::write_gate::hold(repo, |repo| {
            let _lock = index_lock(repo, index_path)?;
            conversions.validate(repo, index_path, &[self.path])?;
            let (working, conflict, revision) = snapshot(repo, self.path)?;
            if revision != self.revision {
                return Err(WorkingTreeEdit::changed());
            }

            let on_disk = file_mode::of_a_file(working.permissions());
            let mode = mode_to_stage(repo, &conflict, on_disk)?;
            workspace.publish(repo, |index| {
                stage_entry(index, self.path, Some((converted[0].id, mode)))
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

fn revision_of(
    repo: &git2::Repository,
    path: &str,
    working: &[u8],
    conflict: &git2::IndexConflict,
) -> Result<String, TrunkError> {
    Ok(merge_revision(
        working,
        conflict,
        MergeAttributes::read(repo, path)?,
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
