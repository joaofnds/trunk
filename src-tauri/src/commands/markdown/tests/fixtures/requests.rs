use crate::commands::markdown::{MarkdownDiffRequest, MarkdownRow, diff_markdown_file};
use trunk_git::blob_reader::RevSpec;

/// The context the app shows before the user picks another.
const DEFAULT_CONTEXT_LINES: u32 = 3;

/// What a window asks for to see how `file_path` changed between two revisions, where no
/// repository is read.
pub(crate) fn asking(
    file_path: &str,
    before_rev: RevSpec,
    after_rev: RevSpec,
) -> MarkdownDiffRequest {
    asking_at("/r", file_path, before_rev, after_rev)
}

/// What a window asks for to see how `file_path` changed in `repo`.
pub(crate) fn asking_in(
    repo: &git2::Repository,
    file_path: &str,
    before_rev: RevSpec,
    after_rev: RevSpec,
) -> MarkdownDiffRequest {
    let workdir = repo.workdir().unwrap().to_str().unwrap();

    asking_at(workdir, file_path, before_rev, after_rev)
}

fn asking_at(
    repo_path: &str,
    file_path: &str,
    before_rev: RevSpec,
    after_rev: RevSpec,
) -> MarkdownDiffRequest {
    MarkdownDiffRequest {
        repo_path: repo_path.into(),
        asset_repo: repo_path.into(),
        file_path: file_path.into(),
        old_path: None,
        before_rev,
        after_rev,
        ignore_whitespace: false,
        context_lines: DEFAULT_CONTEXT_LINES,
    }
}

pub(crate) fn file_rows(request: &MarkdownDiffRequest) -> Vec<MarkdownRow> {
    let repo = git2::Repository::open(request.repo_path.location()).unwrap();

    diff_markdown_file(&repo, request).unwrap().rows
}
