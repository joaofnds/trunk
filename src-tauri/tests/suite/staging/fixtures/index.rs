use crate::common::context::TestContext;

pub(crate) fn staged_paths(ctx: &TestContext) -> Vec<String> {
    let repo = ctx.repo();
    let index = repo.index().unwrap();

    index
        .iter()
        .map(|entry| String::from_utf8_lossy(&entry.path).into_owned())
        .collect()
}
