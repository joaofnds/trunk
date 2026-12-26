use crate::common::context::TestContext;

pub(super) fn stash_a_staged_file(ctx: &TestContext) -> String {
    ctx.write("file.txt", "hello");
    ctx.stage_file("file.txt").unwrap();
    ctx.stash_save("my stash").unwrap();

    ctx.top_stash_oid().to_string()
}
