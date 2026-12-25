use std::path::Path;

use trunk_git::blob_reader::{self, WorkingTreeFile};
use trunk_git::conflicted_file;
use trunk_git::error::{Code, TrunkError};
use trunk_git::file_mode;

/// The file's conflict entry, or `not_conflicted` when the index holds none for
/// it. Both the read and the write path ask this first: the editor outlives the
/// operation that opened it, so "is this file still conflicted" is the question
/// that separates a real resolution from one aimed at history that has moved on.
pub(super) fn conflict_entry(
    repo: &git2::Repository,
    file_path: &str,
) -> Result<git2::IndexConflict, TrunkError> {
    let not_conflicted = || {
        TrunkError::new(
            Code::NotConflicted,
            format!("File not in conflict: {file_path}"),
        )
    };
    let entry = repo
        .index()?
        .conflict_get(Path::new(file_path))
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

/// The two sides of a conflict where both still hold the file as a file. A deleted
/// side has no text to take, and reading it as empty would let the save path stage an
/// empty file where that side meant no file at all. A link or submodule side holds a
/// target rather than text, and git leaves the link in the working tree, so reading
/// or writing the path there would reach whatever it points at.
pub(super) fn sides_with_text<'a>(
    conflict: &'a git2::IndexConflict,
    file_path: &str,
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
            format!("{file_path} is {kind} on one side, so resolve it outside the merge editor."),
        ));
    }

    Ok((our, their))
}

pub(super) fn text_side<'a>(blob: &'a git2::Blob<'_>, path: &str) -> Result<&'a str, TrunkError> {
    blob_reader::merge_text(blob.content()).ok_or_else(|| binary_conflict(path))
}

/// Whether either side's text can settle the file's conflict.
///
/// # Errors
///
/// Returns the git error when a side cannot be read.
pub fn can_take_sides(repo: &git2::Repository, path: &str) -> Result<bool, TrunkError> {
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
    path: &str,
) -> Result<git2::IndexConflict, TrunkError> {
    let conflict = conflict_entry(repo, path)?;
    let sides: [_; 2] = sides_with_text(&conflict, path)?.into();
    for side in sides {
        text_side(&repo.find_blob(side.id)?, path)?;
    }
    Ok(conflict)
}

pub(super) fn binary_conflict(file_path: &str) -> TrunkError {
    TrunkError::new(
        Code::BinaryConflict,
        format!("{file_path} is binary, so resolve it outside the merge editor."),
    )
}

/// The working-tree file at `file_path`, read without following a link, so a link
/// planted there cannot show a file from outside the repository.
pub(super) fn read_working_file(
    repo: &git2::Repository,
    file_path: &str,
) -> Result<WorkingTreeFile, TrunkError> {
    blob_reader::read_working_tree_file_without_links(repo, file_path).map_err(|error| {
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

/// What the file's git attributes say about merging it.
#[derive(Clone, Copy)]
pub(super) struct MergeAttributes {
    pub(super) marker_size: usize,
    /// Git merges the file's text unless its `merge` attribute is unset or names the
    /// binary driver. A file git does not merge is left as the current side, with no
    /// markers.
    pub(super) merges_text: bool,
}

impl MergeAttributes {
    pub(super) fn read(repo: &git2::Repository, file_path: &str) -> Result<Self, TrunkError> {
        Ok(Self {
            marker_size: conflict_marker_size(repo, file_path)?,
            merges_text: merges_text(repo, file_path)?,
        })
    }
}

fn merges_text(repo: &git2::Repository, file_path: &str) -> Result<bool, TrunkError> {
    let merge = repo.get_attr(
        std::path::Path::new(file_path),
        "merge",
        git2::AttrCheckFlags::FILE_THEN_INDEX,
    )?;
    Ok(!matches!(
        git2::AttrValue::from_string(merge),
        git2::AttrValue::False | git2::AttrValue::String("binary")
    ))
}

/// The marker size git wrote the file's conflicts with: its `conflict-marker-size`
/// attribute, or git's default.
pub(super) fn conflict_marker_size(
    repo: &git2::Repository,
    file_path: &str,
) -> Result<usize, TrunkError> {
    let size = repo.get_attr(
        std::path::Path::new(file_path),
        "conflict-marker-size",
        git2::AttrCheckFlags::FILE_THEN_INDEX,
    )?;
    Ok(size
        .and_then(|size| size.parse().ok())
        .filter(|&size| size > 0)
        .unwrap_or(conflicted_file::DEFAULT_MARKER_SIZE))
}

/// Tie a draft to the working bytes and all three index stages it was built from.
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
