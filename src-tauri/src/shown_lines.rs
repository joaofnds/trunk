use std::ops::RangeInclusive;
use std::path::Path;

use git2::Oid;
use trunk_git::error::{Code, TrunkError};
use trunk_git::line_origin::{LineOrigin, OriginOptions, Refusal, Version, line_origins};
use trunk_git::shown_file::{ShownFile, version_of};

/// Lines a view drew of one side's file.
#[derive(Debug, Clone)]
pub(crate) struct ShownLines {
    pub shown: ShownFile,
    pub path: String,
    /// Numbered from 1, both ends included.
    pub lines: RangeInclusive<u32>,
    /// The id of the version the view drew, when the view knows it. A different
    /// version on disk now would name lines the view does not show.
    pub shown_id: Option<Oid>,
    /// The whitespace setting of the diffs the view draws, so a line the view shows
    /// as unchanged keeps its origin.
    pub origin: OriginOptions,
}

impl ShownLines {
    /// The origin of each line, first line first, or why the file's lines have none
    /// Trunk can name.
    ///
    /// # Errors
    ///
    /// Returns what [`ShownLines::version`] returns, and libgit2's error when a diff
    /// cannot be computed.
    pub(crate) fn origins(
        &self,
        dir: &Path,
    ) -> Result<Result<Vec<LineOrigin>, Refusal>, TrunkError> {
        let version = match self.version(dir)? {
            Ok(version) => version,
            Err(refusal) => return Ok(Err(refusal)),
        };

        let (first, last) = (*self.lines.start(), *self.lines.end());
        let origins = line_origins(&version, self.origin)?
            .iter()
            .skip(first as usize - 1)
            .take((last - first + 1) as usize)
            .collect();

        Ok(Ok(origins))
    }

    /// The version holding the lines, with every version below it, or why its
    /// lines have no origin Trunk can name.
    ///
    /// # Errors
    ///
    /// Returns `invalid_range` for lines that are no range, `invalid_path` for a
    /// path inside Git's own directory, `version_changed` when the file differs from
    /// the version the view drew or the lines run past its end, and the git or file
    /// system error when the side cannot be read.
    pub(crate) fn version(&self, dir: &Path) -> Result<Result<Version, Refusal>, TrunkError> {
        let repo = self.open(dir)?;
        let version = match version_of(&repo, self.shown, &self.path)? {
            Ok(version) => version,
            Err(refusal) => return Ok(Err(refusal)),
        };
        self.check(&version)?;

        Ok(Ok(version))
    }

    fn open(&self, dir: &Path) -> Result<git2::Repository, TrunkError> {
        let (first, last) = (*self.lines.start(), *self.lines.end());
        if first == 0 || first > last {
            return Err(TrunkError::new(
                Code::InvalidRange,
                format!("Lines {first} to {last} are no range of lines."),
            ));
        }
        refuse_git_dir(self.path.as_bytes())?;

        Ok(git2::Repository::open(dir)?)
    }

    /// Refuses `version` where it is not the version the view drew, or the lines run
    /// past its end.
    fn check(&self, version: &Version) -> Result<(), TrunkError> {
        let redrawn = match self.shown_id {
            Some(id) => id != version.id()?,
            None => false,
        };
        if redrawn || *self.lines.end() > version.line_count() {
            return Err(TrunkError::new(
                Code::VersionChanged,
                format!("{} changed since the view drew it.", self.path),
            ));
        }

        Ok(())
    }
}

/// Refuses a path inside Git's own directory, which no view shows as a file.
///
/// # Errors
///
/// Returns `invalid_path` when a component of `path` is `.git`, in any case, with
/// either slash between components.
pub(crate) fn refuse_git_dir(path: &[u8]) -> Result<(), TrunkError> {
    if path
        .split(|byte| matches!(byte, b'/' | b'\\'))
        .any(|part| part.eq_ignore_ascii_case(b".git"))
    {
        return Err(TrunkError::new(
            Code::InvalidPath,
            format!(
                "{} is inside Git's own directory.",
                trunk_git::git_path::display_git_path(path).0
            ),
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests;
