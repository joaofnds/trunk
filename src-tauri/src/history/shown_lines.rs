use std::path::Path;

use trunk_git::error::{Code, TrunkError};
use trunk_git::git_path::{GitPath, display_git_path};
use trunk_git::line_origin::{LineOrigin, OriginOptions, Refusal, Version, line_origins};
use trunk_git::line_span::LineSpan;
use trunk_git::object_id::ObjectId;
use trunk_git::shown_file::{ShownFile, version_of};

#[derive(Debug, Clone)]
pub(crate) struct ShownLines {
    pub shown: ShownFile,
    pub path: GitPath,
    pub lines: LineSpan,
    /// The id of the version the view drew, when the view knows it. A different
    /// version on disk now would name lines the view does not show.
    pub shown_id: Option<ObjectId>,
    /// The whitespace setting of the diffs the view draws, so a line the view shows
    /// as unchanged keeps its origin.
    pub origin: OriginOptions,
}

impl ShownLines {
    pub(crate) fn origins(
        &self,
        dir: &Path,
    ) -> Result<Result<Vec<LineOrigin>, Refusal>, TrunkError> {
        let version = match self.version(dir)? {
            Ok(version) => version,
            Err(refusal) => return Ok(Err(refusal)),
        };

        let origins = line_origins(&version, self.origin)?
            .iter()
            .skip(self.lines.first() as usize - 1)
            .take(self.lines.range().count())
            .collect();

        Ok(Ok(origins))
    }

    pub(crate) fn version(&self, dir: &Path) -> Result<Result<Version, Refusal>, TrunkError> {
        refuse_git_dir(&self.path)?;
        let repo = git2::Repository::open(dir)?;
        let version = match version_of(&repo, self.shown, &self.path)? {
            Ok(version) => version,
            Err(refusal) => return Ok(Err(refusal)),
        };
        self.check(&version)?;

        Ok(Ok(version))
    }

    fn check(&self, version: &Version) -> Result<(), TrunkError> {
        let redrawn = match self.shown_id {
            Some(id) => id.oid() != version.id()?,
            None => false,
        };
        if redrawn || self.lines.last() > version.line_count() {
            return Err(TrunkError::new(
                Code::VersionChanged,
                format!(
                    "{} changed since the view drew it.",
                    display_git_path(self.path.as_bytes()).text
                ),
            ));
        }

        Ok(())
    }
}

pub(crate) fn refuse_git_dir(path: &GitPath) -> Result<(), TrunkError> {
    if path
        .as_bytes()
        .split(|byte| matches!(byte, b'/' | b'\\'))
        .any(|part| part.eq_ignore_ascii_case(b".git"))
    {
        return Err(TrunkError::new(
            Code::InvalidPath,
            format!(
                "{} is inside Git's own directory.",
                display_git_path(path.as_bytes()).text
            ),
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests;
