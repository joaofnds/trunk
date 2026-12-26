use crate::common::context::TestContext;

pub(super) fn commit_file(ctx: &TestContext, path: &str) {
    ctx.write(path, "work");
    ctx.stage_file(path).unwrap();
    ctx.create_commit(&format!("Add {path}"), None).unwrap();
}
