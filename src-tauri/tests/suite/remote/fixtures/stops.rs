use trunk_git::operation::conflict_stop::{ConflictStop, StoppedOperation};
use trunk_git::operation::integration::Integration;

use crate::common::context::TestContext;

pub(crate) fn a_merge_stopped_at(context: &TestContext, commit: &str) -> Integration {
    stopped_at(context, StoppedOperation::Merge, commit)
}

pub(crate) fn a_rebase_stopped_at(context: &TestContext, commit: &str) -> Integration {
    stopped_at(context, StoppedOperation::Rebase, commit)
}

fn stopped_at(context: &TestContext, operation: StoppedOperation, commit: &str) -> Integration {
    let commit = context.repo().revparse_single(commit).unwrap().id().into();

    Integration::Stopped(ConflictStop { operation, commit })
}
