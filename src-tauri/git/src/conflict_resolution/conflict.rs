use crate::error::{Code, TrunkError};
use crate::git_path::GitPath;
use crate::working_tree_file::{self, WorkingTreeFile};
use crate::{conflicted_file, file_mode};

/// The editor outlives the operation that opened it, so whether the file is still
/// conflicted separates a real resolution from one aimed at history that has moved on.
pub(super) fn conflict_entry(
    repo: &git2::Repository,
    file_path: &GitPath,
) -> Result<git2::IndexConflict, TrunkError> {
    let not_conflicted = || {
        TrunkError::new(
            Code::NotConflicted,
            format!("File not in conflict: {file_path}"),
        )
    };
    let entry = repo
        .index()?
        .conflict_get(file_path.as_path()?)
        .map_err(|error| {
            if error.code() == git2::ErrorCode::NotFound {
                not_conflicted()
            } else {
                error.into()
            }
        })?;
    if [&entry.our, &entry.their, &entry.ancestor]
        .into_iter()
        .flatten()
        .any(|stage| stage.path != file_path.as_bytes())
    {
        return Err(not_conflicted());
    }

    Ok(entry)
}

/// A deleted side has no text to take, and reading it as empty would let the save path
/// stage an empty file where that side meant no file at all. Reading or writing the path
/// of a link or submodule side would reach whatever it points at.
pub(super) fn sides_with_text<'a>(
    conflict: &'a git2::IndexConflict,
    file_path: &GitPath,
) -> Result<(&'a git2::IndexEntry, &'a git2::IndexEntry), TrunkError> {
    let (Some(our), Some(their)) = (&conflict.our, &conflict.their) else {
        let message = if conflict.our.is_none() && conflict.their.is_none() {
            format!("{file_path} was deleted on both sides. Delete it to accept the deletion.")
        } else {
            format!(
                "{file_path} was deleted on one side. Stage it to keep it, or delete it to accept the deletion."
            )
        };
        return Err(TrunkError::new(Code::DeleteConflict, message));
    };

    for side in [our, their] {
        let kind = match side.mode {
            mode if file_mode::is_regular_file(mode) => continue,
            mode if file_mode::is_link(mode) => "a symbolic link",
            mode if file_mode::is_submodule(mode) => "a submodule",
            _ => "not a file",
        };

        return Err(TrunkError::new(
            Code::LinkConflict,
            format!("{file_path} is {kind} on one side"),
        ));
    }

    Ok((our, their))
}

pub(super) fn text_side<'a>(
    blob: &'a git2::Blob<'_>,
    path: &GitPath,
) -> Result<&'a str, TrunkError> {
    working_tree_file::merge_text(blob.content()).ok_or_else(|| binary_conflict(path))
}

/// # Errors
///
/// Returns the git error when a side cannot be read.
pub fn can_take_sides(repo: &git2::Repository, path: &GitPath) -> Result<bool, TrunkError> {
    match check_text_sides(repo, path) {
        Ok(_) => Ok(true),
        Err(TrunkError {
            code:
                Code::BinaryConflict | Code::DeleteConflict | Code::LinkConflict | Code::NotConflicted,
            ..
        }) => Ok(false),
        Err(error) => Err(error),
    }
}

pub(super) fn check_text_sides(
    repo: &git2::Repository,
    path: &GitPath,
) -> Result<git2::IndexConflict, TrunkError> {
    let conflict = conflict_entry(repo, path)?;
    let sides: [_; 2] = sides_with_text(&conflict, path)?.into();
    for side in sides {
        text_side(&repo.find_blob(side.id)?, path)?;
    }

    Ok(conflict)
}

pub(super) fn binary_conflict(file_path: &GitPath) -> TrunkError {
    TrunkError::new(Code::BinaryConflict, format!("{file_path} is binary"))
}

/// Read without following a link, so one planted there cannot show a file from outside
/// the repository.
pub(super) fn read_working_file(
    repo: &git2::Repository,
    file_path: &GitPath,
) -> Result<WorkingTreeFile, TrunkError> {
    working_tree_file::read_working_tree_file_without_links(repo, file_path).map_err(|error| {
        if error.code == Code::NotFound {
            TrunkError::new(
                Code::MissingFile,
                format!(
                    "{file_path} is not a file in the working tree. Restore it to resolve it here."
                ),
            )
        } else {
            TrunkError::new(Code::ReadError, error.message)
        }
    })
}

#[derive(Clone, Copy)]
pub(super) struct MergeAttributes {
    pub(super) marker_size: usize,
    /// Git merges the file's text unless its `merge` attribute is unset or names the
    /// binary driver. A file git does not merge is left as the current side, with no
    /// markers.
    pub(super) merges_text: bool,
}

impl MergeAttributes {
    pub(super) fn read(repo: &git2::Repository, file_path: &GitPath) -> Result<Self, TrunkError> {
        Ok(Self {
            marker_size: conflict_marker_size(repo, file_path)?,
            merges_text: merges_text(repo, file_path)?,
        })
    }
}

fn merges_text(repo: &git2::Repository, file_path: &GitPath) -> Result<bool, TrunkError> {
    let merge = repo.get_attr(
        file_path.as_path()?,
        "merge",
        git2::AttrCheckFlags::FILE_THEN_INDEX,
    )?;
    Ok(!matches!(
        git2::AttrValue::from_string(merge),
        git2::AttrValue::False | git2::AttrValue::String("binary")
    ))
}

pub(super) fn conflict_marker_size(
    repo: &git2::Repository,
    file_path: &GitPath,
) -> Result<usize, TrunkError> {
    let size = repo.get_attr(
        file_path.as_path()?,
        "conflict-marker-size",
        git2::AttrCheckFlags::FILE_THEN_INDEX,
    )?;
    Ok(size
        .and_then(|size| size.parse().ok())
        .filter(|&size| size > 0)
        .unwrap_or(conflicted_file::DEFAULT_MARKER_SIZE))
}

pub(super) fn merge_revision(
    working: &[u8],
    conflict: &git2::IndexConflict,
    attributes: MergeAttributes,
) -> Result<String, git2::Error> {
    let mut stages = attributes.marker_size.to_be_bytes().to_vec();
    stages.push(u8::from(attributes.merges_text));
    for entry in [&conflict.ancestor, &conflict.our, &conflict.their] {
        if let Some(entry) = entry {
            stages.extend(entry.mode.to_be_bytes());
            stages.extend(entry.id.as_bytes());
            stages.extend(&entry.path);
        }
        stages.push(0);
    }
    let stage_id = git2::Oid::hash_object(git2::ObjectType::Blob, &stages)?;
    let working_id = git2::Oid::hash_object(git2::ObjectType::Blob, working)?;

    Ok(format!("{stage_id}:{working_id}"))
}
