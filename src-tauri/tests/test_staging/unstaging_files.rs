use crate::common::context::TestContext;

#[test]
fn unstage_file_moves_back_to_unstaged() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    // Modify and stage
    std::fs::write(
        ctx.repo_path().join("README.md"),
        "to be staged then unstaged",
    )
    .unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("README.md")).unwrap();
        index.write().unwrap();
    }

    ctx.unstage_file("README.md").expect("unstage_file failed");

    let status = ctx.get_status().expect("get_status failed");
    let readme_in_staged = status.staged.iter().any(|f| f.path == "README.md");
    assert!(
        !readme_in_staged,
        "expected README.md NOT in staged list after unstaging"
    );
}

#[test]
fn unstage_file_works_on_unborn_head() {
    let ctx = TestContext::new_empty();

    // Create a new file and stage it (no commits yet)
    std::fs::write(ctx.repo_path().join("new_file.txt"), "content").unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index
            .add_path(std::path::Path::new("new_file.txt"))
            .unwrap();
        index.write().unwrap();
    }

    let result = ctx.unstage_file("new_file.txt");
    assert!(
        result.is_ok(),
        "expected Ok(()) for unstage on unborn HEAD, got: {result:?}"
    );
}

#[test]
fn unstage_all_clears_staged() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    // Modify and stage
    std::fs::write(
        ctx.repo_path().join("README.md"),
        "staged for unstage_all test",
    )
    .unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("README.md")).unwrap();
        index.write().unwrap();
    }

    ctx.unstage_all().expect("unstage_all failed");

    let status = ctx.get_status().expect("get_status failed");
    assert!(
        status.staged.is_empty(),
        "expected staged to be empty after unstage_all"
    );
}

#[test]
fn unstage_files_unstages_multiple_files() {
    let ctx = TestContext::builder()
        .with_file("dir/a.txt", "a")
        .with_file("dir/b.txt", "b")
        .with_file("dir/c.txt", "c")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("dir/a.txt"), "a modified").unwrap();
    std::fs::write(ctx.repo_path().join("dir/b.txt"), "b modified").unwrap();
    std::fs::write(ctx.repo_path().join("dir/c.txt"), "c modified").unwrap();

    // Stage all first
    ctx.stage_all().expect("stage_all failed");

    let status_before = ctx.get_status().expect("get_status failed");
    assert_eq!(
        status_before.staged.len(),
        3,
        "expected 3 staged files before unstage"
    );

    ctx.unstage_files(&["dir/a.txt", "dir/b.txt", "dir/c.txt"])
        .expect("unstage_files failed");

    let status = ctx.get_status().expect("get_status failed");
    assert!(
        status.staged.is_empty(),
        "expected no staged files after unstage_files"
    );
    assert_eq!(
        status.unstaged.len(),
        3,
        "expected 3 unstaged files after unstage_files"
    );
}

#[test]
fn unstage_files_on_unborn_head() {
    let ctx = TestContext::new_empty();

    // Create files and stage them (no commits yet)
    std::fs::write(ctx.repo_path().join("a.txt"), "a").unwrap();
    std::fs::write(ctx.repo_path().join("b.txt"), "b").unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("a.txt")).unwrap();
        index.add_path(std::path::Path::new("b.txt")).unwrap();
        index.write().unwrap();
    }

    ctx.unstage_files(&["a.txt", "b.txt"])
        .expect("unstage_files on unborn HEAD should succeed");

    let status = ctx.get_status().expect("get_status failed");
    assert!(
        !status.staged.iter().any(|f| f.path == "a.txt"),
        "expected a.txt not in staged"
    );
    assert!(
        !status.staged.iter().any(|f| f.path == "b.txt"),
        "expected b.txt not in staged"
    );
}

#[test]
fn unstage_files_empty_vec_is_noop() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    // Stage a file
    std::fs::write(ctx.repo_path().join("README.md"), "modified").unwrap();
    ctx.stage_file("README.md").expect("stage_file failed");

    ctx.unstage_files(&[])
        .expect("unstage_files with empty vec should succeed");

    let status = ctx.get_status().expect("get_status failed");
    assert!(
        !status.staged.is_empty(),
        "expected staged file to remain after empty unstage_files"
    );
}
