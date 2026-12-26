use crate::common::context::TestContext;

pub(crate) fn set_config(ctx: &TestContext, pairs: &[(&str, &str)]) {
    let repo = ctx.repo();
    let mut cfg = repo.config().unwrap();
    for (key, value) in pairs {
        cfg.set_str(key, value).unwrap();
    }
}

pub(crate) fn repo_with_release_branch() -> TestContext {
    TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("release")
        .checkout("release")
        .with_file("release.txt", "release work")
        .with_commit("Release commit")
        .checkout("main")
        .with_remote("origin")
        .build()
}

pub(crate) fn local_tip(ctx: &TestContext, branch: &str) -> git2::Oid {
    ctx.repo()
        .find_branch(branch, git2::BranchType::Local)
        .unwrap()
        .get()
        .target()
        .unwrap()
}

pub(crate) fn checkout_branch(ctx: &TestContext, branch: &str) {
    let repo = ctx.repo();
    repo.set_head(&format!("refs/heads/{branch}")).unwrap();
    repo.checkout_head(Some(git2::build::CheckoutBuilder::default().force()))
        .unwrap();
}

/// Leaves the ref `name` with text that is no commit, as a disk that lost its last write does.
pub(crate) fn damage_ref(ctx: &TestContext, name: &str) {
    let file = ctx.repo_path().join(".git").join(name);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, "damaged\n").unwrap();
}

pub(crate) fn repo_on_main() -> TestContext {
    TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build()
}

pub(crate) fn read(ctx: &TestContext, file: &str) -> String {
    std::fs::read_to_string(ctx.repo_path().join(file)).unwrap()
}

pub(crate) fn write(ctx: &TestContext, file: &str, content: &str) {
    std::fs::write(ctx.repo_path().join(file), content).unwrap();
}

pub(crate) fn git(ctx: &TestContext, args: &[&str]) -> String {
    let output = std::process::Command::new("git")
        .args(args)
        .current_dir(ctx.repo_path())
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?} failed in setup");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

pub(crate) fn move_working_tree_out(ctx: &TestContext, files: &[&str]) {
    let elsewhere = ctx.worktrees_dir().canonicalize().unwrap();
    for file in files {
        std::fs::rename(ctx.repo_path().join(file), elsewhere.join(file)).unwrap();
    }
    set_config(ctx, &[("core.worktree", elsewhere.to_str().unwrap())]);
}
