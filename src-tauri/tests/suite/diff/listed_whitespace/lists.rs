use std::num::NonZeroUsize;

use trunk_lib::commands::staging::WorkingTreeStatus;
use trunk_lib::file_status::FileStatus;

use crate::common::context::TestContext;

type Listed = Vec<(String, Option<usize>)>;

pub(super) fn hidden_when_unstaged(ctx: &TestContext) -> Listed {
    listed(ignoring_whitespace(ctx).unstaged)
}

pub(super) fn hidden_when_staged(ctx: &TestContext) -> Listed {
    listed(ignoring_whitespace(ctx).staged)
}

fn ignoring_whitespace(ctx: &TestContext) -> WorkingTreeStatus {
    WorkingTreeStatus::read_ignoring_whitespace(&ctx.repo()).unwrap()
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
