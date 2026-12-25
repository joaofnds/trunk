use crate::common::context::TestContext;

pub(crate) fn lock_config(ctx: &TestContext) -> LockFile {
    lock(ctx, "config")
}

pub(crate) fn lock_branch(ctx: &TestContext, name: &str) -> LockFile {
    lock(ctx, &format!("refs/heads/{name}"))
}

pub(crate) fn lock(ctx: &TestContext, file: &str) -> LockFile {
    let path = ctx.repo().path().join(format!("{file}.lock"));
    std::fs::write(&path, "").unwrap();
    LockFile(path)
}

pub(crate) struct LockFile(std::path::PathBuf);

impl Drop for LockFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
