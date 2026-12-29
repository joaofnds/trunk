use std::fs::{Permissions, set_permissions};
use std::os::unix::fs::PermissionsExt;

use trunk_git::test_repo::commit_files;

use crate::common::context::TestContext;

pub(super) fn one_script() -> TestContext {
    TestContext::builder()
        .with_file("run.sh", "echo hi\n")
        .with_commit("Add the script")
        .build()
}

pub(super) fn made_executable() -> TestContext {
    let context = one_script();
    context.make_executable("run.sh");
    context.stage_file("run.sh").unwrap();
    commit_files(&context.repo(), &[]);

    context
}

impl TestContext {
    pub(super) fn make_executable(&self, name: &str) {
        self.set_mode(name, 0o755);
    }

    pub(super) fn make_plain(&self, name: &str) {
        self.set_mode(name, 0o644);
    }

    fn set_mode(&self, name: &str, mode: u32) {
        set_permissions(self.repo_path().join(name), Permissions::from_mode(mode)).unwrap();
    }
}
