use git2::Repository;
use trunk_git::blob_reader::read_recorded_file_at;
use trunk_git::error::{Code, TrunkError};

use super::block_diff::{MarkdownDiff, diff_markdown_blocks};
use super::diff_request::MarkdownDiffRequest;
use super::document::Document;

pub(crate) fn diff_markdown_file(
    repo: &Repository,
    request: &MarkdownDiffRequest,
) -> Result<MarkdownDiff, TrunkError> {
    let read = |side: Document<'_>| match read_recorded_file_at(repo, side.path, side.rev) {
        Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
        Err(error) if error.code == Code::NotFound => Ok(String::new()),
        Err(error) => Err(error),
    };
    let before = read(request.before())?;
    let after = read(request.after())?;

    Ok(diff_markdown_blocks(&before, &after, request))
}
