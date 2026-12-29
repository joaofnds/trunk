use crate::common::context::TestContext;

pub(crate) fn diverged_on_one_line() -> (TestContext, String) {
    let context = TestContext::builder()
        .with_file("f.txt", "base\n")
        .with_commit("Base")
        .with_branch("side")
        .checkout("side")
        .with_file("f.txt", "side\n")
        .with_commit("Side change")
        .checkout("main")
        .with_file("f.txt", "main\n")
        .with_commit("Main change")
        .build();
    let side = context
        .repo()
        .revparse_single("side")
        .unwrap()
        .id()
        .to_string();

    (context, side)
}
