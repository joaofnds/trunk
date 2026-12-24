use crate::common::context::TestContext;

pub(crate) fn terminal_git(ctx: &TestContext, args: &[&std::ffi::OsStr]) {
    let output = std::process::Command::new("git")
        .args(args)
        .current_dir(ctx.repo_path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?} failed in setup: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}
