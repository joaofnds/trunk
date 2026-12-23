use crate::common::context::TestContext;

pub fn lines(text: &str) -> Vec<String> {
    text.split('\n').map(str::to_owned).collect()
}

pub fn conflicted_file_txt() -> TestContext {
    TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .with_conflict("feature")
        .build()
}

/// Rewrites the conflict's two sides in the index as `mode`, standing in for a
/// merge of two branches that each hold a symbolic link or a submodule there.
pub fn record_both_sides_as(ctx: &TestContext, file_path: &str, mode: u32) {
    const STAGE_SHIFT: u16 = 12;
    let repo = ctx.repo();
    let mut index = repo.index().unwrap();
    for stage in 1..=3_u16 {
        let entry = index
            .get_path(std::path::Path::new(file_path), i32::from(stage))
            .unwrap();
        let flags = (entry.flags & !(0b11 << STAGE_SHIFT)) | (stage << STAGE_SHIFT);
        index
            .add(&git2::IndexEntry {
                mode,
                flags,
                ..entry
            })
            .unwrap();
    }
    index.write().unwrap();
}

pub fn conflicted_file() -> TestContext {
    TestContext::builder()
        .with_file("file.txt", "hello")
        .with_file("other.txt", "untouched")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .with_conflict("feature")
        .build()
}
