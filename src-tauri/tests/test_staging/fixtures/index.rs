use crate::common::context::TestContext;

/// The staging list's staged rows, each named by its path.
pub fn staged_rows(ctx: &TestContext) -> Vec<String> {
    ctx.get_status()
        .unwrap()
        .staged
        .into_iter()
        .map(|file| file.path)
        .collect()
}

pub fn staged_paths(ctx: &TestContext) -> Vec<String> {
    let repo = ctx.repo();
    let index = repo.index().unwrap();

    index
        .iter()
        .map(|entry| String::from_utf8_lossy(&entry.path).into_owned())
        .collect()
}

/// What `ws.txt` actually holds in the index, which is the only evidence that
/// says which lines a staging gesture really wrote.
pub fn staged_content(ctx: &TestContext, file_path: &str) -> String {
    let repo = ctx.repo();
    let entry = repo
        .index()
        .unwrap()
        .get_path(std::path::Path::new(file_path), 0)
        .expect("the file is in the index");
    String::from_utf8(repo.find_blob(entry.id).unwrap().content().to_vec()).unwrap()
}
