use crate::common::context::TestContext;

#[test]
fn staged_modification_produces_staged_hunks() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("README.md"), "staged content for diff").unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("README.md")).unwrap();
        index.write().unwrap();
    }

    let file = ctx.diff_staged("README.md").unwrap();

    assert_eq!(file.hunks.len(), 1);
}

#[test]
fn staged_file_on_unborn_head_produces_diff() {
    let ctx = TestContext::new_empty();

    std::fs::write(ctx.repo_path().join("new_file.txt"), "brand new content").unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index
            .add_path(std::path::Path::new("new_file.txt"))
            .unwrap();
        index.write().unwrap();
    }

    assert!(ctx.has_staged_diff("new_file.txt"));
}
