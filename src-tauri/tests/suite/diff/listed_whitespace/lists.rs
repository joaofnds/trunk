use std::num::NonZeroUsize;

use trunk_lib::commands::staging::WorkingTreeStatus;
use trunk_lib::file_status::FileStatus;

use crate::common::context::TestContext;

type Listed = Vec<(String, Option<usize>)>;

pub(super) fn hidden_when_unstaged(context: &TestContext) -> Listed {
    listed(ignoring_whitespace(context).unstaged)
}

pub(super) fn hidden_when_staged(context: &TestContext) -> Listed {
    listed(ignoring_whitespace(context).staged)
}

fn ignoring_whitespace(context: &TestContext) -> WorkingTreeStatus {
    WorkingTreeStatus::read_ignoring_whitespace(&context.repo()).unwrap()
}

fn listed(files: Vec<FileStatus>) -> Listed {
    files
        .into_iter()
        .map(|file| {
            (
                file.path.text,
                file.hidden_whitespace_changes.map(NonZeroUsize::get),
            )
        })
        .collect()
}
