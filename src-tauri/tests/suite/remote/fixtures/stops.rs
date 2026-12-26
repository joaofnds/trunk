use trunk_git::operation::conflict_stop::{ConflictStop, Outcome, StoppedOperation};

use crate::common::context::TestContext;

pub(crate) fn a_merge_stopped_at(ctx: &TestContext, commit: &str) -> Outcome {
    stopped_at(ctx, StoppedOperation::Merge, commit)
}

pub(crate) fn a_rebase_stopped_at(ctx: &TestContext, commit: &str) -> Outcome {
    stopped_at(ctx, StoppedOperation::Rebase, commit)
}

fn stopped_at(ctx: &TestContext, operation: StoppedOperation, commit: &str) -> Outcome {
    let commit = ctx.repo().revparse_single(commit).unwrap().id().into();

    Outcome::Stopped(ConflictStop { operation, commit })
}
