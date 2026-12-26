use super::context::TestContext;

pub(crate) fn conflicted_file_txt() -> TestContext {
    TestContext::builder()
        .with_a_conflict_over("file.txt")
        .build()
}
