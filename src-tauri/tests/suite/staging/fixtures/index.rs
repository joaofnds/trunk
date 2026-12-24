use crate::common::context::TestContext;

/// The staging list's staged rows, each named by its path.
pub(crate) fn staged_rows(ctx: &TestContext) -> Vec<String> {
    ctx.get_status()
        .unwrap()
        .staged
        .into_iter()
        .map(|file| file.path)
        .collect()
}

pub(crate) fn staged_paths(ctx: &TestContext) -> Vec<String> {
    let repo = ctx.repo();
    let index = repo.index().unwrap();

    index
        .iter()
        .map(|entry| String::from_utf8_lossy(&entry.path).into_owned())
        .collect()
}
