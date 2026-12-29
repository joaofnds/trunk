use trunk_git::error::Code;
use trunk_lib::remote::PullStrategy;

use super::diverged_repositories::dirty_where_upstream_changed_another_line;
use crate::common::context::TestContext;
use crate::remote::fixtures::repo::read;

pub(super) fn file_after_pull(
    config: &[(&str, &str)],
    strategy: Option<PullStrategy>,
) -> Result<String, String> {
    let ctx = dirty_where_upstream_changed_another_line();
    ctx.set_config(config);

    ctx.remote()
        .pull(strategy)
        .map_err(|error| format!("{}: {}", error.code, error.message))?;

    Ok(read(&ctx, "file.txt"))
}

pub(super) fn refused_pull(
    config: &[(&str, &str)],
    strategy: Option<PullStrategy>,
) -> (Code, String) {
    let ctx = dirty_where_upstream_changed_another_line();
    ctx.set_config(config);

    let refusal = ctx.remote().pull(strategy).unwrap_err();

    (refusal.code, read(&ctx, "file.txt"))
}

pub(super) fn head_parents(ctx: &TestContext) -> Vec<String> {
    let repo = ctx.repo();
    let head = repo.head().unwrap().peel_to_commit().unwrap();

    head.parents()
        .map(|parent| parent.summary().unwrap().unwrap_or("").to_string())
        .collect()
}
