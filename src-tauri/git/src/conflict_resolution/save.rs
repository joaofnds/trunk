use std::path::Path;

use super::conflict::{MergeAttributes, check_text_sides, merge_revision};
use super::index::stage_entry;
use super::mode::mode_to_stage;
use crate::error::{Code, TrunkError};
use crate::git_path::GitPath;
use crate::git_process::UsersGit;
use crate::index_change::change_index;
use crate::working_tree_file::WorkingTreeEdit;
use crate::{file_mode, staging, write_gate};

#[derive(Clone, Copy)]
pub struct Draft<'a> {
    pub text: &'a str,
    pub revision: &'a str,
}

/// # Errors
///
/// Returns `bare_repo` for a bare repository, `not_conflicted` when the index holds
/// no conflict for `file_path`, `delete_conflict` when a side deleted it,
/// `link_conflict` when a side is a link or submodule, `conflict_changed` when the file
/// or the conflict is not what `draft` was made from, and `write_error` when the file
/// will not take the text. Any other error is why the written file could not be staged,
/// and carries the `working_revision` a retry starts from.
pub fn save(
    repo: &git2::Repository,
    file_path: &GitPath,
    draft: Draft<'_>,
    users_git: UsersGit,
) -> Result<(), TrunkError> {
    let workdir = repo
        .workdir()
        .ok_or_else(|| TrunkError::new(Code::BareRepo, "Bare repository"))?;
    let approved = draft.text.as_bytes();

    let written = write_gate::hold(repo, |repo| {
        let (working, conflict, revision) = open_text(repo, file_path)?;
        if revision != draft.revision {
            return Err(WorkingTreeEdit::conflict_changed());
        }

        working.overwrite(approved)?;

        revision_of(repo, file_path, approved, &conflict)
    })?;

    let file = WrittenFile {
        path: file_path,
        revision: &written,
    };

    file.stage(repo, users_git)
        .map_err(|error| file.explain(workdir, error))
}

struct WrittenFile<'a> {
    path: &'a GitPath,
    revision: &'a str,
}

impl WrittenFile<'_> {
    fn stage(&self, repo: &git2::Repository, users_git: UsersGit) -> Result<(), TrunkError> {
        let converted =
            staging::converted(repo, &repo.index()?, &[self.path.as_path()?], users_git)?;

        change_index(repo, |index| {
            let (working, conflict, revision) = open_text(repo, self.path)?;
            if revision != self.revision {
                return Err(WorkingTreeEdit::conflict_changed());
            }

            let on_disk = file_mode::of_a_file(working.permissions());
            let mode = mode_to_stage(repo, &conflict, on_disk)?;

            stage_entry(index, self.path, Some((converted[0].id, mode)))
        })
    }

    /// `error` carries the revision on disk while the file is still the one written here,
    /// which tells a retry from a file that moved on.
    fn explain(&self, workdir: &Path, mut error: TrunkError) -> TrunkError {
        if error.code == Code::ConflictChanged || error.code == Code::NotConflicted {
            return error;
        }

        let current = git2::Repository::open(workdir)
            .map_err(TrunkError::from)
            .and_then(|repo| open_text(&repo, self.path).map(|(_, _, revision)| revision));

        match current {
            Ok(revision) if revision == self.revision => {
                error.working_revision = Some(revision);
                error
            }
            Ok(_) => WorkingTreeEdit::conflict_changed(),
            Err(current) => current,
        }
    }
}

fn revision_of(
    repo: &git2::Repository,
    path: &GitPath,
    working: &[u8],
    conflict: &git2::IndexConflict,
) -> Result<String, TrunkError> {
    Ok(merge_revision(
        working,
        conflict,
        MergeAttributes::read(repo, path)?,
    )?)
}

fn open_text<'a>(
    repo: &git2::Repository,
    path: &'a GitPath,
) -> Result<(WorkingTreeEdit<'a>, git2::IndexConflict, String), TrunkError> {
    let conflict = check_text_sides(repo, path)?;
    let working = WorkingTreeEdit::open(repo, path)?;
    let revision = revision_of(repo, path, working.bytes(), &conflict)?;

    Ok((working, conflict, revision))
}
