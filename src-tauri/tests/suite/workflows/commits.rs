use crate::common::context::TestContext;

pub(super) fn commit_file(context: &TestContext, path: &str) {
    context.write(path, "work");
    context.stage_file(path).unwrap();
    context.create_commit(&format!("Add {path}"), None).unwrap();
}
