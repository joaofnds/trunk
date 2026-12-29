use trunk_git::error::Code;
use trunk_lib::remote::PullStrategy;

use super::diverged_repositories::dirty_where_upstream_changed_another_line;
use crate::common::context::TestContext;
use crate::remote::fixtures::repo::read;

pub(super) fn file_after_pull(
    config: &[(&str, &str)],
    strategy: Option<PullStrategy>,
) -> Result<String, String> {
    let context = dirty_where_upstream_changed_another_line();
    context.set_config(config);

    context
        .remote()
        .pull(strategy)
        .map_err(|error| format!("{}: {}", error.code, error.message))?;

    Ok(read(&context, "file.txt"))
}

pub(super) fn refused_pull(
    config: &[(&str, &str)],
    strategy: Option<PullStrategy>,
) -> (Code, String) {
    let context = dirty_where_upstream_changed_another_line();
    context.set_config(config);

    let refusal = context.remote().pull(strategy).unwrap_err();

    (refusal.code, read(&context, "file.txt"))
}

pub(super) fn head_parents(context: &TestContext) -> Vec<String> {
    let repo = context.repo();
    let head = repo.head().unwrap().peel_to_commit().unwrap();

    head.parents()
        .map(|parent| parent.summary().unwrap().unwrap_or("").to_string())
        .collect()
}
