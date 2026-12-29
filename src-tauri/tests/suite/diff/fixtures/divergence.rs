use crate::common::context::TestContext;

pub(crate) struct Divergence {
    pub context: TestContext,
    pub main: String,
    pub feature: String,
}

impl Divergence {
    pub(crate) fn new() -> Self {
        let context = TestContext::builder()
            .with_file("a.txt", "one\n")
            .with_commit("root")
            .with_branch("feature")
            .checkout("feature")
            .with_file("f.txt", "feat\n")
            .with_commit("feature adds f.txt")
            .checkout("main")
            .with_file("a.txt", "two\n")
            .with_commit("main edits a.txt")
            .build();
        let main = context.resolve_ref("main").unwrap();
        let feature = context.resolve_ref("feature").unwrap();

        Self {
            context,
            main,
            feature,
        }
    }
}
