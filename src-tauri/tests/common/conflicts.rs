use super::context::TestContext;

pub(crate) fn conflicted_file_txt() -> TestContext {
    conflicted_on("file.txt")
}

pub(crate) fn conflicted_on(path: &str) -> TestContext {
    TestContext::builder().with_a_conflict_over(path).build()
}
