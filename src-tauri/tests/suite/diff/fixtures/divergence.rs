use crate::common::context::TestContext;

/// A repository whose branches left one commit holding `a.txt` as `one`: `main` changed it to
/// `two`, and `feature` added `f.txt`.
pub(crate) struct Divergence {
    pub ctx: TestContext,
    pub main: String,
    pub feature: String,
}

impl Divergence {
    pub(crate) fn new() -> Self {
        let ctx = TestContext::builder()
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
        let main = ctx.resolve_ref("main").unwrap();
        let feature = ctx.resolve_ref("feature").unwrap();

        Self { ctx, main, feature }
    }
}
