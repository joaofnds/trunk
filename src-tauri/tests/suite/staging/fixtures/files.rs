use crate::common::context::TestContext;

pub(crate) fn numbered_lines() -> Vec<String> {
    (1..=30).map(|n| format!("line {n}")).collect()
}

pub(crate) fn joined(lines: &[String]) -> String {
    lines.join("\n") + "\n"
}

pub(crate) fn two_rewrites() -> (TestContext, Vec<String>) {
    let rewritten = with_rewritten(&[10, 25]);
    let ctx = edited("two.txt", &with_rewritten(&[]), &rewritten);

    (ctx, rewritten.lines().map(str::to_owned).collect())
}

pub(crate) fn committed(path: &str, content: &str) -> TestContext {
    TestContext::builder()
        .with_file("README.md", "hello\n")
        .with_file(path, content)
        .with_commit("add the files")
        .build()
}

pub(crate) fn edited(path: &str, before: &str, after: &str) -> TestContext {
    let ctx = committed(path, before);
    std::fs::write(ctx.repo_path().join(path), after).unwrap();

    ctx
}

pub(crate) fn with_rewritten(rewritten: &[usize]) -> String {
    let mut lines = numbered_lines();
    for number in rewritten {
        lines[number - 1] = format!("line {number} rewritten");
    }

    joined(&lines)
}
