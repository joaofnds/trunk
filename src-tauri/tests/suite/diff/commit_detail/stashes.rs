use crate::common::context::TestContext;

pub(super) fn stash_a_staged_file(context: &TestContext) -> String {
    context.write("file.txt", "hello");
    context.stage_file("file.txt").unwrap();
    context.stash_save("my stash").unwrap();

    context.top_stash_oid().to_string()
}
