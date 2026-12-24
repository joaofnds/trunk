use crate::common::context::TestContext;

pub(crate) fn staged_content(ctx: &TestContext, path: &str) -> String {
    let repo = ctx.repo();
    let entry = repo
        .index()
        .unwrap()
        .get_path(std::path::Path::new(path), 0)
        .unwrap();
    String::from_utf8(repo.find_blob(entry.id).unwrap().content().to_vec()).unwrap()
}
