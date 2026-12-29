use crate::common::context::TestContext;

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

pub(crate) fn local_tip(context: &TestContext, branch: &str) -> git2::Oid {
    context
        .repo()
        .find_branch(branch, git2::BranchType::Local)
        .unwrap()
        .get()
        .target()
        .unwrap()
}

pub(crate) fn damage_ref(context: &TestContext, name: &str) {
    let file = context.repo_path().join(".git").join(name);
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

pub(crate) fn repo_without_a_remote() -> TestContext {
    TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .build()
}

pub(crate) fn read(context: &TestContext, file: &str) -> String {
    std::fs::read_to_string(context.repo_path().join(file)).unwrap()
}
